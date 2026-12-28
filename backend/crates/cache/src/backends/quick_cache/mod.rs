use std::hash::Hash;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use quick_cache::sync::Cache as QuickCacheInner;

use crate::{Cache, CacheError};

#[derive(Clone)]
struct Entry<V> {
    value: V,
    expires_at: Option<Instant>,
}

impl<V> Entry<V> {
    const fn permanent(value: V) -> Self {
        Self {
            value,
            expires_at: None,
        }
    }

    fn expiring(value: V, ttl: Duration) -> Self {
        let expires_at = Instant::now().checked_add(ttl).unwrap_or_else(Instant::now);
        Self {
            value,
            expires_at: Some(expires_at),
        }
    }

    fn is_expired(&self) -> bool {
        self.expires_at
            .is_some_and(|expires_at| Instant::now() >= expires_at)
    }
}

pub struct QuickCache<K, V> {
    inner: QuickCacheInner<K, Entry<V>>,
}

impl<K, V> QuickCache<K, V>
where
    K: Eq + Hash,
    V: Clone,
{
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            inner: QuickCacheInner::new(capacity),
        }
    }

    fn get_now(&self, key: &K) -> Option<V> {
        let entry = self.inner.get(key)?;
        if entry.is_expired() {
            self.inner.remove_if(key, Entry::is_expired);
            return None;
        }
        Some(entry.value)
    }
}

#[async_trait]
impl<K, V> Cache<K, V> for QuickCache<K, V>
where
    K: Eq + Hash + Send + Sync,
    V: Clone + Send + Sync,
{
    fn get_sync(&self, key: &K) -> Option<Result<Option<V>, CacheError>> {
        Some(Ok(self.get_now(key)))
    }

    async fn get(&self, key: &K) -> Result<Option<V>, CacheError> {
        Ok(self.get_now(key))
    }

    async fn insert(&self, key: K, value: V) -> Result<(), CacheError> {
        self.inner.insert(key, Entry::permanent(value));
        Ok(())
    }

    async fn insert_with_ttl(&self, key: K, value: V, ttl: Duration) -> Result<(), CacheError> {
        if ttl.is_zero() {
            self.inner.remove(&key);
            return Ok(());
        }
        self.inner.insert(key, Entry::expiring(value, ttl));
        Ok(())
    }

    async fn remove(&self, key: &K) -> Result<Option<V>, CacheError> {
        Ok(self.inner.remove(key).map(|(_, entry)| entry.value))
    }

    async fn clear(&self) -> Result<(), CacheError> {
        self.inner.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::QuickCache;
    use crate::{Cache, CacheError};

    #[tokio::test]
    async fn supports_crud_operations() -> Result<(), CacheError> {
        let cache = QuickCache::new(8);
        assert_eq!(cache.get(&"missing".to_owned()).await?, None);

        cache.insert("key".to_owned(), 42).await?;
        assert_eq!(cache.get(&"key".to_owned()).await?, Some(42));

        assert_eq!(cache.remove(&"key".to_owned()).await?, Some(42));
        assert_eq!(cache.remove(&"key".to_owned()).await?, None);

        cache.insert("left".to_owned(), 1).await?;
        cache.clear().await?;
        assert_eq!(cache.get(&"left".to_owned()).await?, None);
        Ok(())
    }

    #[tokio::test]
    async fn evicts_entries_beyond_capacity() {
        let cache = QuickCache::new(1);
        cache.insert("a", 1).await.unwrap();
        cache.insert("b", 2).await.unwrap();
        assert_eq!(cache.get(&"a").await.unwrap(), None);
        assert_eq!(cache.get(&"b").await.unwrap(), Some(2));
    }

    #[tokio::test]
    async fn expires_entries_after_ttl() {
        let cache = QuickCache::new(8);
        cache
            .insert_with_ttl("key", 1, std::time::Duration::from_millis(200))
            .await
            .unwrap();
        assert_eq!(cache.get(&"key").await.unwrap(), Some(1));
        std::thread::sleep(std::time::Duration::from_millis(350));
        assert_eq!(cache.get(&"key").await.unwrap(), None);
    }

    #[tokio::test]
    async fn zero_ttl_removes_existing_entry() {
        let cache = QuickCache::new(8);
        cache.insert("key", 1).await.unwrap();
        cache
            .insert_with_ttl("key", 2, std::time::Duration::ZERO)
            .await
            .unwrap();
        assert_eq!(cache.get(&"key").await.unwrap(), None);
    }

    #[tokio::test]
    async fn usable_as_trait_object() -> Result<(), CacheError> {
        let cache: Arc<dyn Cache<String, u64>> = Arc::new(QuickCache::new(2));
        cache.insert("a".to_owned(), 1).await?;
        assert_eq!(cache.get(&"a".to_owned()).await?, Some(1));
        Ok(())
    }
}
