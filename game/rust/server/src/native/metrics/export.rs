use super::{Metrics, Snapshot, otlp, trace::Traces};
use reqwest::{Client, Url, header::CONTENT_TYPE, redirect};
use std::{
    env,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{sync::watch, task::JoinHandle, time};

pub(crate) struct Worker {
    shutdown: watch::Sender<bool>,
    task: JoinHandle<()>,
}
impl Worker {
    pub(crate) async fn stop(mut self) {
        let _ = self.shutdown.send(true);
        if time::timeout(Duration::from_millis(400), &mut self.task)
            .await
            .is_err()
        {
            self.task.abort();
        }
    }
}

pub(super) fn nanos() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
}

pub(super) fn endpoint(value: &str) -> Option<Url> {
    let url = Url::parse(value).ok()?;
    (matches!(url.scheme(), "http" | "https")
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none())
    .then_some(url)
}

impl Metrics {
    #[cfg(test)]
    pub(super) fn new(value: &str) -> Option<Self> {
        Some(Self {
            endpoint: Some(endpoint(value)?),
            traces: None,
            data: Mutex::new(Snapshot::baseline()),
        })
    }

    pub(crate) fn configured() -> Option<Arc<Self>> {
        let destination = env::var("OTEL_EXPORTER_OTLP_METRICS_ENDPOINT").unwrap_or_default();
        let endpoint = endpoint(&destination);
        if endpoint.is_none() && !destination.is_empty() {
            eprintln!("Game metrics disabled: invalid OTLP metrics endpoint.");
        }
        let traces = Traces::configured();
        if endpoint.is_none() && traces.is_none() {
            return None;
        }
        let data = Mutex::new(if endpoint.is_some() {
            Snapshot::baseline()
        } else {
            Snapshot::default()
        });
        Some(Arc::new(Self {
            endpoint,
            traces,
            data,
        }))
    }

    async fn samples(&self, client: &Client, mut stop: watch::Receiver<bool>) {
        let Some(endpoint) = &self.endpoint else {
            return;
        };
        let Some(resource) = otlp::resource(
            &env::var("POD_UID").unwrap_or_default(),
            &env::var("GAME_RELEASE_NUMBER").unwrap_or_default(),
            &env::var("OTEL_RESOURCE_ATTRIBUTES").unwrap_or_default(),
        ) else {
            return;
        };
        let start = nanos();
        let mut timer = time::interval(Duration::from_secs(10));
        timer.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
        // The first tick publishes zeroes promptly. At most one batch per
        // signal in flight. A slow trace sink never stalls metric exports.
        loop {
            let final_batch = tokio::select! {
                _=timer.tick()=>false,
                requested=stop.changed()=>if requested.is_ok(){true}else{return},
            };
            let data = self.data.lock().unwrap().clone();
            let body = otlp::encode(&resource, start, nanos().max(start), &data);
            let _ = client
                .post(endpoint.clone())
                .header(CONTENT_TYPE, "application/x-protobuf")
                .body(body)
                .send()
                .await;
            if final_batch {
                return;
            }
        }
    }

    pub(crate) fn start(self: &Arc<Self>) -> Worker {
        let (shutdown, stop) = watch::channel(false);
        let metrics = self.clone();
        let task = tokio::spawn(async move {
            let Ok(client) = Client::builder()
                .redirect(redirect::Policy::none())
                .no_proxy()
                .timeout(Duration::from_secs(2))
                .build()
            else {
                return;
            };
            tokio::join!(metrics.samples(&client, stop.clone()), async {
                if let Some(traces) = &metrics.traces {
                    traces.run(&metrics, &client, stop).await
                }
            });
        });
        Worker { shutdown, task }
    }
}
