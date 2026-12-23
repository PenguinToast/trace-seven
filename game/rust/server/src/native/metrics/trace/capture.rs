//! A short-lived timing context crosses the account queue, never the
//! request payload. On cancellation the caller freezes open child timings.
//! The independent account job may still commit, but cannot extend a trace.
use super::{Details, Instant, Label, Metrics};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub(crate) struct Capture(Option<Arc<Mutex<Option<Details>>>>);
tokio::task_local! { static CURRENT: Capture; }

impl Capture {
    pub(crate) fn current() -> Self {
        CURRENT.try_with(Clone::clone).unwrap_or_default()
    }
    pub(crate) async fn scope<T>(self, task: impl Future<Output = T>) -> T {
        if self.0.is_none() {
            return task.await;
        }
        CURRENT.scope(self, task).await
    }
    fn begin(&self, name: Label, parent: Option<usize>) -> Guard {
        let Some(state) = &self.0 else {
            return Guard::default();
        };
        let mut locked = state.lock().unwrap();
        let Some(details) = locked.as_mut() else {
            return Guard::default();
        };
        let Some(index) = details.begin(name, parent) else {
            return Guard::default();
        };
        Guard {
            capture: self.clone(),
            index,
        }
    }
    fn freeze(&self) -> Details {
        let Some(state) = &self.0 else {
            return Details::default();
        };
        let mut details = state.lock().unwrap().take().unwrap_or_default();
        for step in &mut details.steps {
            if step.incomplete {
                step.duration = step.start.elapsed();
            }
        }
        details
    }
}

#[derive(Default)]
pub(crate) struct Guard {
    capture: Capture,
    index: usize,
}
pub(crate) fn step(name: Label) -> Guard {
    Capture::current().begin(name, None)
}
impl Guard {
    pub(crate) fn child(&self, name: Label) -> Self {
        self.capture.begin(name, Some(self.index))
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        if let Some(state) = &self.capture.0
            && let Some(details) = state.lock().unwrap().as_mut()
        {
            details.finish(self.index, false);
        }
    }
}

pub(crate) struct Http<'a> {
    metrics: &'a Metrics,
    start: Instant,
    method: Label,
    route: Label,
    operation: Option<Label>,
    status: u16,
    capture: Capture,
}
impl<'a> Http<'a> {
    pub(crate) fn new(
        metrics: &'a Metrics,
        method: &str,
        route: Label,
        operation: Option<Label>,
    ) -> Self {
        let capture = Capture(
            (metrics.traces.is_some() && route == "api")
                .then(|| Arc::new(Mutex::new(Some(Details::default())))),
        );
        let method = super::super::known(super::super::METHODS, method).unwrap_or("other");
        Self {
            metrics,
            start: Instant::now(),
            method,
            route,
            operation,
            status: 0,
            capture,
        }
    }
    pub(crate) fn capture(&self) -> Capture {
        self.capture.clone()
    }
    pub(crate) fn finish(mut self, status: u16) {
        self.status = status;
    }
}
impl Drop for Http<'_> {
    fn drop(&mut self) {
        self.metrics.http_observation(
            self.method,
            self.route,
            self.status,
            self.start.elapsed().as_secs_f64() * 1000.,
            self.operation,
            self.capture.freeze(),
        );
    }
}
