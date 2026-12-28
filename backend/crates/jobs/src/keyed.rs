use std::collections::HashSet;
use std::hash::Hash;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::task::JoinHandle;

struct State<K> {
    active: HashSet<K>,
    tasks: Vec<JoinHandle<()>>,
}

pub struct KeyedJobs<K = String> {
    state: Arc<Mutex<State<K>>>,
}

impl<K> Clone for KeyedJobs<K> {
    fn clone(&self) -> Self {
        Self {
            state: Arc::clone(&self.state),
        }
    }
}

impl<K> Default for KeyedJobs<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K> KeyedJobs<K> {
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                active: HashSet::new(),
                tasks: Vec::new(),
            })),
        }
    }
}

impl<K> KeyedJobs<K>
where
    K: Clone + Eq + Hash + Send + Sync + 'static,
{
    /// # Panics
    ///
    /// Panics when called outside a Tokio runtime.
    pub fn schedule<F>(&self, key: K, future: F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if !state.active.insert(key.clone()) {
            drop(state);
            return;
        }
        let lease = ActiveLease {
            state: Arc::clone(&self.state),
            key,
        };
        let task = tokio::spawn(async move {
            let _lease = lease;
            future.await;
        });
        state.tasks.retain(|task| !task.is_finished());
        state.tasks.push(task);
        drop(state);
    }

    pub async fn wait(&self) {
        loop {
            let pending = {
                let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
                std::mem::take(&mut state.tasks)
            };
            if pending.is_empty() {
                return;
            }
            for task in pending {
                let _ = task.await;
            }
        }
    }
}

struct ActiveLease<K: Eq + Hash> {
    state: Arc<Mutex<State<K>>>,
    key: K,
}

impl<K: Eq + Hash> Drop for ActiveLease<K> {
    fn drop(&mut self) {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .active
            .remove(&self.key);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tokio::sync::{Notify, oneshot};

    use super::KeyedJobs;

    #[tokio::test]
    async fn coalesces_active_keys_and_waits_for_completion() {
        let jobs = KeyedJobs::<String>::new();
        let runs = Arc::new(AtomicUsize::new(0));
        let (started_tx, started_rx) = oneshot::channel();
        let release = Arc::new(Notify::new());
        let first_runs = Arc::clone(&runs);
        let first_release = Arc::clone(&release);
        jobs.schedule("a".to_owned(), async move {
            first_runs.fetch_add(1, Ordering::SeqCst);
            let _ = started_tx.send(());
            first_release.notified().await;
        });
        started_rx.await.unwrap();

        let duplicate_runs = Arc::clone(&runs);
        jobs.schedule("a".to_owned(), async move {
            duplicate_runs.fetch_add(1, Ordering::SeqCst);
        });
        let second_runs = Arc::clone(&runs);
        jobs.schedule("b".to_owned(), async move {
            second_runs.fetch_add(1, Ordering::SeqCst);
        });
        release.notify_one();
        jobs.wait().await;
        assert_eq!(runs.load(Ordering::SeqCst), 2);

        let repeated_runs = Arc::clone(&runs);
        jobs.schedule("a".to_owned(), async move {
            repeated_runs.fetch_add(1, Ordering::SeqCst);
        });
        jobs.wait().await;
        assert_eq!(runs.load(Ordering::SeqCst), 3);
    }
}
