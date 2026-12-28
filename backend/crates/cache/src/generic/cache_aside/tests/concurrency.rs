use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use tokio::sync::oneshot;

use super::{CacheAside, CacheError, QuickCache};

#[tokio::test]
async fn coalesces_concurrent_loads() {
    let cache = Arc::new(CacheAside::<String, u64>::new(QuickCache::new(16)));
    let loads = Arc::new(AtomicUsize::new(0));
    let (started_tx, started_rx) = oneshot::channel();
    let (release_tx, release_rx) = oneshot::channel();
    let leader_cache = Arc::clone(&cache);
    let leader_loads = Arc::clone(&loads);
    let leader = tokio::spawn(async move {
        leader_cache
            .get_or_load(
                "key".to_owned(),
                Duration::from_secs(5),
                move || async move {
                    leader_loads.fetch_add(1, Ordering::SeqCst);
                    started_tx.send(()).unwrap();
                    release_rx.await.unwrap();
                    Ok::<_, CacheError>(7)
                },
            )
            .await
            .unwrap()
    });

    started_rx.await.unwrap();
    let mut waiters = Vec::new();
    let mut waiter_started = Vec::new();
    for _ in 0..7 {
        let cache = Arc::clone(&cache);
        let loads = Arc::clone(&loads);
        let (started_tx, started_rx) = oneshot::channel();
        waiter_started.push(started_rx);
        waiters.push(tokio::spawn(async move {
            started_tx.send(()).unwrap();
            cache
                .get_or_load(
                    "key".to_owned(),
                    Duration::from_secs(5),
                    move || async move {
                        loads.fetch_add(1, Ordering::SeqCst);
                        Ok::<_, CacheError>(9)
                    },
                )
                .await
                .unwrap()
        }));
    }
    for started_rx in waiter_started {
        started_rx.await.unwrap();
    }
    release_tx.send(()).unwrap();
    assert_eq!(leader.await.unwrap(), 7);
    for waiter in waiters {
        assert_eq!(waiter.await.unwrap(), 7);
    }
    assert_eq!(loads.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn clear_during_load_does_not_publish_stale_value() {
    let cache = Arc::new(CacheAside::<String, u64>::new(QuickCache::new(16)));
    let (started_tx, started_rx) = oneshot::channel();
    let (release_tx, release_rx) = oneshot::channel();
    let loads = Arc::new(AtomicUsize::new(0));
    let task_cache = Arc::clone(&cache);
    let task_loads = Arc::clone(&loads);
    let task = tokio::spawn(async move {
        task_cache
            .get_or_load(
                "key".to_owned(),
                Duration::from_secs(5),
                move || async move {
                    task_loads.fetch_add(1, Ordering::SeqCst);
                    started_tx.send(()).unwrap();
                    release_rx.await.unwrap();
                    Ok::<_, CacheError>(1)
                },
            )
            .await
            .unwrap()
    });

    started_rx.await.unwrap();
    cache.clear().await.unwrap();
    release_tx.send(()).unwrap();
    assert_eq!(task.await.unwrap(), 1);

    let reload_count = AtomicUsize::new(0);
    let value = cache
        .get_or_load("key".to_owned(), Duration::from_secs(5), || async {
            reload_count.fetch_add(1, Ordering::SeqCst);
            Ok::<_, CacheError>(2)
        })
        .await
        .unwrap();
    assert_eq!(value, 2);
    assert_eq!(reload_count.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn coalesces_concurrent_loader_errors() {
    let cache = Arc::new(CacheAside::<String, u64, CacheError>::new(QuickCache::new(
        16,
    )));
    let loads = Arc::new(AtomicUsize::new(0));
    let (started_tx, started_rx) = oneshot::channel();
    let (release_tx, release_rx) = oneshot::channel();
    let leader_cache = Arc::clone(&cache);
    let leader_loads = Arc::clone(&loads);
    let leader = tokio::spawn(async move {
        leader_cache
            .get_or_load(
                "key".to_owned(),
                Duration::from_secs(5),
                move || async move {
                    leader_loads.fetch_add(1, Ordering::SeqCst);
                    started_tx.send(()).unwrap();
                    release_rx.await.unwrap();
                    Err::<u64, _>(CacheError::new("loader failed"))
                },
            )
            .await
    });

    started_rx.await.unwrap();
    let mut waiters = Vec::new();
    let mut waiter_started = Vec::new();
    for _ in 0..8 {
        let cache = Arc::clone(&cache);
        let loads = Arc::clone(&loads);
        let (started_tx, started_rx) = oneshot::channel();
        waiter_started.push(started_rx);
        waiters.push(tokio::spawn(async move {
            started_tx.send(()).unwrap();
            cache
                .get_or_load(
                    "key".to_owned(),
                    Duration::from_secs(5),
                    move || async move {
                        loads.fetch_add(1, Ordering::SeqCst);
                        Ok::<_, CacheError>(9)
                    },
                )
                .await
        }));
    }
    for started_rx in waiter_started {
        started_rx.await.unwrap();
    }
    release_tx.send(()).unwrap();
    assert!(leader.await.unwrap().is_err());
    for waiter in waiters {
        assert!(waiter.await.unwrap().is_err());
    }
    assert_eq!(loads.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn cancelled_loader_removes_flight_entry() {
    let cache = Arc::new(CacheAside::<String, u64, CacheError>::new(QuickCache::new(
        16,
    )));
    let (started_tx, started_rx) = oneshot::channel();
    let task_cache = Arc::clone(&cache);
    let task = tokio::spawn(async move {
        task_cache
            .get_or_load(
                "key".to_owned(),
                Duration::from_secs(5),
                move || async move {
                    started_tx.send(()).unwrap();
                    std::future::pending::<Result<u64, CacheError>>().await
                },
            )
            .await
    });
    started_rx.await.unwrap();
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    let entries = cache
        .flights
        .shards
        .iter()
        .map(|shard| shard.lock().unwrap().len())
        .sum::<usize>();
    assert_eq!(entries, 0);
}

#[tokio::test]
async fn invalidation_waits_for_inflight_load_and_removes_result() {
    let cache = Arc::new(CacheAside::<String, u64, CacheError>::new(QuickCache::new(
        16,
    )));
    let loads = Arc::new(AtomicUsize::new(0));
    let (started_tx, started_rx) = oneshot::channel();
    let (release_tx, release_rx) = oneshot::channel();
    let leader_cache = Arc::clone(&cache);
    let leader_loads = Arc::clone(&loads);
    let leader = tokio::spawn(async move {
        leader_cache
            .get_or_load(
                "key".to_owned(),
                Duration::from_secs(5),
                move || async move {
                    leader_loads.fetch_add(1, Ordering::SeqCst);
                    started_tx.send(()).unwrap();
                    release_rx.await.unwrap();
                    Ok::<_, CacheError>(1)
                },
            )
            .await
    });

    started_rx.await.unwrap();
    let (invalidate_started_tx, invalidate_started_rx) = oneshot::channel();
    let invalidate_cache = Arc::clone(&cache);
    let invalidation = tokio::spawn(async move {
        invalidate_started_tx.send(()).unwrap();
        invalidate_cache.invalidate(&"key".to_owned()).await
    });
    invalidate_started_rx.await.unwrap();
    release_tx.send(()).unwrap();
    assert_eq!(leader.await.unwrap().unwrap(), 1);
    invalidation.await.unwrap().unwrap();

    let reload = cache
        .get_or_load("key".to_owned(), Duration::from_secs(5), || async {
            loads.fetch_add(1, Ordering::SeqCst);
            Ok::<_, CacheError>(2)
        })
        .await
        .unwrap();
    assert_eq!(reload, 2);
    assert_eq!(loads.load(Ordering::SeqCst), 2);
}
