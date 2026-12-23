//! Commands are ordered within each socket, not across unrelated sockets.
//! Count actual waiting frames and attribute elapsed lane occupancy to the
//! jobs sharing that lane. No synthetic queue or peer identifier is stored.
use super::{ARCHIVE, Command, Label, Metrics, READ, WRITE, known};
use std::{sync::Arc, time::Instant};

#[derive(Clone, Copy)]
pub(in crate::native) enum Work {
    Command,
    Bot,
    Cluster,
    Presence,
    Maintenance,
    Archive,
}

const WORK: [Work; 6] = [
    Work::Command,
    Work::Bot,
    Work::Cluster,
    Work::Presence,
    Work::Maintenance,
    Work::Archive,
];
pub(super) const LANES: [&str; 2] = ["game", "archive"];

impl Work {
    pub(super) fn name(self) -> Label {
        match self {
            Self::Command => "command",
            Self::Bot => "bot",
            Self::Cluster => "cluster",
            Self::Presence => "presence",
            Self::Maintenance => "maintenance",
            Self::Archive => "archive",
        }
    }
    fn lane(self) -> usize {
        usize::from(matches!(self, Self::Archive))
    }
}

// No client-controlled string can reach a ticket or an exported span.
#[derive(Clone, Copy)]
pub(crate) struct Operation(Label);

impl Operation {
    pub(crate) const HELLO: Self = Self("hello");
    pub(crate) fn new(path: &str) -> Self {
        Self(Self::classify(path).1)
    }
    pub(super) fn classify(op: &str) -> (Label, Label) {
        if let Some(path) = known(READ, op).or_else(|| known(ARCHIVE, op)) {
            ("read", path)
        } else if let Some(path) = known(WRITE, op) {
            ("write", path)
        } else {
            ("invalid", "invalid")
        }
    }
    fn work(self) -> Work {
        if ARCHIVE.contains(&self.0) {
            Work::Archive
        } else {
            Work::Command
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Clock {
    running: usize,
    seconds: f64,
    errors: i64,
}
#[derive(Clone, Default)]
pub(super) struct Stats {
    pub(super) waiting: [usize; LANES.len()],
    clocks: [Clock; WORK.len()],
    changed: Option<Instant>,
}

impl Stats {
    // Preserve the wall-time meaning of the established dashboards. If a
    // bot and a command run together for one second, the game lane was busy
    // for one second, split equally. Archive time accrues independently.
    pub(super) fn advance(&mut self, now: Instant) {
        let Some(last) = self.changed.replace(now) else {
            return;
        };
        let elapsed = now.saturating_duration_since(last).as_secs_f64();
        let mut active = [0usize; LANES.len()];
        for work in WORK {
            active[work.lane()] += self.clocks[work as usize].running;
        }
        for work in WORK {
            let clock = &mut self.clocks[work as usize];
            if clock.running > 0 {
                clock.seconds += elapsed * clock.running as f64 / active[work.lane()] as f64;
            }
        }
    }

    fn begin(&mut self, work: Work, now: Instant) {
        self.advance(now);
        self.clocks[work as usize].running += 1;
    }

    fn end(&mut self, work: Work, now: Instant, failed: bool) {
        self.advance(now);
        let clock = &mut self.clocks[work as usize];
        clock.running -= 1;
        if failed {
            self.failure(work);
        }
    }

    pub(super) fn failure(&mut self, work: Work) {
        self.clocks[work as usize].errors += 1;
    }

    pub(super) fn totals(&self) -> [(Label, f64, i64); WORK.len()] {
        WORK.map(|work| {
            let clock = self.clocks[work as usize];
            (work.name(), clock.seconds, clock.errors)
        })
    }
}

pub(crate) struct Queued {
    metrics: Arc<Metrics>,
    arrived: Instant,
    operation: Operation,
    prior: Option<Operation>,
    depth: usize,
    waiting: bool,
}

impl Metrics {
    pub(crate) fn enqueue(
        self: &Arc<Self>,
        operation: Operation,
        prior: Option<Operation>,
    ) -> Queued {
        let arrived = Instant::now();
        let mut data = self.data.lock().unwrap();
        let waiting = &mut data.queue.waiting[operation.work().lane()];
        let depth = *waiting;
        *waiting += 1;
        Queued {
            metrics: self.clone(),
            arrived,
            operation,
            prior,
            depth,
            waiting: true,
        }
    }
}

impl Queued {
    pub(in crate::native) fn dequeue(mut self) -> Command {
        let mut command = self.metrics.dequeue(self.arrived);
        let work = self.operation.work();
        let mut data = self.metrics.data.lock().unwrap();
        data.queue.waiting[work.lane()] -= 1;
        self.waiting = false;
        if self.metrics.endpoint.is_some() {
            data.queue.begin(work, Instant::now());
            command.work = Some(work);
        }
        command.queue_depth = self.depth;
        if let Some(prior) = self.prior {
            command.blocked_by = "socket";
            command.blocked_by_operation = Some(prior.0);
        }
        command
    }
}

impl Drop for Queued {
    fn drop(&mut self) {
        // Includes failed sends, disconnected sockets and shutdown drain.
        if self.waiting {
            self.metrics.data.lock().unwrap().queue.waiting[self.operation.work().lane()] -= 1;
        }
    }
}

impl Command {
    pub(super) fn stop_work(&mut self) {
        if let Some(work) = self.work.take() {
            self.metrics.data.lock().unwrap().queue.end(
                work,
                Instant::now(),
                std::thread::panicking(),
            );
        }
    }
}

/// Background work starts when a timer fires or a notice arrives. Exclude
/// idle timers. Handled game errors have their own command and bot outcomes.
#[must_use]
pub(in crate::native) struct Job {
    metrics: Option<Arc<Metrics>>,
    work: Work,
    failed: bool,
}
impl Job {
    pub(in crate::native) fn start(metrics: Option<&Arc<Metrics>>, work: Work) -> Self {
        let metrics = metrics.filter(|m| m.endpoint.is_some()).cloned();
        if let Some(m) = &metrics {
            m.data.lock().unwrap().queue.begin(work, Instant::now());
        }
        Self {
            metrics,
            work,
            failed: false,
        }
    }
    pub(in crate::native) fn fail(&mut self) {
        self.failed = true;
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        if let Some(m) = &self.metrics {
            m.data.lock().unwrap().queue.end(
                self.work,
                Instant::now(),
                self.failed || std::thread::panicking(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn concurrent_work_preserves_wall_time_and_separate_archive_capacity() {
        let mut queue = Stats::default();
        let start = Instant::now();
        let at = |sec| start + Duration::from_secs(sec);
        queue.begin(Work::Command, at(0));
        queue.begin(Work::Command, at(1));
        queue.begin(Work::Bot, at(1));
        queue.begin(Work::Archive, at(1));
        queue.advance(at(4));
        let totals = queue.totals();
        assert_eq!(totals[Work::Command as usize], ("command", 3., 0));
        assert_eq!(totals[Work::Bot as usize], ("bot", 1., 0));
        assert_eq!(totals[Work::Archive as usize], ("archive", 3., 0));
        queue.end(Work::Command, at(4), false);
        queue.end(Work::Command, at(4), false);
        queue.end(Work::Bot, at(4), false);
        queue.end(Work::Archive, at(5), false);
        queue.begin(Work::Maintenance, at(8));
        queue.end(Work::Maintenance, at(9), true);
        queue.advance(at(100));
        let totals = queue.totals();
        assert_eq!(totals[Work::Maintenance as usize], ("maintenance", 1., 1));
        assert_eq!(totals[Work::Archive as usize], ("archive", 4., 0));
        assert_eq!(totals.iter().map(|t| t.1).sum::<f64>(), 9.);
    }
}
