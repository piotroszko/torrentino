use tokio::sync::{mpsc, oneshot};

pub struct SerialWorker<M> {
    sender: mpsc::UnboundedSender<M>,
}

impl<M> Clone for SerialWorker<M> {
    fn clone(&self) -> Self {
        Self {
            sender: self.sender.clone(),
        }
    }
}

impl<M> SerialWorker<M>
where
    M: Send + 'static,
{
    /// # Panics
    ///
    /// Panics when called outside a Tokio runtime.
    #[must_use]
    pub fn spawn<F, Fut>(mut handler: F) -> Self
    where
        F: FnMut(M) -> Fut + Send + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        let (sender, mut receiver) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            while let Some(message) = receiver.recv().await {
                handler(message).await;
            }
        });
        Self { sender }
    }

    #[must_use]
    pub fn send(&self, message: M) -> bool {
        self.sender.send(message).is_ok()
    }

    #[must_use]
    pub async fn request<C, R>(&self, make: C) -> Option<R>
    where
        C: FnOnce(oneshot::Sender<R>) -> M,
    {
        let (reply, response) = oneshot::channel();
        if !self.send(make(reply)) {
            return None;
        }
        response.await.ok()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use tokio::sync::oneshot;

    use super::SerialWorker;

    enum Command {
        Record(u32),
        Echo(u32, oneshot::Sender<u32>),
    }

    #[tokio::test]
    async fn processes_messages_in_fifo_order_and_replies() {
        let observed = Arc::new(Mutex::new(Vec::new()));
        let handle = Arc::clone(&observed);
        let worker = SerialWorker::spawn(move |command: Command| {
            let handle = Arc::clone(&handle);
            async move {
                match command {
                    Command::Record(value) => handle.lock().unwrap().push(value),
                    Command::Echo(value, reply) => {
                        handle.lock().unwrap().push(value);
                        let _ = reply.send(value * 2);
                    }
                }
            }
        });
        assert!(worker.send(Command::Record(1)));
        assert!(worker.send(Command::Record(2)));
        assert!(worker.send(Command::Record(3)));
        let echoed = worker
            .request(|reply| Command::Echo(4, reply))
            .await
            .unwrap();
        assert_eq!(echoed, 8);
        assert_eq!(*observed.lock().unwrap(), [1, 2, 3, 4]);
    }
}
