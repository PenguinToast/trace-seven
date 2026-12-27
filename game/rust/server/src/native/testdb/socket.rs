//! A real authenticated Peer FIFO on the private test schema. Capture only
//! the final socket frames so subscription and refresh checks run unchanged.
use super::{Peer, nonce};
use crate::{
    app::{Access, ClientInfo, Frame, Request},
    native::{State, peer, registry},
    ws::capture::Capture,
};
use serde_json::{Value, json};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::Duration,
};
use tokio::{sync::mpsc, time::timeout};

static NEXT_SOCKET: AtomicU32 = AtomicU32::new(100_000);

pub(in crate::native) struct Socket {
    id: u32,
    state: Arc<State>,
    input: mpsc::UnboundedSender<Frame>,
    output: Capture,
    pending: Vec<Value>,
    disconnected: Arc<AtomicBool>,
}

impl Peer {
    pub(in crate::native) async fn socket(&self) -> Socket {
        self.connected().await.0
    }

    pub(in crate::native) async fn connected(&self) -> (Socket, Value) {
        let (socket, hello) = self.greeting().await;
        assert!(hello["connectionId"].is_string(), "{hello}");
        (socket, hello["connectionId"].clone())
    }

    pub(in crate::native) async fn greeting(&self) -> (Socket, Value) {
        let guest = self
            .identity
            .user
            .is_none()
            .then(|| self.identity.owner.clone());
        let origin = String::from(if guest.is_some() {
            "https://fixture.example"
        } else {
            "http://localhost"
        });
        let request = Request {
            url: "/ws".into(),
            method: "GET".into(),
            headers: [("origin".into(), origin.clone())].into(),
            client: ClientInfo {
                origin,
                network: "loopback".into(),
                access: Access {
                    session: self.identity.session.clone(),
                    guest,
                    operation: None,
                },
            },
        };
        Socket::open(
            self.state.clone(),
            request,
            json!({"user":self.identity.user}),
        )
        .await
    }
}

impl Socket {
    pub(in crate::native) async fn open(
        state: Arc<State>,
        request: Request,
        mut message: Value,
    ) -> (Self, Value) {
        let (input, rx) = mpsc::unbounded_channel();
        let id = NEXT_SOCKET.fetch_add(1, Ordering::Relaxed);
        let output = state.sockets.capture(id);
        let disconnected = Arc::new(AtomicBool::new(false));
        let task = tokio::spawn(Box::pin(super::HOSTED.scope(
            crate::native::hosted(),
            peer::serve(state.clone(), id, request, rx, disconnected.clone()),
        )));
        super::track_socket(task);
        let mut socket = Socket {
            id,
            state,
            input,
            output,
            pending: vec![],
            disconnected,
        };
        message["op"] = "hello".into();
        message["protocol"] = 1.into();
        socket.write(message);
        let hello = socket.next(|_| true).await;
        (socket, hello)
    }
}

impl Socket {
    pub(in crate::native) fn write(&self, value: Value) {
        self.input
            .send(Frame {
                payload: serde_json::to_vec(&value).unwrap().into(),
                #[cfg(feature = "native-metrics")]
                queued: self.state.telemetry.as_ref().map(|m| {
                    let op = value["op"].as_str().unwrap_or("invalid");
                    m.enqueue(crate::native::metrics::Operation::new(op), None)
                }),
            })
            .unwrap();
    }

    pub async fn next(&mut self, select: impl Fn(&Value) -> bool) -> Value {
        if let Some(i) = self.pending.iter().position(&select) {
            return self.pending.remove(i);
        }
        timeout(Duration::from_secs(5), async {
            loop {
                let value = self.output.next().await;
                if select(&value) {
                    return value;
                }
                assert!(value.get("close").is_none(), "unexpected close: {value}");
                self.pending.push(value);
            }
        })
        .await
        .unwrap_or_else(|_| {
            panic!(
                "missing push; pending {:?}",
                self.pending
                    .iter()
                    .map(|v| v.as_object().unwrap().keys().collect::<Vec<_>>())
                    .collect::<Vec<_>>()
            )
        })
    }

    /// Hello precedes the first directory read. Before testing a room creation
    /// push, consume the empty lobby so the new room cannot be included in
    /// that first snapshot and its unchanged update suppressed.
    pub async fn empty_lobby(&mut self) {
        let first = self.next(|v| v["lobby"].is_object()).await;
        assert_eq!(first["lobby"]["rooms"], json!([]));
    }

    /// Pipeline commands before waiting on either reply.
    pub fn enqueue(&self, op: &str, mut args: Value) -> String {
        let id = nonce();
        args["op"] = op.into();
        args["id"] = id.clone().into();
        self.write(args);
        id
    }

    pub async fn request(&mut self, op: &str, args: Value) -> Value {
        self.request_id(op, args, &nonce()).await
    }

    pub async fn request_id(&mut self, op: &str, mut args: Value, id: &str) -> Value {
        args["op"] = op.into();
        args["id"] = id.into();
        self.write(args);
        self.next(|row| row["id"] == id).await
    }

    pub async fn send(&mut self, op: &str, args: Value) -> Value {
        let mut reply = self.request(op, args).await;
        assert!(reply["error"].is_null(), "{op}: {reply}");
        reply["value"].take()
    }

    pub async fn revision(&mut self, game: &str, revision: i32) -> Value {
        self.next(|frame| {
            let brief = &frame["snapshot"]["brief"];
            brief["id"] == game && brief["revision"] == revision
        })
        .await["snapshot"]
            .take()
    }

    pub fn snapshots(&self) -> impl Iterator<Item = &Value> {
        self.pending.iter().filter_map(|v| v.get("snapshot"))
    }
}

impl Drop for Socket {
    fn drop(&mut self) {
        self.disconnected.store(true, Ordering::Release);
        registry::disconnect(&self.state, self.id);
    }
}

impl Socket {
    /// Unsolicited frames preceding the latest reply. For an absence check,
    /// first issue a request so earlier pushes have crossed the FIFO.
    pub fn pending(&self) -> &[Value] {
        &self.pending
    }
    pub fn clear_pending(&mut self) {
        self.pending.clear()
    }
    pub async fn reject(&mut self, op: &str, args: Value, reason: &str) {
        let v = self.request(op, args).await;
        assert!(
            v["error"]
                .as_str()
                .is_some_and(|e| e.to_lowercase().contains(reason)),
            "{op}: expected {reason}, got {v}"
        );
    }
    pub async fn deal(&mut self, runner: &mut Self, spectators: bool) -> (Value, Value) {
        let room = self
            .send(
                "room",
                json!({"format":"starter","side":"corp","private":true,"spectators":spectators}),
            )
            .await;
        runner
            .send("join", json!({"room":room,"side":"runner"}))
            .await;
        for seat in [&mut *self, runner] {
            seat.send(
                "ready",
                json!({"room":room,"ready":true,"spectators":spectators}),
            )
            .await;
        }
        let table = self.send("inspect", json!({"room":room})).await;
        assert!(table["match"].is_string());
        (room, table["match"].clone())
    }
    pub async fn watch(&mut self, id: &Value) -> Value {
        self.send("watch", json!({"match":id})).await
    }
    pub fn stamp(board: &Value) -> Value {
        let brief = &board["brief"];
        json!({"match":brief["id"],"revision":brief["revision"],"branch":brief["branch"]})
    }
    pub async fn answer(&mut self, board: &Value, kind: &str) -> Value {
        let mut stamp = Self::stamp(board);
        stamp["key"] = match kind {
            "concede" | "undo" => kind.into(),
            _ => board["view"]["actions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["kind"] == kind)
                .unwrap_or_else(|| panic!("missing {kind}: {}", board["view"]["actions"]))["key"]
                .clone(),
        };
        self.send("move", stamp).await
    }
    pub async fn play(&mut self, id: &Value, kind: &str) -> Value {
        let board = self.watch(id).await;
        self.answer(&board, kind).await
    }
}

impl Socket {
    /// Lossy pointers bypass the command queue and share the live grant.
    pub fn pointer(&self, message: Value) {
        registry::pointer(&self.state, self.id, &serde_json::to_vec(&message).unwrap());
    }
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_committed_move_delivers_the_new_private_board_before_its_receipt() {
    super::replicas(|_, node, _| async move {
        let mut corp = node.member("North").await.socket().await;
        let mut runner = node.member("South").await.socket().await;
        let (_, game) = corp.deal(&mut runner, false).await;
        let opening = corp.watch(&game).await;
        corp.clear_pending();
        let revision = corp.answer(&opening, "keep").await;
        let board = corp
            .snapshots()
            .find(|s| s["brief"]["id"] == game && s["brief"]["revision"] == revision)
            .expect("the old controls must not reopen when a successful receipt arrives");
        assert_eq!(board["brief"]["side"], "corp");
        let hand = board["view"]["runner"]["hand"].as_array().unwrap();
        assert!(!hand.is_empty() && hand.iter().all(|card| card["id"].is_null()));
    })
    .await;
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_stale_move_or_rewind_refreshes_only_the_watched_seat_without_retrying() {
    super::replicas(|_, left, right| async move {
        let owner = left.member("North").await;
        let mut corp = owner.socket().await;
        let mut runner = left.member("South").await.socket().await;
        let (_, game) = corp.deal(&mut runner, false).await;
        let opening = corp.watch(&game).await;
        // This node doesn't subscribe to the other node. A lost notification
        // must not strand the original tab at the old revision.
        let mut other = right.resume(&owner).socket().await;
        let revision = other.answer(&opening, "keep").await;
        let mut idle = owner.socket().await;
        for op in ["move", "rewind"] {
            corp.clear_pending();
            let mut old = Socket::stamp(&opening);
            if op == "move" {
                old["key"] = opening["view"]["actions"][0]["key"].clone();
            } else {
                old["to"] = 0.into();
            }
            idle.reject(op, old.clone(), "board changed").await;
            assert!(idle.snapshots().next().is_none());
            corp.reject(op, old, "board changed").await;
            let board = corp
                .snapshots()
                .find(|s| s["brief"]["id"] == game)
                .expect("a stale tab needs a fresh board before the rejection");
            assert_eq!(board["brief"]["revision"], revision);
            assert_eq!(board["brief"]["side"], "corp");
            assert!(board["brief"]["winner"].is_null());
            assert!(board["rewind"].is_null());
        }
        assert_eq!(corp.watch(&game).await["brief"]["revision"], revision);
    })
    .await;
}
