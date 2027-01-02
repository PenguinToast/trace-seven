mod cluster;
mod database_restart;
mod hosting;
pub(super) mod kdf;
pub(in crate::native) mod network;
mod socket;
tokio::task_local! {
    /// Simulate a deployment without setting PUBLIC_ORIGIN for other tests.
    pub(super) static HOSTED: bool;
    static SOCKET_JOBS: SocketJobs;
}
pub(super) use cluster::{clustered, subscriber};
pub(in crate::native) use socket::Socket;
use std::path::Path;
use tokio::task::{JoinError, JoinHandle};
use tokio_postgres::{Client, Config, NoTls};

// Dropping a socket closes its inbox. Its worker can still be reading the
// directory or publishing a final viewer count against this test's schema.
type SocketJobs = Arc<Mutex<Vec<JoinHandle<()>>>>;

fn track_socket(task: JoinHandle<()>) {
    SOCKET_JOBS.with(|jobs| jobs.lock().unwrap().push(task));
}

async fn drain_sockets(jobs: &SocketJobs) -> Result<(), JoinError> {
    let tasks = std::mem::take(&mut *jobs.lock().unwrap());
    futures_util::future::join_all(tasks)
        .await
        .into_iter()
        .collect()
}

pub(super) async fn connect(config: &Config) -> Client {
    let (db, connection) = config.connect(NoTls).await.unwrap();
    tokio::spawn(async move { connection.await.unwrap() });
    db
}

// Use only the private socket, independent of DATABASE_URL. An assertion
// failure in the exercise task still leaves cleanup to the parent task.
pub(super) async fn isolated<F>(test: impl FnOnce(Client) -> F + Send + 'static)
where
    F: Future<Output = ()> + Send + 'static,
{
    schema(move |db, _| test(db)).await;
}

pub(super) async fn schema<F>(test: impl FnOnce(Client, Config) -> F + Send + 'static)
where
    F: Future<Output = ()> + Send + 'static,
{
    empty_schema(move |mut db, config| async move {
        trace7_database::native::initialize_test(&mut db)
            .await
            .unwrap();
        test(db, config).await;
    })
    .await;
}

// Upgrade fixtures install the published predecessor before the first
// bootstrap. A missing table in an already-current store is a failed restore.
pub(super) async fn empty_schema<F>(test: impl FnOnce(Client, Config) -> F + Send + 'static)
where
    F: Future<Output = ()> + Send + 'static,
{
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.postgres")
        .canonicalize()
        .unwrap();
    let mut config = Config::new();
    config
        .host_path(path)
        .port(55431)
        .user("nr_game")
        .dbname("netrunner");
    let db = connect(&config).await;
    let mut random = [0; 16];
    getrandom::fill(&mut random).unwrap();
    let schema = format!("nr_test_{:032x}", u128::from_le_bytes(random));
    db.batch_execute(&format!("CREATE SCHEMA {schema}"))
        .await
        .unwrap();
    config.options(format!("-csearch_path={schema}"));
    let isolated = connect(&config).await;
    let jobs = SocketJobs::default();
    let result = tokio::spawn(SOCKET_JOBS.scope(jobs.clone(), async move {
        test(isolated, config).await;
    }))
    .await;
    // Join even on an assertion failure. Propagate errors after cleanup.
    let disconnected = drain_sockets(&jobs).await;
    // Retry only a deadlocked teardown statement.
    let drop_schema = format!("DROP SCHEMA {schema} CASCADE");
    for attempt in 0..3 {
        match db.batch_execute(&drop_schema).await {
            Ok(()) => break,
            Err(e)
                if attempt < 2
                    && e.code()
                        == Some(&tokio_postgres::error::SqlState::T_R_DEADLOCK_DETECTED) =>
            {
                tokio::task::yield_now().await;
            }
            Err(e) => panic!("could not drop test schema: {e}"),
        }
    }
    result.unwrap();
    disconnected.unwrap();
}

use super::{Identity, State, commands};
use serde_json::{Value, json};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use trace7_network::Budget;

/// For tests needing full command dispatch, run
/// `testdb::replicas(async |db,left,right| { ... }).await`. Each node uses
/// its own connection pools, sessions and socket state share only the test
/// schema. No environment variables or external databases are consulted.
/// Use `left.peer("name").await` then `right.resume(&peer)` for the same
/// authenticated session. Dispatch commits one command at a time. The
/// returned control client may hold locks independently of either node.
pub(super) async fn replicas<F>(test: impl FnOnce(Client, Node, Node) -> F + Send + 'static)
where
    F: Future<Output = ()> + Send + 'static,
{
    schema(move |db, config| async move {
        super::KEY.get_or_init(|| [47; 32]);
        test(db, Node::new(&config), Node::new(&config)).await;
    })
    .await
}

static NEXT: AtomicU64 = AtomicU64::new(1);
fn nonce() -> String {
    format!("db-test-{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

pub(super) struct Node(pub(super) Arc<State>);

impl Node {
    /// Exercise real upgrade, admission and disconnect paths with this
    /// fixture's isolated pools. No process-wide listeners or background
    /// maintenance workers are necessary.
    fn running(&self) -> (crate::app::App, tokio::task::JoinHandle<()>) {
        let (app, mut frames) = crate::app::App::test_channel();
        #[cfg(feature = "native-metrics")]
        let app = {
            let mut app = app;
            app.telemetry = self.0.telemetry.clone();
            app
        };
        let state = self.0.clone();
        let task = tokio::spawn(async move {
            let mut jobs = tokio::task::JoinSet::new();
            let mut inboxes = std::collections::HashMap::new();
            while let Some(frame) = frames.recv().await {
                if !state.dispatch(frame, &mut jobs, &mut inboxes) {
                    break;
                }
                while let Some(result) = jobs.try_join_next() {
                    result.unwrap();
                }
            }
            drop(frames);
            drop(inboxes);
            while let Some(result) = jobs.join_next().await {
                result.unwrap();
            }
        });
        (app, task)
    }

    fn new(config: &Config) -> Self {
        Self(Arc::new(State {
            sockets: Arc::new(super::Sockets::new(false)),
            #[cfg(feature = "native-metrics")]
            telemetry: None,
            hello: json!({}),
            accounts: super::Pool::isolated(config.clone()),
            games: super::Pool::isolated(config.clone()),
            admission: Default::default(),
            archive_admission: Default::default(),
            cluster: None,
            public: false,
            public_origins: vec![],
            requests: Mutex::new(Budget::new(120, 10)),
            refreshes: Mutex::new(Budget::new(12, 1)),
            portraits: Default::default(),
            audience: Default::default(),
            pointers: Mutex::new(Budget::new(20, 12)),
        }))
    }

    pub(super) fn join(&self, identity: Identity) -> Peer {
        Peer {
            state: self.0.clone(),
            identity,
            connection: nonce(),
            disconnected: AtomicBool::new(false),
        }
    }

    pub fn guest(&self, owner: &str) -> Peer {
        self.join(Identity::fixture(owner.into(), None, None))
    }

    pub async fn peer(&self, name: &str) -> Peer {
        self.account(name, name).await
    }

    /// Cluster hints accept only real owner-token shapes.
    pub async fn member(&self, name: &str) -> Peer {
        use sha2::{Digest, Sha256};
        self.account(name, &format!("{:x}", Sha256::digest(nonce())))
            .await
    }

    async fn account(&self, name: &str, owner: &str) -> Peer {
        let mut db = self.0.accounts.acquire().await.unwrap();
        let tx = db.transaction().await.unwrap();
        let session = nonce();
        tx.execute(
            "INSERT INTO accounts(owner,username,recovery,profile) VALUES($1,$2,'stub','{}')",
            &[&owner, &name],
        )
        .await
        .unwrap();
        tx.execute(
            "INSERT INTO sessions(token,owner,expires) VALUES($1,$2,now()+interval '1 hour')",
            &[&session, &owner],
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        self.join(Identity::fixture(
            owner.into(),
            Some(name.into()),
            Some(session),
        ))
    }

    pub fn resume(&self, peer: &Peer) -> Peer {
        self.join(peer.identity.clone())
    }
}

pub(super) struct Peer {
    state: Arc<State>,
    pub(super) identity: Identity,
    connection: String,
    disconnected: AtomicBool,
}

impl Peer {
    fn client(&self) -> commands::Client<'_> {
        commands::Client {
            hello: &self.state.hello,
            identity: &self.identity,
            connection: &self.connection,
            network: "loopback",
            disconnected: &self.disconnected,
            in_lobby: false,
            watching: None,
            following: None,
            waiting: None,
        }
    }
    pub fn disconnect(&self) {
        self.disconnected.store(true, Ordering::Release);
    }

    pub(super) async fn dispatch(
        &self,
        op: &str,
        mut args: Value,
        id: &str,
    ) -> commands::Result<super::Update> {
        args["op"] = op.into();
        args["id"] = id.into();
        let bytes = serde_json::to_vec(&args).unwrap();
        Box::pin(commands::dispatch(
            &self.state,
            self.client(),
            id,
            op,
            &args,
            &bytes,
        ))
        .await
    }

    /// Inspect the push itself, without fetching a later seat snapshot.
    pub async fn publish(&self, op: &str, args: Value) -> Vec<super::delivery::Notice> {
        self.dispatch(op, args, &nonce())
            .await
            .unwrap_or_else(|e| panic!("{op}: {e:?}"))
            .notifications
    }

    /// Supply the same request ID to check idempotence or receipt conflicts.
    pub async fn request(&self, op: &str, args: Value, id: &str) -> commands::Result<Value> {
        self.dispatch(op, args, id).await.map(|update| update.value)
    }

    pub async fn send(&self, op: &str, args: Value) -> Value {
        self.request(op, args, &nonce())
            .await
            .unwrap_or_else(|e| panic!("{op}: {e:?}"))
    }

    pub async fn reject(&self, op: &str, args: Value, reason: &str) {
        self.reject_id(op, args, &nonce(), reason).await;
    }

    pub async fn reject_id(&self, op: &str, args: Value, id: &str, reason: &str) {
        match self.request(op, args, id).await {
            Err(commands::Error::Message(message)) => assert!(
                message.contains(reason),
                "{op}: expected {reason} in {message}"
            ),
            other => panic!("{op}: expected {reason}, got {other:?}"),
        }
    }

    /// Deliver the next timer turn through the production plan/commit path.
    pub async fn opponent(&self, board: &str, revision: i32) -> bool {
        Box::pin(commands::opponent(
            &self.state,
            self.client(),
            board,
            revision,
        ))
        .await
        .unwrap()
        .is_some()
    }
}

/// Every regenerated menu gets fresh keys. Apart from these keys and the
/// controls referring to them, the entire seat view must be unchanged.
pub(super) fn fresh_offer(current: &Value, prior: &Value) {
    let mut expected = prior.clone();
    for path in ["/actions", "/responses", "/nextActions", "/prepare/actions"] {
        let Some(entries) = prior.pointer(path).and_then(Value::as_array) else {
            continue;
        };
        let fresh = current.pointer(path).and_then(Value::as_array).unwrap();
        assert_eq!(entries.len(), fresh.len(), "{path}");
        for (i, (a, b)) in entries.iter().zip(fresh).enumerate() {
            let (old, key) = (&a["key"], &b["key"]);
            assert!(old.is_string() && key.is_string(), "{path}/{i}");
            assert_ne!(old, key, "{path}/{i}");
            // Rewinds reissue the comparison on the new branch too. The
            // set of repeatable actions and all prices must be unchanged.
            if let Some(prior) = a.get("repeatKey") {
                let next = &b["repeatKey"];
                assert!(prior.is_string() && next.is_string(), "{path}/{i}");
                assert_ne!(next, key, "{path}/{i}");
                expected.pointer_mut(path).unwrap()[i]["repeatKey"] = next.clone();
            }
            if expected["pause"]["key"] == *old {
                expected["pause"]["key"] = key.clone();
            }
            if expected["prepared"] == *old {
                expected["prepared"] = key.clone();
            }
            expected.pointer_mut(path).unwrap()[i]["key"] = key.clone();
        }
    }
    assert_eq!(current, &expected);
}
