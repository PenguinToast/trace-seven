//! Bound expensive reads before they can borrow game connections. A queued
//! archive request holds neither a snapshot nor a database lease.
use super::spans::Span;
use tokio::sync::{AcquireError, Semaphore, SemaphorePermit};

pub(super) const CAPACITY: usize = 2;
pub(super) struct Admission(Semaphore);

impl Default for Admission {
    fn default() -> Self {
        Self(Semaphore::new(CAPACITY))
    }
}

pub(super) struct Slot<'a> {
    // Drop accounting before releasing a permit to the next request.
    #[cfg(feature = "native-metrics")]
    _active: super::metrics::Active,
    _permit: SemaphorePermit<'a>,
}

impl Admission {
    pub(super) async fn enter<'a>(
        state: &'a super::State,
        op: &str,
    ) -> Result<Option<Slot<'a>>, AcquireError> {
        state
            .archive_admission
            .acquire(
                op,
                #[cfg(feature = "native-metrics")]
                state.telemetry.as_ref(),
            )
            .await
    }

    async fn acquire(
        &self,
        op: &str,
        #[cfg(feature = "native-metrics")] metrics: Option<
            &std::sync::Arc<super::metrics::Metrics>,
        >,
    ) -> Result<Option<Slot<'_>>, AcquireError> {
        if op != "resume" && !crate::app::ARCHIVE.contains(&op) {
            return Ok(None);
        }
        #[cfg(feature = "native-metrics")]
        let waiting = super::metrics::Waiting::archive(metrics);
        let permit = Span::ADMISSION.run(self.0.acquire()).await?;
        Ok(Some(Slot {
            _permit: permit,
            #[cfg(feature = "native-metrics")]
            _active: waiting.acquired(),
        }))
    }

    #[cfg(test)]
    async fn unmetered(&self, op: &str) -> Result<Option<Slot<'_>>, AcquireError> {
        self.acquire(
            op,
            #[cfg(feature = "native-metrics")]
            None,
        )
        .await
    }
}

/// Database streams commonly have many rows buffered. An await on an
/// already-ready row won't hand the worker back to other matches. Yield
/// during reconstruction, including a cold seek from the opening.
pub(super) struct Slice(std::time::Instant);

impl Slice {
    pub(super) fn start() -> Self {
        Self(std::time::Instant::now())
    }
    pub(super) async fn checkpoint(&mut self) {
        if self.0.elapsed() >= std::time::Duration::from_millis(2) {
            tokio::task::yield_now().await;
            self.0 = std::time::Instant::now();
        }
    }
}

/// Compression can run longer than a reconstruction slice and has no
/// intermediate await point. Release the worker for other sockets.
pub(super) fn finish<T>(work: impl FnOnce() -> T) -> T {
    use tokio::runtime::{Handle, RuntimeFlavor};
    match Handle::current().runtime_flavor() {
        RuntimeFlavor::MultiThread => tokio::task::block_in_place(work),
        _ => work(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn saturated_replays_do_not_block_live_reads_and_cancellation_returns_capacity() {
        let lanes = Admission::default();
        let first = lanes.unmetered("replay").await.unwrap().unwrap();
        let _second = lanes.unmetered("linkedReplay").await.unwrap().unwrap();
        let mut blocked = Box::pin(lanes.unmetered("adminReplay"));
        tokio::select! {
            biased;
            _ = &mut blocked => panic!("replay escaped admission"),
            now = lanes.unmetered("watch") => assert!(now.unwrap().is_none()),
        }
        drop(blocked);
        drop(first);
        assert!(lanes.unmetered("log").await.unwrap().is_some());
    }
}
