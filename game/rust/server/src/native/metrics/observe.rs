//! Bind observations to one command, including nested game calls. This context
//! cannot escape into a timer or another socket. Failed writes discard their
//! pending game facts, but timing and direct AI attempts are still counted.
use super::{
    Command, Label, Metrics,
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

/// Keep each child scoped to the future that issued the read. Concurrent
/// archive requests never borrow one another's transaction or timing.
pub(in crate::native) async fn read_span<T, E>(
    name: Label,
    task: impl Future<Output = Result<T, E>>,
) -> Result<T, E> {
    let index = CURRENT
        .try_with(|ctx| {
            ctx.metrics.traces.as_ref()?;
            ctx.details
                .borrow_mut()
                .begin(name, READ_PARENT.try_with(|p| *p).ok())
        })
        .ok()
        .flatten();
    let Some(index) = index else {
        return task.await;
    };
    let result = READ_PARENT.scope(index, task).await;
    CURRENT.with(|ctx| ctx.details.borrow_mut().finish(index, result.is_err()));
    result
}

pub(in crate::native) async fn operation<T, E>(
    metrics: Option<&Arc<Metrics>>,
    command: Option<&mut Command>,
    task: impl Future<Output = Result<T, E>>,
) -> Result<T, E> {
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
                    traces.background(start, result.is_err(), c.details.take());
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
            ctx.details.borrow_mut().step(name, at, elapsed, error);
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

pub(in crate::native) fn database_failure(error: &tokio_postgres::Error) {
    // Never retain a raw server-supplied diagnostic, query, detail or SQLSTATE.
    let _ = CURRENT.try_with(|ctx| {
        let mut details = ctx.details.borrow_mut();
        details.database_failure = true;
        details.sql_state = match error.code().map(|code| code.code()) {
            Some("P0001") => Some("P0001"),
            Some("23505") => Some("23505"),
            Some("40001") => Some("40001"),
            Some("40P01") => Some("40P01"),
            Some("57014") => Some("57014"),
            _ => None,
        };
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
