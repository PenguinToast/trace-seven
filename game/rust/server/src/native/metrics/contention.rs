//! Measure contention at the owned permit boundary. No peer, match, query
//! or database identifier is accepted as a dimension.
use super::{Histogram, LATENCY, Metrics, Series};
use std::{sync::Arc, time::Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::native) enum Component {
    Game,
    Account,
    Archive,
    Write,
}
impl Component {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Game => "game",
            Self::Account => "account",
            Self::Archive => "archive",
            Self::Write => "write",
        }
    }
    fn pool(self) -> bool {
        matches!(self, Self::Game | Self::Account)
    }
}

#[derive(Clone)]
pub(super) struct Stats {
    pub(super) capacity: Series<1, i64>,
    pub(super) active: Series<1, i64>,
    pub(super) waiting: Series<1, i64>,
    pub(super) wait: Series<1, Histogram>,
    pub(super) admission: Series<1, Histogram>,
    pub(super) acquire: Series<1, Histogram>,
    pub(super) connect: Series<1, Histogram>,
    pub(super) failures: Series<1, i64>,
    pub(super) locks: Series<0, Histogram>,
}
impl Default for Stats {
    fn default() -> Self {
        let gauges = || {
            ["account", "game", "write", "archive"]
                .into_iter()
                .map(|name| ([name], 0))
                .collect()
        };
        let durations = || {
            ["account", "game"]
                .into_iter()
                .map(|name| ([name], Histogram::default()))
                .collect()
        };
        Self {
            capacity: [(["archive"], crate::native::archive::CAPACITY as i64)].into(),
            active: gauges(),
            waiting: gauges(),
            wait: durations(),
            acquire: durations(),
            connect: durations(),
            admission: ["write", "archive"]
                .into_iter()
                .map(|name| ([name], Histogram::default()))
                .collect(),
            locks: [([], Histogram::default())].into(),
            failures: [(["game"], 0), (["account"], 0)].into(),
        }
    }
}

impl Metrics {
    pub(in crate::native) fn capacity(&self, component: Component, capacity: usize) {
        self.data
            .lock()
            .unwrap()
            .contention
            .capacity
            .insert([component.label()], capacity as i64);
    }
}

pub(in crate::native) struct Waiting {
    permit: Option<(Arc<Metrics>, Component, Instant)>,
}
impl Waiting {
    pub(in crate::native) fn admission(metrics: Option<&Arc<Metrics>>) -> Self {
        Self::start(metrics, Component::Write)
    }
    pub(in crate::native) fn archive(metrics: Option<&Arc<Metrics>>) -> Self {
        Self::start(metrics, Component::Archive)
    }
    pub(in crate::native) fn start(metrics: Option<&Arc<Metrics>>, component: Component) -> Self {
        let permit = metrics.filter(|m| m.endpoint.is_some()).map(|m| {
            let mut data = m.data.lock().unwrap();
            *data
                .contention
                .waiting
                .entry([component.label()])
                .or_default() += 1;
            (m.clone(), component, Instant::now())
        });
        Self { permit }
    }
    pub(in crate::native) fn acquired(mut self) -> Active {
        if let Some((m, component, start)) = &self.permit {
            let elapsed = start.elapsed().as_secs_f64();
            let mut data = m.data.lock().unwrap();
            let stats = &mut data.contention;
            let key = [component.label()];
            *stats.waiting.entry(key).or_default() -= 1;
            *stats.active.entry(key).or_default() += 1;
            let series = if component.pool() {
                &mut stats.wait
            } else {
                &mut stats.admission
            };
            series.entry(key).or_default().record(LATENCY, elapsed);
        }
        Active(self.permit.take())
    }
}
impl Drop for Waiting {
    fn drop(&mut self) {
        if let Some((m, component, _)) = &self.permit {
            *m.data
                .lock()
                .unwrap()
                .contention
                .waiting
                .entry([component.label()])
                .or_default() -= 1;
        }
    }
}

pub(in crate::native) struct Active(Option<(Arc<Metrics>, Component, Instant)>);
impl Active {
    pub(in crate::native) fn pool_ready(&self, connecting: Option<Instant>, success: bool) {
        if let Some((m, component, start)) = &self.0 {
            let elapsed = start.elapsed().as_secs_f64();
            let duration = connecting.map(|at| at.elapsed().as_secs_f64());
            let key = [component.label()];
            let mut data = m.data.lock().unwrap();
            if success {
                data.contention
                    .acquire
                    .entry(key)
                    .or_default()
                    .record(LATENCY, elapsed);
            } else {
                *data.contention.failures.entry(key).or_default() += 1;
            }
            if let Some(seconds) = duration {
                data.contention
                    .connect
                    .entry(key)
                    .or_default()
                    .record(LATENCY, seconds);
            }
        }
    }
}
impl Drop for Active {
    fn drop(&mut self) {
        if let Some((m, component, _)) = &self.0 {
            *m.data
                .lock()
                .unwrap()
                .contention
                .active
                .entry([component.label()])
                .or_default() -= 1;
        }
    }
}
