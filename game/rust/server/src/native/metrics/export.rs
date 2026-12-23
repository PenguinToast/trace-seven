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

// Export failures never depend on that same collector to report themselves.
// A closed stderr must not panic during startup or terminate the worker.
pub(super) fn notice(message: &'static str) {
    use std::io::{self, Write};
    let _ = writeln!(io::stderr().lock(), "{message}");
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

/// Bound both the transport and the acknowledgement. Keep remote diagnostic
/// text out of logs and do not follow redirects with a telemetry payload.
pub(super) async fn acknowledgement(mut response: reqwest::Response) -> Option<Vec<u8>> {
    if response.status() != reqwest::StatusCode::OK {
        return None;
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if body.len() + chunk.len() > 4096 {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
    Some(body)
}

async fn submit(client: &Client, endpoint: &Url, body: Vec<u8>) -> bool {
    let Ok(response) = client
        .post(endpoint.clone())
        .header(CONTENT_TYPE, "application/x-protobuf")
        .body(body)
        .send()
        .await
    else {
        return false;
    };
    accepted(response).await
}
pub(super) async fn accepted(response: reqwest::Response) -> bool {
    use opentelemetry_proto::tonic::collector::metrics::v1::ExportMetricsServiceResponse;
    use prost::Message;
    let Some(data) = acknowledgement(response).await else {
        return false;
    };
    ExportMetricsServiceResponse::decode(data.as_slice()).is_ok_and(|reply| {
        reply
            .partial_success
            .is_none_or(|partial| partial.rejected_data_points == 0)
    })
}

impl Metrics {
    pub(super) fn snapshot(&self) -> Snapshot {
        // Advance with a timestamp taken under the lock. Accruing active
        // time later during encoding can include work which already ended
        // and make a cumulative series decrease at the next collection.
        let mut data = self.data.lock().unwrap();
        data.queue.advance(std::time::Instant::now());
        data.clone()
    }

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
            notice("Game metrics disabled. Invalid OTLP metrics endpoint.");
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
            notice("Game metrics disabled because an instance ID could not be generated.");
            return;
        };
        let start = nanos();
        let mut available = true;
        let mut timer = time::interval(Duration::from_secs(10));
        timer.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
        // The first tick publishes zeroes promptly. At most one batch per
        // signal in flight. A slow trace sink never stalls metric exports.
        loop {
            let final_batch = tokio::select! {
                _=timer.tick()=>false,
                requested=stop.changed()=>if requested.is_ok(){true}else{return},
            };
            let data = self.snapshot();
            let body = otlp::encode(&resource, start, nanos().max(start), &data);
            let success = submit(client, endpoint, body).await;
            if success != available {
                available = success;
                if available {
                    notice("Game metrics export recovered.");
                } else {
                    notice(
                        "Game metrics export failed. Cumulative totals remain available at the next collection.",
                    );
                }
            }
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
                .retry(reqwest::retry::never())
                .no_proxy()
                .timeout(Duration::from_secs(2))
                .build()
            else {
                notice("Game telemetry disabled because the exporter could not start.");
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
