//! The application consumes the same admitted frames locally or through
//! the inherited worker pipe. Never send a second copy of a command
//! after worker failure: the receipt may already have committed.
use crate::ws::Sockets;
use bytes::Bytes;
use std::{
    collections::HashMap,
    env, io,
    path::Path,
    process::Stdio,
    sync::{Arc, Mutex},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt, BufReader, BufWriter},
    process::{ChildStdin, ChildStdout, Command},
    sync::{OwnedSemaphorePermit, mpsc, oneshot},
    task::JoinHandle,
};
use trace7_database::{
    Database,
    auth::{Probe, Snapshot},
};

const READY: u8 = 1;
pub(crate) const SHUTDOWN: u8 = 2;
pub(crate) const ACCOUNT: u8 = 3;
const RESPONSE: u8 = 4;
const HTTP_SAMPLE: u8 = 5;
const UPGRADE: u8 = 6;
const QUERY: u8 = 30;
const RESULT: u8 = 31;
const CHECK_ACTIVE: u8 = 32;
const ACTIVE: u8 = 33;

pub(crate) struct Frame {
    pub(crate) kind: u8,
    pub(crate) id: u32,
    pub(crate) payload: Bytes,
}

// The worker can finish a write after the browser disconnects. Its body
// and database work count against both budgets until that happens.
struct Pending {
    reply: oneshot::Sender<Bytes>,
    _account: OwnedSemaphorePermit,
    _save: Option<OwnedSemaphorePermit>,
}

#[derive(Default)]
struct Accounts {
    next: u32,
    pending: HashMap<u32, Pending>,
    stopping: bool,
}

#[derive(Clone)]
pub struct App {
    tx: mpsc::Sender<Frame>,
    accounts: Arc<Mutex<Accounts>>,
    // Only the Node worker uses the compatibility reader. Native requests,
    // including passive refreshes, use the schema-pinned account pool.
    worker_db: Option<Arc<Database>>,
    metrics: bool,
}

impl App {
    pub(crate) fn finish_account(&self, id: u32, data: Bytes) {
        if let Some(pending) = self.accounts.lock().unwrap().pending.remove(&id) {
            let _ = pending.reply.send(data);
        }
    }

    pub fn send(&self, kind: u8, id: u32, payload: impl Into<Bytes>) -> bool {
        self.tx
            .try_send(Frame {
                kind,
                id,
                payload: payload.into(),
            })
            .is_ok()
    }

    pub fn upgrade(&self, outcome: &str) {
        if self.metrics {
            self.send(UPGRADE, 0, Bytes::copy_from_slice(outcome.as_bytes()));
        }
    }

    pub fn sample(&self, method: &str, route: &str, status: u16, ms: f64) {
        if self.metrics {
            self.send(
                HTTP_SAMPLE,
                0,
                serde_json::to_vec(&(method, route, status, ms)).unwrap(),
            );
        }
    }

    // Reuse a read-only snapshot only if it did not overlap *any* ordered
    // account request, including one whose client has since gone away.
    // Overlap, contention and renewal all defer to the same serialized path.
    pub async fn account_snapshot(&self, probe: Probe<'_>) -> Option<Snapshot> {
        let db = self.worker_db.as_ref()?;
        let idle = || {
            let state = self.accounts.lock().unwrap();
            (!state.stopping && state.pending.is_empty()).then_some(state.next)
        };
        let before = idle()?;
        let snapshot = db.account(probe).await?;
        (idle()? == before).then_some(snapshot)
    }

    pub async fn account(
        &self,
        payload: Bytes,
        account: OwnedSemaphorePermit,
        save: Option<OwnedSemaphorePermit>,
    ) -> Option<Bytes> {
        let (reply, response) = oneshot::channel();
        {
            let mut state = self.accounts.lock().unwrap();
            if state.stopping {
                return None;
            }
            state.next = state.next.wrapping_add(1);
            let id = state.next;
            if state.pending.contains_key(&id) || !self.send(ACCOUNT, id, payload) {
                return None;
            }
            state.pending.insert(
                id,
                Pending {
                    reply,
                    _account: account,
                    _save: save,
                },
            );
        }
        response.await.ok()
    }

    pub async fn closed(&self, id: u32, reason: &'static str) {
        let _ = self
            .tx
            .send(Frame {
                kind: 13,
                id,
                payload: Bytes::from_static(reason.as_bytes()),
            })
            .await;
    }

    pub async fn stop(&self) {
        self.accounts.lock().unwrap().stopping = true;
        let _ = self
            .tx
            .send(Frame {
                kind: SHUTDOWN,
                id: 0,
                payload: Bytes::new(),
            })
            .await;
    }
}

async fn write(input: ChildStdin, mut rx: mpsc::Receiver<Frame>) -> io::Result<()> {
    let mut pipe = BufWriter::new(input);
    while let Some(frame) = rx.recv().await {
        pipe.write_u32_le(frame.payload.len() as u32).await?;
        pipe.write_u32_le(frame.id).await?;
        pipe.write_u8(frame.kind).await?;
        pipe.write_all(&frame.payload).await?;
        if rx.is_empty() {
            pipe.flush().await?;
        }
    }
    Ok(())
}

async fn read(
    output: ChildStdout,
    app: App,
    sockets: Arc<Sockets>,
    ready: oneshot::Sender<()>,
) -> io::Result<()> {
    let worker_db = app
        .worker_db
        .as_ref()
        .ok_or_else(|| io::Error::other("Missing worker database"))?;
    let mut ready = Some(ready);
    let checks = Arc::new(Mutex::new(HashMap::<u32, oneshot::Sender<bool>>::new()));
    // A snapshot and the following move receipt often arrive together.
    // Read both in one syscall when available, without waiting for a batch.
    let mut pipe = BufReader::with_capacity(64 * 1024, output);
    let mut header = [0; 9];
    loop {
        pipe.read_exact(&mut header).await?;
        let length = u32::from_le_bytes(header[..4].try_into().unwrap()) as usize;
        let id = u32::from_le_bytes(header[4..8].try_into().unwrap());
        let kind = header[8];
        if length > 40 * 1024 * 1024 {
            return Err(io::Error::other("Oversized application frame"));
        }
        let mut data = vec![0; length];
        pipe.read_exact(&mut data).await?;
        match kind {
            READY if ready.is_some() => {
                sockets.set_archive(serde_json::from_slice(&data)?);
                let _ = ready.take().unwrap().send(());
            }
            RESPONSE => app.finish_account(id, data.into()),
            ACTIVE => {
                if let Some(check) = checks.lock().unwrap().remove(&id) {
                    let _ = check.send(data == [1]);
                }
            }
            QUERY => {
                // A query can take a DB round trip. Keep draining other replies,
                // in particular socket closes and in-flight command receipts.
                let db = Arc::clone(worker_db);
                let tx = app.tx.clone();
                let checks = checks.clone();
                tokio::spawn(async move {
                    // On writes, check socket deadlines on the owning worker
                    // after lock acquisition and again just before COMMIT.
                    // A paused or disconnected worker must release the locks.
                    let active = || async {
                        let (check, reply) = oneshot::channel();
                        checks.lock().unwrap().insert(id, check);
                        if tx
                            .try_send(Frame {
                                kind: CHECK_ACTIVE,
                                id,
                                payload: Bytes::new(),
                            })
                            .is_err()
                        {
                            return false;
                        }
                        matches!(
                            tokio::time::timeout(std::time::Duration::from_secs(1), reply).await,
                            Ok(Ok(true))
                        )
                    };
                    let payload = db.execute(&data, active).await.into();
                    checks.lock().unwrap().remove(&id);
                    let _ = tx
                        .send(Frame {
                            kind: RESULT,
                            id,
                            payload,
                        })
                        .await;
                });
            }
            20..=24 => sockets.event(kind, id, data.into()),
            _ => return Err(io::Error::other("Unknown application frame")),
        }
    }
}

pub struct Worker {
    pub app: App,
    pub ready: oneshot::Receiver<()>,
    pub task: JoinHandle<io::Result<()>>,
}

fn library(dir: &Path, name: &str) -> std::path::PathBuf {
    use env::consts::{DLL_PREFIX, DLL_SUFFIX};
    dir.join(format!("{DLL_PREFIX}trace7_{name}{DLL_SUFFIX}"))
}

impl Worker {
    pub fn start(sockets: Arc<Sockets>, public_origins: &[String]) -> io::Result<Self> {
        #[cfg(not(feature = "native"))]
        let _ = public_origins;
        let native = match env::var("TRACE7_BACKEND").as_deref() {
            Ok("rust" | "rust-dev" | "compat" | "compat-dev") => false,
            Ok("native" | "native-dev") => true,
            _ => cfg!(feature = "native"),
        };
        let (tx, rx) = mpsc::channel(2048);
        let (ready_tx, ready) = oneshot::channel();
        let app = App {
            tx,
            accounts: Default::default(),
            worker_db: (!native).then(|| Arc::new(Database::new())),
            metrics: !native
                && [
                    "OTEL_EXPORTER_OTLP_METRICS_ENDPOINT",
                    "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
                ]
                .iter()
                .any(|key| env::var_os(key).is_some()),
        };
        if native {
            #[cfg(feature = "native")]
            {
                let task = tokio::spawn(crate::native::run(
                    app.clone(),
                    sockets,
                    rx,
                    ready_tx,
                    public_origins.to_vec(),
                ));
                return Ok(Self { app, ready, task });
            }
            #[cfg(not(feature = "native"))]
            return Err(io::Error::other(
                "Rebuild trace7-server with --features native",
            ));
        }
        let mut command = Command::new("node");
        command.arg("--experimental-strip-types");
        if let Some(path) = env::var_os("TRACE7_TEST_PRELOAD") {
            command.arg("--import").arg(path);
        }
        // The compatibility worker runs the TypeScript rules. Only storage
        // needs a native addon, pinned to this build for mixed-format saves.
        let exe = env::current_exe()?;
        let dir = exe.parent().unwrap();
        command.env("TRACE7_NODE_CODEC", library(dir, "codec"));
        #[cfg(unix)]
        command.process_group(0);
        let mut child = command
            .arg("server.ts")
            .env("TRACE7_WORKER", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        let input = child.stdin.take().unwrap();
        let output = child.stdout.take().unwrap();
        let reader = read(output, app.clone(), sockets, ready_tx);
        let task = tokio::spawn(async move {
            tokio::select! {
                status = child.wait() => {
                    if status?.success() { Ok(()) } else { Err(io::Error::other("Game worker exited unsuccessfully")) }
                }
                result = reader => {
                    // stdout can close immediately before process exit.
                    if result.as_ref().is_err_and(|e| e.kind() == io::ErrorKind::UnexpectedEof)
                        && child.wait().await?.success() {
                        return Ok(());
                    }
                    result
                }
                result = write(input, rx) => result,
            }
        });
        Ok(Self { app, ready, task })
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
            accounts: Default::default(),
            worker_db: None,
            metrics: false,
        };
        let accounts = Arc::new(Semaphore::new(1));
        let saves = Arc::new(Semaphore::new(1));
        let client = app.clone();
        let account = accounts.clone().try_acquire_owned().unwrap();
        let save = saves.clone().try_acquire_owned().unwrap();
        let task =
            tokio::spawn(async move { client.account(Bytes::new(), account, Some(save)).await });
        let frame = rx.recv().await.unwrap();
        assert_eq!(frame.kind, ACCOUNT);
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        assert_eq!(
            (accounts.available_permits(), saves.available_permits()),
            (0, 0)
        );
        app.finish_account(frame.id, Bytes::new());
        assert_eq!(
            (accounts.available_permits(), saves.available_permits()),
            (1, 1)
        );
    }
}
