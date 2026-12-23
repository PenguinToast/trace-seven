//! Closed vocabulary for command timings. Instrumentation receives only the
//! stage and its success bit. No query, action, seat or result is exported.
//! Without OTLP support, the original operation runs directly.
use crate::diagnostic::Fault;

#[track_caller]
pub(super) fn database_failure(_error: &tokio_postgres::Error) {
    #[cfg(feature = "native-metrics")]
    super::metrics::observe::database_failure(_error);
    #[cfg(not(feature = "native-metrics"))]
    crate::diagnostic::untraced(Fault::Database);
}

#[track_caller]
pub(super) fn command_failure() {
    #[cfg(feature = "native-metrics")]
    super::metrics::observe::failure(Fault::Internal);
    #[cfg(not(feature = "native-metrics"))]
    crate::diagnostic::untraced(Fault::Internal);
}

#[derive(Clone, Copy)]
pub(super) struct Span(&'static str);

impl Span {
    pub const ADMISSION: Self = Self("ws.admission");
    pub const POOL_WAIT: Self = Self("db.pool_wait");
    pub const CONNECT: Self = Self("db.connect");
    pub const LOCK: Self = Self("db.lock");
    pub const TRANSACTION: Self = Self("db.transaction");
    pub const AUTHORIZE: Self = Self("ws.authorize");
    pub const DISPATCH: Self = Self("ws.dispatch");
    pub const RECEIPT: Self = Self("db.receipt");
    pub const TIMELINE: Self = Self("db.timeline");
    pub const EXPAND: Self = Self("game.expand");
    pub const REPLAY: Self = Self("db.archive_read");
    pub const GET: Self = Self("db.get");
    pub const SAVE: Self = Self("db.save");
    pub const NOTIFY: Self = Self("db.notify");
    pub const COMMIT: Self = Self("db.commit");
    pub const ROLLBACK: Self = Self("db.rollback");
    pub const APPLY: Self = Self("game.apply");
    pub const PROJECT: Self = Self("game.project");
    pub const ENCODE: Self = Self("game.encode");
    pub const RECOVER: Self = Self("game.recover");

    #[cfg(feature = "native-metrics")]
    pub(super) const fn label(&self) -> &'static str {
        self.0
    }

    pub fn run<T, E>(
        self,
        task: impl Future<Output = Result<T, E>>,
    ) -> impl Future<Output = Result<T, E>> {
        #[cfg(feature = "native-metrics")]
        return super::metrics::observe::read_span(self.0, task);
        #[cfg(not(feature = "native-metrics"))]
        {
            let _ = self.0;
            task
        }
    }

    pub async fn wait<T>(self, task: impl Future<Output = T>) -> T {
        let Ok(value) = self
            .run(async { Ok::<_, std::convert::Infallible>(task.await) })
            .await;
        value
    }

    pub fn sync_result<T, E>(self, work: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
        #[cfg(feature = "native-metrics")]
        return super::metrics::observe::sync_result(self.0, work);
        #[cfg(not(feature = "native-metrics"))]
        work()
    }

    pub fn sync<T>(self, work: impl FnOnce() -> T) -> T {
        #[cfg(feature = "native-metrics")]
        return super::metrics::observe::sync(self.0, work);
        #[cfg(not(feature = "native-metrics"))]
        work()
    }
}
