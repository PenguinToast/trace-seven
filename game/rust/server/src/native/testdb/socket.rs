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
        let (socket, hello) = Socket::open(
            self.state.clone(),
            request,
            json!({"user":self.identity.user}),
        )
        .await;
        assert!(hello["connectionId"].is_string(), "{hello}");
        (socket, hello["connectionId"].clone())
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
        tokio::spawn(Box::pin(super::HOSTED.scope(
            crate::native::hosted(),
            peer::serve(state.clone(), id, request, rx, disconnected.clone()),
        )));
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
