//! The threads that hold the microphone, so that others can wait until every
//! one of them has let it go. Apart from `device`, so that its test runs
//! without a sound library.

use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

use futures::channel::oneshot;

/// The thread of one stream. It may hold the device until it is gone.
#[derive(Default)]
pub struct Worker {
    gone: Mutex<bool>,
    left: Condvar,
}

impl Worker {
    fn is_gone(&self) -> bool {
        *self.gone.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Block until it is gone.
    fn wait(&self) {
        let gone = self.gone.lock().unwrap_or_else(|e| e.into_inner());
        let _gone = self.left.wait_while(gone, |gone| !*gone);
    }

    /// Block until it is gone, or until `deadline`.
    pub fn wait_until(&self, deadline: Instant) {
        let gone = self.gone.lock().unwrap_or_else(|e| e.into_inner());
        let left = deadline.saturating_duration_since(Instant::now());
        let _gone = self.left.wait_timeout_while(gone, left, |gone| !*gone);
    }
}

/// Held by a worker's thread: it is gone when this is dropped.
pub struct WorkerGuard(Arc<Worker>);

impl Drop for WorkerGuard {
    fn drop(&mut self) {
        *self.0.gone.lock().unwrap_or_else(|e| e.into_inner()) = true;
        self.0.left.notify_all();
    }
}

/// The workers that are not gone yet.
#[derive(Clone, Default)]
pub struct Workers(Arc<Mutex<Vec<Arc<Worker>>>>);

impl Workers {
    fn running(&self) -> Vec<Arc<Worker>> {
        let mut workers = self.0.lock().unwrap_or_else(|e| e.into_inner());
        workers.retain(|worker| !worker.is_gone());
        workers.clone()
    }

    /// Add one. Gives its guard, and those that run already.
    pub fn start(&self) -> (WorkerGuard, Vec<Arc<Worker>>) {
        let running = self.running();
        let worker = Arc::new(Worker::default());
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(worker.clone());
        (WorkerGuard(worker), running)
    }

    /// Wait until those that run now are gone.
    pub async fn all_gone(&self) {
        let running = self.running();
        if running.is_empty() {
            return;
        }
        let (gone_tx, gone_rx) = oneshot::channel::<()>();
        std::thread::spawn(move || {
            for worker in running {
                worker.wait();
            }
            let _ = gone_tx.send(());
        });
        let _ = gone_rx.await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::FutureExt;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn the_microphone_is_released_when_every_worker_is_gone() {
        let workers = Workers::default();
        assert!(workers.all_gone().now_or_never().is_some(), "none runs");
        let (first, before) = workers.start();
        assert!(before.is_empty());
        let (second, before) = workers.start();
        assert_eq!(before.len(), 1, "the new one waits for the old one");
        let started = Instant::now();
        before[0].wait_until(started + Duration::from_millis(20));
        assert!(
            started.elapsed() >= Duration::from_millis(20),
            "but not for ever"
        );

        let (all_tx, all_rx) = mpsc::channel();
        let waiting = workers.clone();
        std::thread::spawn(move || {
            futures::executor::block_on(waiting.all_gone());
            let _ = all_tx.send(());
        });
        drop(second);
        let wait = Duration::from_millis(100);
        assert!(all_rx.recv_timeout(wait).is_err(), "one still runs");
        drop(first);
        assert!(all_rx.recv_timeout(Duration::from_secs(5)).is_ok());
    }
}
