//! Bounded, lazily opened primary connections. A lease spans one operation,
//! never a socket. Password verification has a separate budget from play.
#[cfg(feature = "native-metrics")]
use super::metrics::{Active, Component, Metrics, Waiting};
use super::spans::Span;
use std::{
    ops::{Deref, DerefMut},
    sync::Mutex,
};
use tokio::sync::{Semaphore, SemaphorePermit};
use tokio_postgres::Client;
use trace7_database::native::connect;

pub(super) struct Pool {
    idle: Mutex<Vec<Client>>,
    slots: Semaphore,
    #[cfg(feature = "native-metrics")]
    metrics: Option<(std::sync::Arc<Metrics>, Component)>,
    #[cfg(test)]
    isolated: Option<tokio_postgres::Config>,
}

impl Pool {
    pub fn new(size: usize) -> Self {
        Self {
            idle: Mutex::default(),
            slots: Semaphore::new(size),
            #[cfg(feature = "native-metrics")]
            metrics: None,
            #[cfg(test)]
            isolated: None,
        }
    }

    #[cfg(test)]
    pub(super) fn isolated(config: tokio_postgres::Config) -> Self {
        Self {
            isolated: Some(config),
            ..Self::new(4)
        }
    }

    #[cfg(all(test, feature = "native-metrics"))]
    pub(super) fn observer_config(&self) -> Option<tokio_postgres::Config> {
        self.isolated.clone()
    }

    /// Bind once before publishing this pool to socket and HTTP workers.
    #[cfg(feature = "native-metrics")]
    pub(super) fn monitor(&mut self, metrics: &std::sync::Arc<Metrics>, component: Component) {
        metrics.capacity(component, self.slots.available_permits());
        self.metrics = Some((metrics.clone(), component));
    }

    pub async fn acquire(&self) -> Result<Lease<'_>, String> {
        #[cfg(feature = "native-metrics")]
        let waiting = self
            .metrics
            .as_ref()
            .map(|(m, c)| Waiting::start(Some(m), *c));
        let slot = Span::POOL_WAIT
            .run(self.slots.acquire())
            .await
            .expect("open pool");
        #[cfg(feature = "native-metrics")]
        let active = waiting.map(Waiting::acquired);
        let cached = self.idle.lock().unwrap().pop().filter(|c| !c.is_closed());
        #[cfg(feature = "native-metrics")]
        let connecting = cached.is_none().then(std::time::Instant::now);
        let client = match cached {
            Some(client) => Ok(client),
            #[cfg(test)]
            None if self.isolated.is_some() => Ok(Span::CONNECT
                .wait(super::testdb::connect(self.isolated.as_ref().unwrap()))
                .await),
            None => Span::CONNECT.run(connect()).await,
        };
        #[cfg(feature = "native-metrics")]
        if let Some(active) = &active {
            active.pool_ready(connecting, client.is_ok());
        }
        Ok(Lease {
            pool: self,
            client: Some(client?),
            #[cfg(feature = "native-metrics")]
            _active: active,
            _slot: slot,
        })
    }
}

pub(super) struct Lease<'a> {
    pool: &'a Pool,
    client: Option<Client>,
    // Drop occupancy before another waiter can obtain the same permit.
    #[cfg(feature = "native-metrics")]
    _active: Option<Active>,
    _slot: SemaphorePermit<'a>,
}

impl Deref for Lease<'_> {
    type Target = Client;
    fn deref(&self) -> &Client {
        self.client.as_ref().unwrap()
    }
}
impl DerefMut for Lease<'_> {
    fn deref_mut(&mut self) -> &mut Client {
        self.client.as_mut().unwrap()
    }
}
impl Drop for Lease<'_> {
    fn drop(&mut self) {
        if let Some(client) = self.client.take()
            && !client.is_closed()
        {
            self.pool.idle.lock().unwrap().push(client);
        }
    }
}
