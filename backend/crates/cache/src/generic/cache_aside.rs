use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::future::Future;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex, PoisonError, Weak};
use std::time::Duration;

use tokio::sync::{Mutex, RwLock};

use crate::{Cache, CacheError};

const FLIGHT_SHARDS: usize = 16;

type FlightResult<V, E> = Option<(u64, Arc<Result<V, E>>)>;
type FlightMap<K, V, E> = HashMap<K, Weak<Flight<V, E>>>;
type FlightSlot<K, V, E> = StdMutex<FlightMap<K, V, E>>;

struct Flight<V, E> {
    gate: Mutex<()>,
    result: StdMutex<FlightResult<V, E>>,
}

impl<V, E> Flight<V, E> {
    fn new() -> Self {
        Self {
            gate: Mutex::new(()),
            result: StdMutex::new(None),
        }
    }
}

struct Flights<K, V, E>
where
    K: Eq + Hash,
{
    shards: Box<[FlightSlot<K, V, E>]>,
}

impl<K, V, E> Flights<K, V, E>
where
    K: Eq + Hash,
{
    fn new() -> Self {
        let shards = (0..FLIGHT_SHARDS)
            .map(|_| StdMutex::new(HashMap::new()))
            .collect::<Vec<_>>()
            .into_boxed_slice();
        Self { shards }
    }
}

fn shard_index<K: Hash>(key: &K) -> usize {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    usize::try_from(hasher.finish()).unwrap_or(usize::MAX) & (FLIGHT_SHARDS - 1)
}

struct FlightHandle<K, V, E>
where
    K: Eq + Hash,
{
    flights: Arc<Flights<K, V, E>>,
    shard: usize,
    key: K,
    flight: Arc<Flight<V, E>>,
}

impl<K, V, E> Drop for FlightHandle<K, V, E>
where
    K: Eq + Hash,
{
    fn drop(&mut self) {
        let mut map = self.flights.shards[self.shard]
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if map.get(&self.key).is_some_and(|weak| {
            weak.as_ptr() == Arc::as_ptr(&self.flight) && weak.strong_count() == 1
        }) {
            map.remove(&self.key);
        }
    }
}

pub struct CacheAside<K, V, E = CacheError>
where
    K: Clone + Eq + Hash + Send + Sync,
    V: Clone + Send + Sync,
    E: Clone + Send + Sync,
{
    cache: Arc<dyn Cache<K, V>>,
    flights: Arc<Flights<K, V, E>>,
    clear_gate: Arc<RwLock<()>>,
    generation: Arc<AtomicU64>,
}

impl<K, V, E> Clone for CacheAside<K, V, E>
where
    K: Clone + Eq + Hash + Send + Sync,
    V: Clone + Send + Sync,
    E: Clone + Send + Sync,
{
    fn clone(&self) -> Self {
        Self {
            cache: Arc::clone(&self.cache),
            flights: Arc::clone(&self.flights),
            clear_gate: Arc::clone(&self.clear_gate),
            generation: Arc::clone(&self.generation),
        }
    }
}

impl<K, V, E> CacheAside<K, V, E>
where
    K: Clone + Eq + Hash + Send + Sync,
    V: Clone + Send + Sync,
    E: Clone + Send + Sync,
{
    #[must_use]
    pub fn new<C>(cache: C) -> Self
    where
        C: Cache<K, V> + 'static,
    {
        Self::from_arc(Arc::new(cache))
    }

    #[must_use]
    pub fn from_arc(cache: Arc<dyn Cache<K, V>>) -> Self {
        Self {
            cache,
            flights: Arc::new(Flights::new()),
            clear_gate: Arc::new(RwLock::new(())),
            generation: Arc::new(AtomicU64::new(0)),
        }
    }

    /// # Errors
    ///
    /// Returns the loader error when the value is not cached and loading fails.
    pub async fn get_or_load<F, Fut>(&self, key: K, ttl: Duration, loader: F) -> Result<V, E>
    where
        F: FnOnce() -> Fut + Send,
        Fut: Future<Output = Result<V, E>> + Send,
    {
        if let Some(value) = self.read_cached(&key).await {
            return Ok(value);
        }
        let handle = self.acquire_flight(&key);
        let guard = handle.flight.gate.lock().await;
        let generation = self.generation.load(Ordering::SeqCst);
        if let Some(result) = share_result(&handle.flight, generation) {
            drop(guard);
            return result;
        }
        if let Some(value) = self.read_cached(&key).await {
            drop(guard);
            return Ok(value);
        }
        let result = loader().await;
        if let Ok(value) = &result {
            let _clear_gate = self.clear_gate.read().await;
            if self.generation.load(Ordering::SeqCst) == generation
                && let Err(error) = self
                    .cache
                    .insert_with_ttl(key.clone(), value.clone(), ttl)
                    .await
            {
                let error = error.to_string();
                torrentino_logger::warn!(Cache, "failed to store cache entry: {}", error);
            }
        }
        *handle
            .flight
            .result
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some((generation, Arc::new(result.clone())));
        drop(guard);
        result
    }

    /// # Errors
    ///
    /// Returns an error when the backend cannot remove the entry.
    pub async fn invalidate(&self, key: &K) -> Result<(), CacheError> {
        self.invalidate_many(std::slice::from_ref(key)).await
    }

    /// # Errors
    ///
    /// Returns an error when the backend cannot remove any entry.
    pub async fn invalidate_many(&self, keys: &[K]) -> Result<(), CacheError> {
        let mut first_error = None;
        for key in keys {
            let handle = self.acquire_flight(key);
            let _guard = handle.flight.gate.lock().await;
            *handle
                .flight
                .result
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = None;
            if let Err(error) = self.cache.remove(key).await
                && first_error.is_none()
            {
                first_error = Some(error);
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    /// # Errors
    ///
    /// Returns an error when the backend cannot clear the cache.
    pub async fn clear(&self) -> Result<(), CacheError> {
        let _clear_gate = self.clear_gate.write().await;
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.cache.clear().await
    }

    async fn read_cached(&self, key: &K) -> Option<V> {
        let result = match self.cache.get_sync(key) {
            Some(result) => result,
            None => self.cache.get(key).await,
        };
        match result {
            Ok(value) => value,
            Err(error) => {
                let error = error.to_string();
                torrentino_logger::warn!(Cache, "failed to read cache entry: {}", error);
                None
            }
        }
    }

    fn acquire_flight(&self, key: &K) -> FlightHandle<K, V, E> {
        let shard = shard_index(key);
        let handle_key = key.clone();
        let map_key = key.clone();
        let flight = {
            let mut map = self.flights.shards[shard]
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if let Some(weak) = map.get(key)
                && let Some(flight) = weak.upgrade()
            {
                flight
            } else {
                map.remove(key);
                let flight = Arc::new(Flight::new());
                map.insert(map_key, Arc::downgrade(&flight));
                flight
            }
        };
        FlightHandle {
            flights: Arc::clone(&self.flights),
            shard,
            key: handle_key,
            flight,
        }
    }
}

fn share_result<V, E>(flight: &Flight<V, E>, generation: u64) -> Option<Result<V, E>>
where
    V: Clone,
    E: Clone,
{
    let result = flight.result.lock().unwrap_or_else(PoisonError::into_inner);
    result
        .as_ref()
        .filter(|(stored_generation, _)| *stored_generation == generation)
        .map(|(_, result)| (**result).clone())
}

#[cfg(test)]
mod tests;
