//! Bounded, lazily opened primary connections. A lease spans one operation,
//! never a socket. Password verification has a separate budget from play.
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
}

impl Pool {
    pub fn new(size: usize) -> Self {
        Self {
            idle: Mutex::default(),
            slots: Semaphore::new(size),
        }
    }

    pub async fn acquire(&self) -> Result<Lease<'_>, String> {
        let slot = self.slots.acquire().await.expect("open pool");
        let cached = self.idle.lock().unwrap().pop();
        let client = match cached {
            Some(client) if !client.is_closed() => client,
            _ => connect().await?,
        };
        Ok(Lease {
            pool: self,
            client: Some(client),
            _slot: slot,
        })
    }
}

pub(super) struct Lease<'a> {
    pool: &'a Pool,
    client: Option<Client>,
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
