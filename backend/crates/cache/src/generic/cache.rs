use std::time::Duration;

use async_trait::async_trait;

use crate::CacheError;

#[async_trait]
pub trait Cache<K, V>: Send + Sync
where
    K: Send + Sync,
    V: Send + Sync,
{
    /// # Errors
    ///
    /// Returns an error when the backend cannot read the entry.
    async fn get(&self, key: &K) -> Result<Option<V>, CacheError>;

    /// # Errors
    ///
    /// Returns an error when the backend cannot read the entry.
    fn get_sync(&self, _key: &K) -> Option<Result<Option<V>, CacheError>> {
        None
    }

    /// # Errors
    ///
    /// Returns an error when the backend cannot store the entry.
    async fn insert(&self, key: K, value: V) -> Result<(), CacheError>;

    /// # Errors
    ///
    /// Returns an error when the backend cannot store the entry.
    async fn insert_with_ttl(&self, key: K, value: V, ttl: Duration) -> Result<(), CacheError>;

    /// # Errors
    ///
    /// Returns an error when the backend cannot remove the entry.
    async fn remove(&self, key: &K) -> Result<Option<V>, CacheError>;

    /// # Errors
    ///
    /// Returns an error when the backend cannot clear the cache.
    async fn clear(&self) -> Result<(), CacheError>;
}
