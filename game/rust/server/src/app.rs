//! Bounded admission to the game service. Socket events share one FIFO,
//! preserving per-peer order from the handshake through disconnection.
use crate::ws::Sockets;
use bytes::Bytes;
use std::{collections::HashMap, io, sync::Arc};
use tokio::{
    sync::{OwnedSemaphorePermit, mpsc, oneshot},
    task::JoinHandle,
};

pub(crate) const ARCHIVE: &[&str] = &[
    "history",
    "log",
    "replay",
    "matchTotals",
    "spectatorLog",
    "linkedReplay",
    "playerCard",
    "visitPlayerCard",
    "previewPlayerCard",
    "adminLog",
    "adminDirectory",
    "adminReplay",
];

#[cfg_attr(test, derive(serde::Deserialize))]
pub(crate) struct Request {
    pub url: String,
    pub method: String,
    pub headers: HashMap<String, String>,
    pub client: ClientInfo,
}
#[cfg_attr(test, derive(serde::Deserialize))]
pub(crate) struct ClientInfo {
    pub origin: String,
    pub network: String,
    pub access: Access,
}

// Credentials are derived at admission. A client body cannot set any field.
#[cfg_attr(test, derive(serde::Deserialize))]
pub(crate) struct Access {
    pub session: Option<String>,
    pub guest: Option<String>,
    pub operation: Option<String>,
}

pub(crate) struct AccountResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: serde_json::Value,
}

// A disconnected upload can still commit. Hold both reservations in the
// job itself, independently of the lifetime of its HTTP response.
pub(crate) struct Account {
    #[cfg(feature = "native-metrics")]
    pub timing: crate::native::metrics::capture::Capture,
    #[cfg(feature = "native-metrics")]
    pub queued: crate::native::metrics::capture::Guard,
    pub request: Request,
    pub body: Bytes,
    pub reply: oneshot::Sender<AccountResponse>,
    _account: OwnedSemaphorePermit,
    _save: Option<OwnedSemaphorePermit>,
}

pub(crate) struct Frame {
    pub payload: Bytes,
    #[cfg(feature = "native-metrics")]
    pub queued: Option<crate::native::metrics::Queued>,
}

pub(crate) enum Input {
    Account(Box<Account>),
    Open(u32, Box<Request>),
    Command(u32, Frame),
    Pointer(u32, Bytes),
    Closed(u32),
    Shutdown,
}

#[derive(Clone)]
pub(crate) struct App {
    tx: mpsc::Sender<Input>,
    #[cfg(feature = "native-metrics")]
    pub telemetry: Option<Arc<crate::native::metrics::Metrics>>,
}

impl App {
    #[cfg(test)]
    pub(crate) fn test_channel() -> (Self, mpsc::Receiver<Input>) {
        let (tx, rx) = mpsc::channel(2048);
        (
            Self {
                tx,
                #[cfg(feature = "native-metrics")]
                telemetry: None,
            },
            rx,
        )
    }

    pub fn send(&self, input: Input) -> bool {
        self.tx.try_send(input).is_ok()
    }

    pub fn command(
        &self,
        id: u32,
        payload: Bytes,
        #[cfg(feature = "native-metrics")] queued: Option<crate::native::metrics::Queued>,
    ) -> bool {
        self.send(Input::Command(
            id,
            Frame {
                payload,
                #[cfg(feature = "native-metrics")]
                queued,
            },
        ))
    }

    pub fn upgrade(&self, _outcome: &str) {
        #[cfg(feature = "native-metrics")]
        if let Some(metrics) = &self.telemetry {
            metrics.upgrade(_outcome);
        }
    }

    pub async fn account(
        &self,
        request: Request,
        body: Bytes,
        account: OwnedSemaphorePermit,
        save: Option<OwnedSemaphorePermit>,
    ) -> Option<AccountResponse> {
        let (reply, response) = oneshot::channel();
        let job = Account {
            #[cfg(feature = "native-metrics")]
            timing: crate::native::metrics::capture::Capture::current(),
            #[cfg(feature = "native-metrics")]
            queued: crate::native::metrics::capture::step("auth.queue_wait"),
            request,
            body,
            reply,
            _account: account,
            _save: save,
        };
        self.tx.try_send(Input::Account(Box::new(job))).ok()?;
        response.await.ok()
    }

    pub async fn closed(&self, id: u32, _reason: &'static str) {
        #[cfg(feature = "native-metrics")]
        if let Some(metrics) = &self.telemetry {
            metrics.closed(_reason);
        }
        let _ = self.tx.send(Input::Closed(id)).await;
    }

    pub async fn stop(&self) {
        let _ = self.tx.send(Input::Shutdown).await;
    }
}

pub(crate) struct Application {
    pub app: App,
    pub ready: oneshot::Receiver<()>,
    pub task: JoinHandle<io::Result<()>>,
}

impl Application {
    pub fn start(sockets: Arc<Sockets>, public_origins: &[String]) -> Self {
        let (tx, rx) = mpsc::channel(2048);
        let (ready_tx, ready) = oneshot::channel();
        let app = App {
            tx,
            #[cfg(feature = "native-metrics")]
            telemetry: crate::native::metrics::Metrics::configured(),
        };
        let task = tokio::spawn(crate::native::run(
            #[cfg(feature = "native-metrics")]
            app.telemetry.clone(),
            sockets,
            rx,
            ready_tx,
            public_origins.to_vec(),
        ));
        Self { app, ready, task }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::Semaphore;

    #[tokio::test]
    async fn disconnected_upload_counts_against_both_budgets_until_completion() {
        let (tx, mut rx) = mpsc::channel(1);
        let app = App {
            tx,
            #[cfg(feature = "native-metrics")]
            telemetry: None,
        };
        let accounts = Arc::new(Semaphore::new(1));
        let saves = Arc::new(Semaphore::new(1));
        let account = accounts.clone().try_acquire_owned().unwrap();
        let save = saves.clone().try_acquire_owned().unwrap();
        let request = serde_json::from_value(serde_json::json!({
            "method":"POST","url":"/api/profile","headers":{},
            "client":{"origin":"http://localhost","network":"127.0.0.1","access":{"operation":"profile"}}
        })).unwrap();
        let task = tokio::spawn(async move {
            app.account(request, Bytes::new(), account, Some(save))
                .await
        });
        let Some(Input::Account(job)) = rx.recv().await else {
            panic!("missing upload")
        };
        task.abort();
        assert!(matches!(task.await, Err(e) if e.is_cancelled()));
        assert_eq!(
            (accounts.available_permits(), saves.available_permits()),
            (0, 0)
        );
        drop(job);
        assert_eq!(
            (accounts.available_permits(), saves.available_permits()),
            (1, 1)
        );
    }
}
