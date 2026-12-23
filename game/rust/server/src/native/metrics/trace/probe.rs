//! A slow commit may be waiting on storage, replication or a lock. Start
//! one independent read after the threshold. Never wait for it, queue a
//! second probe, borrow a writer from the pool, or expose its identity.
use super::{Instant, Label, Metrics};
use crate::native::{metrics::observe, pool::Pool};
use std::{
    sync::Arc,
    time::{Duration, SystemTime},
};
use tokio::{
    sync::{Mutex, oneshot},
    time::{sleep_until, timeout},
};
use tokio_postgres::{Client, Statement, Transaction};

pub(super) const SLOW: Duration = Duration::from_millis(100);
const DEADLINE: Duration = Duration::from_millis(300);
type Writer = (i32, SystemTime);

#[derive(Default)]
pub(super) struct Observer(Arc<Mutex<Option<Session>>>);

struct Session {
    client: Client,
    statement: Statement,
}

// Only finite labels and durations can make it into the trace buffer.
// In particular, extension wait events and driver errors are not labels.
#[derive(Default)]
pub(super) struct Sample {
    pub status: Label,
    pub lag_us: Option<u64>,
    pub elapsed_us: Option<u64>,
    pub server_us: Option<u64>,
    pub category: Option<Label>,
    pub event: Option<Label>,
}

impl Sample {
    fn status(status: Label) -> Self {
        Self {
            status,
            ..Default::default()
        }
    }
}
fn us(d: Duration) -> u64 {
    u64::try_from(d.as_micros()).unwrap_or(u64::MAX)
}

impl Session {
    async fn open(#[cfg(test)] config: Option<tokio_postgres::Config>) -> Option<Self> {
        #[cfg(not(test))]
        let client = trace7_database::native::connect_read_only().await.ok()?;
        // Tests never fall through to a service endpoint.
        #[cfg(test)]
        let client = {
            let mut config = config?;
            let options = format!(
                "{} -cdefault_transaction_read_only=on",
                config.get_options().unwrap_or_default()
            );
            let (db, connection) = config
                .options(options)
                .connect(tokio_postgres::NoTls)
                .await
                .ok()?;
            tokio::spawn(async move {
                let _ = connection.await;
            });
            db
        };
        client
            .batch_execute(
                "SET application_name='trace7-commit-probe';
            SET statement_timeout='150ms'; SET plan_cache_mode='force_generic_plan'",
            )
            .await
            .ok()?;
        // Pin the server incarnation as well as the backend. A fresh
        // connection during failover must not attribute the new primary's
        // activity to an older write with the same process ID.
        let statement=client.prepare("
            SELECT state='active',wait_event_type,wait_event,
                (extract(epoch FROM ((CASE WHEN state='active' THEN clock_timestamp() ELSE state_change END)
                    - query_start))*1000000)::bigint
            FROM pg_catalog.pg_stat_get_activity($1::int)
            WHERE pid=$1 AND pg_catalog.pg_postmaster_start_time()=$2
              AND usesysid=current_user::regrole
              AND datid=(SELECT oid FROM pg_catalog.pg_database WHERE datname=current_database())
              AND query='COMMIT' AND state IN ('active','idle')
        ").await.ok()?;
        Some(Self { client, statement })
    }

    async fn sample(&self, writer: Writer) -> Option<Sample> {
        let Some(row) = self
            .client
            .query_opt(&self.statement, &[&writer.0, &writer.1])
            .await
            .ok()?
        else {
            return Some(Sample::status("other"));
        };
        let active = row.try_get::<_, bool>(0).ok()?;
        let mut sample = Sample::status(if active { "active" } else { "finished" });
        sample.server_us = Some(row.try_get::<_, i64>(3).ok()?.max(0) as u64);
        if active {
            let category = row.try_get::<_, Option<&str>>(1).ok()?;
            sample.category = super::super::known(
                &[
                    "Activity",
                    "BufferPin",
                    "Client",
                    "IO",
                    "IPC",
                    "Lock",
                    "LWLock",
                    "Timeout",
                ],
                category.unwrap_or(""),
            );
            if sample.category.is_some() {
                let event = row.try_get::<_, Option<&str>>(2).ok()?;
                sample.event = super::super::known(
                    &[
                        "PgSleep",
                        "WALSync",
                        "WALWrite",
                        "WALInitWrite",
                        "WALInitSync",
                        "WALRead",
                        "SyncRep",
                        "WALInsert",
                        "WALBufMapping",
                        "ProcArray",
                        "BufferContent",
                        "BufferMapping",
                        "DataFileRead",
                        "DataFileWrite",
                        "DataFileSync",
                        "DataFileFlush",
                        "ClientRead",
                        "ClientWrite",
                        "transactionid",
                        "virtualxid",
                        "relation",
                        "tuple",
                        "advisory",
                        "extend",
                    ],
                    event.unwrap_or(""),
                );
            }
        }
        Some(sample)
    }
}

impl Observer {
    fn request(&self, writer: Writer, _pool: &Pool) -> Option<oneshot::Receiver<Sample>> {
        let mut slot = self.0.clone().try_lock_owned().ok()?;
        #[cfg(test)]
        let config = _pool.observer_config();
        let (send, receive) = oneshot::channel();
        tokio::spawn(async move {
            if send.is_closed() {
                return;
            }
            // On timeout or failure discard the connection. Never allow a
            // late response to leak into a subsequent commit's sample.
            let started = Instant::now();
            let read = async {
                let session = match slot.take() {
                    Some(ready) if !ready.client.is_closed() => ready,
                    _ => {
                        Session::open(
                            #[cfg(test)]
                            config,
                        )
                        .await?
                    }
                };
                let sample = session.sample(writer).await?;
                *slot = Some(session);
                Some(sample)
            };
            let mut result = timeout(DEADLINE, read)
                .await
                .ok()
                .flatten()
                .unwrap_or_else(|| Sample::status("unavailable"));
            result.elapsed_us = Some(us(started.elapsed()));
            let _ = send.send(result);
        });
        Some(receive)
    }
}

impl Metrics {
    pub(in crate::native) fn tracing(&self) -> bool {
        self.traces.is_some()
    }

    pub(in crate::native) async fn commit(
        &self,
        pool: &Pool,
        tx: Transaction<'_>,
        writer: Writer,
        start: Instant,
    ) -> Result<(), tokio_postgres::Error> {
        let Some(traces) = &self.traces else {
            return tx.commit().await;
        };
        let commit = tx.commit();
        tokio::pin!(commit);
        let threshold = start + SLOW;
        let (result, sample) = tokio::select! {
            biased;
            result=&mut commit=>{
                if Instant::now()<threshold {return result;}
                (result,Sample::status("late"))
            },
            ()=sleep_until(threshold.into())=>{
                let lag=Instant::now().saturating_duration_since(threshold);
                let response=traces.observer.request(writer,pool);
                let result=commit.await;
                let mut sample=match response {
                    None=>Sample::status("busy"),
                    Some(mut rx)=>match rx.try_recv(){
                        Ok(answer)=>answer,
                        Err(oneshot::error::TryRecvError::Empty)=>Sample::status("pending"),
                        Err(oneshot::error::TryRecvError::Closed)=>Sample::status("unavailable"),
                    }
                };
                sample.lag_us=Some(us(lag));
                (result,sample)
            }
        };
        observe::annotate(|details| details.probe = Some(sample));
        result
    }
}
