//! Bind observations to one command, including nested game calls. This context
//! cannot escape into a timer or another socket. Failed writes discard their
//! pending game facts, but timing and direct AI attempts are still counted.
use super::{
    Command, Label, Metrics, commands,
    game::{self, Event, Stats},
    trace::{Details, Write},
};
use std::{cell::RefCell, future::Future, sync::Arc, time::Instant};

struct Context {
    metrics: Arc<Metrics>,
    events: RefCell<Vec<Event>>,
    details: RefCell<Details>,
}
tokio::task_local! { static CURRENT: Context; }
tokio::task_local! { static READ_PARENT: usize; }

fn begin(name: Label) -> Option<usize> {
    CURRENT
        .try_with(|ctx| {
            ctx.metrics.traces.as_ref()?;
            ctx.details
                .borrow_mut()
                .begin(name, READ_PARENT.try_with(|p| *p).ok())
        })
        .ok()
        .flatten()
}

/// Keep each child scoped to the future that issued the read. Concurrent
/// archive requests never borrow one another's transaction or timing.
pub(in crate::native) async fn read_span<T, E>(
    name: Label,
    task: impl Future<Output = Result<T, E>>,
) -> Result<T, E> {
    let lock = (name == crate::native::spans::Span::LOCK.label()).then(Instant::now);
    // A transaction may own an entire saved position. Pin it once.
    // Scoping a borrowed future avoids copying that position into
    // another task-local future on the worker stack.
    let task = std::pin::pin!(task);
    let result = match begin(name) {
        Some(index) => {
            let result = READ_PARENT.scope(index, task).await;
            CURRENT.with(|ctx| ctx.details.borrow_mut().finish(index, result.is_err()));
            result
        }
        None => task.await,
    };
    if let Some(at) = lock {
        let duration = at.elapsed().as_secs_f64();
        let _ = CURRENT.try_with(|ctx| {
            if ctx.metrics.endpoint.is_some() {
                ctx.metrics
                    .data
                    .lock()
                    .unwrap()
                    .contention
                    .locks
                    .entry([])
                    .or_default()
                    .record(super::LATENCY, duration);
            }
        });
    }
    result
}

pub(in crate::native) fn sync<T>(name: Label, work: impl FnOnce() -> T) -> T {
    sync_checked(name, work, |_| false)
}

pub(in crate::native) fn sync_result<T, E>(
    name: Label,
    work: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    sync_checked(name, work, Result::is_err)
}

fn sync_checked<T>(name: Label, work: impl FnOnce() -> T, failed: impl FnOnce(&T) -> bool) -> T {
    let Some(index) = begin(name) else {
        return work();
    };
    let result = READ_PARENT.sync_scope(index, work);
    CURRENT.with(|ctx| ctx.details.borrow_mut().finish(index, failed(&result)));
    result
}

pub(in crate::native) fn annotate(change: impl FnOnce(&mut Details)) {
    let _ = CURRENT.try_with(|ctx| {
        if ctx.metrics.traces.is_some() {
            change(&mut ctx.details.borrow_mut())
        }
    });
}

#[track_caller]
pub(in crate::native) fn failure(fault: crate::diagnostic::Fault) {
    let site = std::panic::Location::caller();
    let mut traced = false;
    annotate(|details| {
        traced = true;
        details
            .diagnostic
            .get_or_insert_with(|| crate::diagnostic::Diagnostic::capture_at(fault, site));
    });
    if !traced {
        crate::diagnostic::untraced(fault);
    }
}

pub(in crate::native) async fn operation<T>(
    metrics: Option<&Arc<Metrics>>,
    command: Option<&mut Command>,
    task: impl Future<Output = commands::Result<T>>,
) -> commands::Result<T> {
    let Some(metrics) = metrics else {
        return task.await;
    };
    let ctx = Context {
        metrics: metrics.clone(),
        events: Default::default(),
        details: Default::default(),
    };
    let start = Instant::now();
    CURRENT
        .scope(ctx, async move {
            let result = task.await;
            CURRENT.with(|c| {
                if result.is_ok() && !c.events.borrow().is_empty() {
                    let mut data = c.metrics.data.lock().unwrap();
                    for event in c.events.take() {
                        event.publish(&mut data.games);
                    }
                }
                if c.details.borrow().write == Write::Pending && result.is_err() {
                    c.details.borrow_mut().write = Write::RolledBack;
                }
                if let Some(command) = command {
                    command.details = c.details.take();
                } else if let Some(traces) = &c.metrics.traces {
                    traces.background(start, result.as_ref().err(), c.details.take());
                }
            });
            result
        })
        .await
}

pub(super) fn defer(collect: impl FnOnce(&mut Vec<Event>)) {
    let _ = CURRENT.try_with(|ctx| {
        if ctx.metrics.endpoint.is_some() {
            collect(&mut ctx.events.borrow_mut());
        }
    });
}

pub(in crate::native) fn start() -> Option<Instant> {
    CURRENT.try_with(|_| Instant::now()).ok()
}

pub(super) fn sample(name: Label, at: Instant, error: bool, record: impl FnOnce(&mut Stats, f64)) {
    let elapsed = at.elapsed();
    let _ = CURRENT.try_with(|ctx| {
        if ctx.metrics.endpoint.is_some() {
            record(
                &mut ctx.metrics.data.lock().unwrap().games,
                elapsed.as_secs_f64(),
            );
        }
        if ctx.metrics.traces.is_some() {
            ctx.details.borrow_mut().step(
                name,
                at,
                elapsed,
                error,
                READ_PARENT.try_with(|p| *p).ok(),
            );
        }
    });
}

pub(in crate::native) fn replayed() {
    let _ = CURRENT.try_with(|ctx| ctx.details.borrow_mut().write = Write::Replayed);
}

pub(in crate::native) fn write_started() {
    let _ = CURRENT.try_with(|ctx| ctx.details.borrow_mut().write = Write::Pending);
}

pub(in crate::native) fn retry() {
    let _ = CURRENT.try_with(|ctx| ctx.details.borrow_mut().retry = true);
}

#[track_caller]
pub(in crate::native) fn database_failure(error: &tokio_postgres::Error) {
    failure(crate::diagnostic::Fault::Database);
    // Never retain a raw server-supplied diagnostic, query, detail or SQLSTATE.
    let _ = CURRENT.try_with(|ctx| {
        let mut details = ctx.details.borrow_mut();
        details.database_failure = true;
        details.sql_state = trace7_database::native::diagnostic_code(error);
    });
}

pub(in crate::native) fn commit(started: Option<Instant>, error: bool) {
    if let Some(started) = started {
        let _ = CURRENT.try_with(|ctx| {
            ctx.details.borrow_mut().write = if error {
                Write::Unconfirmed
            } else {
                Write::Committed
            }
        });
        sample("db.commit", started, error, |stats, seconds| {
            stats
                .commit
                .entry([])
                .or_default()
                .record(game::COMMIT, seconds)
        });
    }
}

pub(in crate::native) struct Restore(Option<Instant>);
impl Restore {
    pub(in crate::native) fn new() -> Self {
        Self(start())
    }
    pub(in crate::native) fn success(mut self) {
        self.record(Some("cold"));
    }
    pub(in crate::native) fn warm(mut self) {
        self.record(Some("cached"));
    }
    fn record(&mut self, source: Option<&'static str>) {
        if let Some(started) = self.0.take() {
            sample("game.restore", started, source.is_none(), |s, t| {
                game::restore(s, source, t)
            });
        }
    }
}
impl Drop for Restore {
    fn drop(&mut self) {
        self.record(None);
    }
}

pub(in crate::native) fn reconstructed(
    started: Option<Instant>,
    op: &str,
    page: bool,
    steps: usize,
) {
    let Some(at) = started else { return };
    let path = match op {
        "history" => "history",
        "log" | "adminLog" | "spectatorLog" => {
            if page {
                "log_page"
            } else {
                "log"
            }
        }
        _ => return,
    };
    let _ = CURRENT.try_with(|ctx| {
        if ctx.metrics.traces.is_some() {
            ctx.details.borrow_mut().reconstruction(
                at,
                path,
                steps,
                READ_PARENT.try_with(|p| *p).ok(),
            );
        }
        if ctx.metrics.endpoint.is_none() {
            return;
        }
        let seconds = at.elapsed().as_secs_f64();
        defer(|pending| {
            pending.push(Event::Reconstruction {
                path,
                steps,
                seconds,
            })
        })
    });
}
