//! Bound the lifetime of a stalled HTTP stream, including slow readers of
//! large assets. After upgrade the socket has its own ping/pong deadlines.
use std::{
    io,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    task::{Context, Poll},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::TcpStream,
    time::{Instant, sleep_until},
};

pub struct Activity {
    stream: TcpStream,
    start: Instant,
    last: Arc<AtomicU64>,
}

impl Activity {
    pub fn track(stream: TcpStream) -> (Self, impl Future<Output = ()>) {
        let start = Instant::now();
        let last = Arc::new(AtomicU64::new(0));
        let io = Self {
            stream,
            start,
            last: last.clone(),
        };
        let deadline = async move {
            let mut seen = 0;
            loop {
                sleep_until(start + Duration::from_millis(seen + 45_000)).await;
                let next = last.load(Ordering::Relaxed);
                if seen == next {
                    break;
                }
                seen = next;
            }
        };
        (io, deadline)
    }

    fn touch(&self) {
        self.last
            .store(self.start.elapsed().as_millis() as u64, Ordering::Relaxed);
    }
}

impl AsyncRead for Activity {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        let result = Pin::new(&mut self.stream).poll_read(cx, buf);
        if buf.filled().len() > before {
            self.touch()
        }
        result
    }
}

impl AsyncWrite for Activity {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let result = Pin::new(&mut self.stream).poll_write(cx, buf);
        if let Poll::Ready(Ok(1..)) = result {
            self.touch()
        }
        result
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}
