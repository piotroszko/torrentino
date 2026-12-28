mod concurrency;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;

use crate::backends::quick_cache::QuickCache;
use crate::generic::cache_aside::CacheAside;
use crate::{Cache, CacheError};

#[tokio::test]
async fn caches_loaded_value_until_ttl_expires() {
    let cache = CacheAside::new(QuickCache::new(16));
    let loads = AtomicUsize::new(0);
    let key = "key".to_owned();

    let first = cache
        .get_or_load(key.clone(), Duration::from_millis(200), || async {
            loads.fetch_add(1, Ordering::SeqCst);
            Ok::<_, CacheError>(42)
        })
        .await
        .unwrap();
    assert_eq!(first, 42);

    let second = cache
        .get_or_load(key.clone(), Duration::from_millis(200), || async {
            loads.fetch_add(1, Ordering::SeqCst);
            Ok::<_, CacheError>(99)
        })
        .await
        .unwrap();
    assert_eq!(second, 42);
    assert_eq!(loads.load(Ordering::SeqCst), 1);

    tokio::time::sleep(Duration::from_millis(350)).await;
    let third = cache
        .get_or_load(key, Duration::from_millis(200), || async {
            loads.fetch_add(1, Ordering::SeqCst);
            Ok::<_, CacheError>(99)
        })
        .await
        .unwrap();
    assert_eq!(third, 99);
    assert_eq!(loads.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn invalidate_forces_reload() {
    let cache = CacheAside::new(QuickCache::new(16));
    let loads = AtomicUsize::new(0);
    let key = "key".to_owned();
    let load = |value: u64| {
        let loads = &loads;
        move || async move {
            loads.fetch_add(1, Ordering::SeqCst);
            Ok::<_, CacheError>(value)
        }
    };

    assert_eq!(
        cache
            .get_or_load(key.clone(), Duration::from_secs(5), load(1))
            .await
            .unwrap(),
        1
    );
    cache.invalidate(&key).await.unwrap();
    assert_eq!(
        cache
            .get_or_load(key, Duration::from_secs(5), load(2))
            .await
            .unwrap(),
        2
    );
    assert_eq!(loads.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn loader_errors_are_not_cached() {
    let cache = CacheAside::new(QuickCache::new(16));
    let loads = AtomicUsize::new(0);
    let key = "key".to_owned();
    for _ in 0..2 {
        let result = cache
            .get_or_load(key.clone(), Duration::from_secs(5), || async {
                loads.fetch_add(1, Ordering::SeqCst);
                Err::<u64, _>(CacheError::new("loader failed"))
            })
            .await;
        assert!(result.is_err());
    }
    assert_eq!(loads.load(Ordering::SeqCst), 2);
}

struct FailingCache;

#[async_trait]
impl Cache<String, u64> for FailingCache {
    async fn get(&self, _key: &String) -> Result<Option<u64>, CacheError> {
        Err(CacheError::new("get failed"))
    }

    async fn insert(&self, _key: String, _value: u64) -> Result<(), CacheError> {
        Err(CacheError::new("insert failed"))
    }

    async fn insert_with_ttl(
        &self,
        _key: String,
        _value: u64,
        _ttl: Duration,
    ) -> Result<(), CacheError> {
        Err(CacheError::new("insert failed"))
    }

    async fn remove(&self, _key: &String) -> Result<Option<u64>, CacheError> {
        Err(CacheError::new("remove failed"))
    }

    async fn clear(&self) -> Result<(), CacheError> {
        Err(CacheError::new("clear failed"))
    }
}

#[tokio::test]
async fn cache_backend_failures_fall_back_to_loader() {
    let cache = CacheAside::new(FailingCache);
    let loads = AtomicUsize::new(0);
    let key = "key".to_owned();
    for _ in 0..2 {
        let value = cache
            .get_or_load(key.clone(), Duration::from_secs(5), || async {
                loads.fetch_add(1, Ordering::SeqCst);
                Ok::<_, CacheError>(9)
            })
            .await
            .unwrap();
        assert_eq!(value, 9);
    }
    assert_eq!(loads.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn invalidate_surfaces_backend_error() {
    let cache = CacheAside::<String, u64, CacheError>::new(FailingCache);
    assert!(cache.invalidate(&"key".to_owned()).await.is_err());
}
