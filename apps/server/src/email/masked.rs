//! Keeps the app password out of the IMAP client's trace lines.
//!
//! async-imap writes every command it sends to a `trace` log line, the LOGIN
//! command (and an AUTHENTICATE answer) included. So the client is given a
//! placeholder as the password, and this stream swaps the placeholder for the
//! real password on its way to the server. The client never holds the
//! password, so no trace line of it can.

use std::fmt;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll, ready};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// A stream that puts `password` where `placeholder` is written.
pub struct Masked<T> {
    inner: T,
    placeholder: Vec<u8>,
    /// The password, as the client would have quoted it.
    password: Vec<u8>,
    /// The swapped bytes of the write in progress, and how many were sent.
    pending: Vec<u8>,
    sent: usize,
}

impl<T> Masked<T> {
    /// Wrap `inner`. `placeholder` must not occur in anything else that is sent.
    pub fn new(inner: T, placeholder: &str, password: &str) -> Self {
        Self {
            inner,
            placeholder: placeholder.as_bytes().to_vec(),
            password: password
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
                .into_bytes(),
            pending: Vec::new(),
            sent: 0,
        }
    }
}

// Not derived: a derived impl would print the password.
impl<T> fmt::Debug for Masked<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Masked")
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for Masked<T> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for Masked<T> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        if this.pending.is_empty() {
            match find(buf, &this.placeholder) {
                None => return Pin::new(&mut this.inner).poll_write(cx, buf),
                Some(at) => {
                    let mut swapped = buf[..at].to_vec();
                    swapped.extend_from_slice(&this.password);
                    swapped.extend_from_slice(&buf[at + this.placeholder.len()..]);
                    this.pending = swapped;
                    this.sent = 0;
                }
            }
        }
        // The caller offers the same bytes again until all are taken.
        while this.sent < this.pending.len() {
            let written =
                ready!(Pin::new(&mut this.inner).poll_write(cx, &this.pending[this.sent..]))?;
            if written == 0 {
                return Poll::Ready(Err(io::ErrorKind::WriteZero.into()));
            }
            this.sent += written;
        }
        this.pending.clear();
        Poll::Ready(Ok(buf.len()))
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}
