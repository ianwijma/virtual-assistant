//! Lets a worker thread notice at once that nobody reads its output stream any
//! more, even while it waits on an upstream that has nothing to give.

use std::pin::Pin;
use std::task::{Context, Poll};

use futures::channel::oneshot;
use futures::future::{Either, select};
use futures::{Stream, StreamExt};

/// An output stream that tells the worker when it is dropped.
pub(crate) struct Watched<S> {
    inner: S,
    _alive: oneshot::Sender<()>,
}

impl<S: Stream + Unpin> Stream for Watched<S> {
    type Item = S::Item;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<S::Item>> {
        Pin::new(&mut self.inner).poll_next(cx)
    }
}

/// The worker's end: resolves when the output stream is dropped.
pub(crate) struct OutputDropped(oneshot::Receiver<()>);

/// Tie a signal to the lifetime of an output stream.
pub(crate) fn watch<S: Stream + Unpin>(output: S) -> (Watched<S>, OutputDropped) {
    let (alive, dropped) = oneshot::channel();
    (
        Watched {
            inner: output,
            _alive: alive,
        },
        OutputDropped(dropped),
    )
}

impl OutputDropped {
    /// The next item of `upstream`, or `None` when it ends or the output
    /// stream is dropped first. The drop is checked first, so a dropped output
    /// wins over an item that is ready too.
    pub(crate) async fn next_of<S: Stream + Unpin>(&mut self, upstream: &mut S) -> Option<S::Item> {
        match select(&mut self.0, upstream.next()).await {
            Either::Left(_) => None,
            Either::Right((item, _)) => item,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use futures::channel::mpsc::unbounded;
    use futures::executor::block_on;
    use futures::stream;

    use super::*;

    #[test]
    fn a_worker_waiting_on_silence_ends_when_the_output_is_dropped() {
        let (_chunks_tx, chunks_rx) = unbounded::<u8>();
        let (output, mut dropped) = watch(chunks_rx);
        let (done_tx, done_rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut upstream = stream::pending::<u8>();
            block_on(dropped.next_of(&mut upstream));
            let _ = done_tx.send(());
        });
        assert!(done_rx.recv_timeout(Duration::from_millis(100)).is_err());
        drop(output);
        assert!(done_rx.recv_timeout(Duration::from_secs(2)).is_ok());
    }
}
