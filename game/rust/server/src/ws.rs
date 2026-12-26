//! WebSocket admission, dispatch and lifecycle. No socket I/O or waiting on
//! the game while the registry is locked. In particular, a slow replay reader
//! cannot block a move on another table.
mod admission;
#[cfg(test)]
pub(crate) mod capture;
mod wire;

#[cfg(feature = "native-metrics")]
use crate::native::metrics::SocketTrace;
use crate::{
    app::{App, Input, Request as Admission},
    empty,
};
use admission::{Full, Pending, Route};
use bytes::Bytes;
use http::{Request, Response};
use hyper::body::Incoming;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore, mpsc, oneshot};
use tokio_tungstenite::tungstenite::{Utf8Bytes, protocol::CloseFrame};
use trace7_assets::Body;
use trace7_network::Budget;
use wire::{End, Outbound};

const MIB: usize = 1024 * 1024;
const PER_SOCKET: usize = 40 * MIB;
const SHARED: usize = 72 * MIB;
// A pointer update and an immediate clear can arrive together.
// A few small queued frames don't imply the network is backpressured.
const POINTER_BURST: usize = 4096;

#[derive(PartialEq)]
enum Handoff {
    Legacy,
    Enabled,
    Paused,
}

struct Peer {
    // Meaningful only while Pending still holds a ticket on this socket.
    #[cfg(feature = "native-metrics")]
    prior: Option<crate::native::metrics::Operation>,
    #[cfg(feature = "native-metrics")]
    trace: Option<Box<SocketTrace>>,
    hello: Option<OwnedSemaphorePermit>,
    handoff: Handoff,
    restart: Option<oneshot::Sender<()>>,
    outgoing: mpsc::UnboundedSender<Outbound>,
    buffered: Arc<Semaphore>,
    abort: Option<oneshot::Sender<&'static str>>,
    closing: bool,
}

impl Peer {
    // While hello is in flight, wait until the greeting is queued. A
    // legacy client never gets a new control frame or holds up a restart.
    fn request_pause(&mut self, shared: &Arc<Semaphore>) {
        if self.restart.is_some() && self.hello.is_none() {
            if self.handoff == Handoff::Enabled {
                self.send(shared, Bytes::from_static(br#"{"restart":true}"#), false);
            } else {
                self.restart = None;
            }
        }
    }

    fn restart_if_idle(&mut self, pending: bool) {
        if !pending && self.handoff == Handoff::Paused {
            // The acknowledged notice already identifies the restart. Use
            // Going Away here because WebKit can turn 1012 into an error.
            self.close(1001, Utf8Bytes::from_static("Server restarting"));
        }
    }

    fn close(&mut self, code: u16, reason: Utf8Bytes) {
        if !self.closing {
            self.closing = true;
            self.restart = None;
            let _ = self.outgoing.send(Outbound::Close(CloseFrame {
                code: code.into(),
                reason,
            }));
        }
    }

    fn abort(&mut self, reason: &'static str) {
        self.closing = true;
        self.restart = None;
        if let Some(tx) = self.abort.take() {
            let _ = tx.send(reason);
        }
    }

    fn send(&mut self, shared: &Arc<Semaphore>, data: Bytes, disposable: bool) {
        if self.closing
            || disposable
                && (self.buffered.available_permits() <= PER_SOCKET - POINTER_BURST
                    || shared.available_permits() <= 8 * MIB)
        {
            return;
        }
        // Account for tiny messages too. Both reservations travel with the
        // write and are freed on flush, cancellation or a dropped receiver.
        let size = data.len().max(64) as u32;
        let (Ok(local), Ok(global)) = (
            self.buffered.clone().try_acquire_many_owned(size),
            shared.clone().try_acquire_many_owned(size),
        ) else {
            self.abort("backpressure");
            return;
        };
        let _ = self.outgoing.send(Outbound::Text(data, local, global));
    }
}

struct State {
    stopping: bool,
    upgrades: Budget,
    messages: Budget,
    pointers: Budget,
    #[cfg(feature = "native-metrics")]
    browser: crate::native::browser::Limits,
    #[cfg(feature = "native-metrics")]
    acknowledgements: Budget,
    next: u32,
    peers: HashMap<u32, Peer>,
    pending: Pending,
}

pub struct Sockets {
    state: Mutex<State>,
    waiting: Arc<Semaphore>,
    sending: Arc<Semaphore>,
    closed: Notify,
}

impl Sockets {
    pub fn new(public: bool) -> Self {
        Self {
            state: Mutex::new(State {
                stopping: false,
                upgrades: Budget::new(20, 1),
                messages: if public {
                    Budget::new(150, 30)
                } else {
                    Budget::new(600, 200)
                },
                pointers: Budget::new(180, 90),
                #[cfg(feature = "native-metrics")]
                browser: Default::default(),
                #[cfg(feature = "native-metrics")]
                acknowledgements: Budget::new(120, 60),
                next: 0,
                peers: HashMap::new(),
                pending: Pending::default(),
            }),
            waiting: Arc::new(Semaphore::new(16)),
            sending: Arc::new(Semaphore::new(SHARED)),
            closed: Notify::new(),
        }
    }

    pub fn upgrade(
        self: &Arc<Self>,
        req: Request<Incoming>,
        address: &str,
        meta: Admission,
        app: App,
    ) -> Response<Body> {
        let Ok(hello) = self.waiting.clone().try_acquire_owned() else {
            app.upgrade("capacity");
            return wire::reject(429);
        };
        {
            let mut state = self.state.lock().unwrap();
            if state.stopping {
                app.upgrade("unavailable");
                return wire::reject(503);
            }
            if !state.upgrades.take(address, 1) {
                app.upgrade("rate_limit");
                return wire::reject(429);
            }
        }
        let Some(response) = wire::handshake(&req) else {
            app.upgrade("protocol");
            return wire::reject(if req.method() == http::Method::GET {
                400
            } else {
                405
            });
        };
        let sockets = self.clone();
        let address = address.to_owned();
        let upgraded = hyper::upgrade::on(req);
        tokio::spawn(async move {
            let Ok(stream) = upgraded.await else {
                app.upgrade("protocol");
                return;
            };
            let (outgoing, rx) = mpsc::unbounded_channel();
            let (abort, cancelled) = oneshot::channel();
            let id = {
                let mut state = sockets.state.lock().unwrap();
                if state.stopping {
                    app.upgrade("unavailable");
                    return;
                }
                let id = loop {
                    state.next = state.next.wrapping_add(1).max(1);
                    if !state.peers.contains_key(&state.next) && !state.pending.contains(state.next)
                    {
                        break state.next;
                    }
                };
                if !app.send(Input::Open(id, Box::new(meta))) {
                    app.upgrade("capacity");
                    return;
                }
                app.upgrade("accepted");
                state.peers.insert(
                    id,
                    Peer {
                        hello: Some(hello),
                        handoff: Handoff::Legacy,
                        restart: None,
                        #[cfg(feature = "native-metrics")]
                        prior: None,
                        #[cfg(feature = "native-metrics")]
                        trace: None,
                        outgoing,
                        abort: Some(abort),
                        closing: false,
                        buffered: Arc::new(Semaphore::new(PER_SOCKET)),
                    },
                );
                id
            };
            let reason = tokio::select! {
                cause = cancelled => cause.unwrap_or("abnormal"),
                outcome = wire::run(stream, rx, &sockets, id, &address, &app) => outcome,
            };
            // Even a saturated queue must see this disconnect. Retain the
            // id until its close has entered the same FIFO as its commands.
            #[cfg(feature = "native-metrics")]
            let evidence;
            {
                let mut state = sockets.state.lock().unwrap();
                let peer = state.peers.get_mut(&id).unwrap();
                peer.closing = true;
                peer.restart = None;
                #[cfg(feature = "native-metrics")]
                {
                    evidence = (peer.trace.take(), state.pending.count(id));
                }
            }
            #[cfg(feature = "native-metrics")]
            if let Some(metrics) = &app.telemetry {
                metrics.socket_closed(evidence.0, reason, evidence.1);
            }
            app.closed(id, reason).await;
            let mut state = sockets.state.lock().unwrap();
            state.peers.remove(&id);
            if state.peers.is_empty() {
                sockets.closed.notify_waiters();
            }
        });
        response
    }

    #[cfg(feature = "native-metrics")]
    pub(crate) fn admit_browser(&self, address: &str) -> bool {
        self.state.lock().unwrap().browser.admit(address)
    }

    #[cfg(feature = "native-metrics")]
    pub(crate) fn trace_socket(&self, id: u32, trace: SocketTrace) {
        if let Some(peer) = self.state.lock().unwrap().peers.get_mut(&id) {
            peer.trace = Some(Box::new(trace));
        }
    }

    #[cfg(feature = "native-metrics")]
    pub(crate) fn trace_board(&self, id: u32, update: impl FnOnce(&mut SocketTrace)) {
        if let Some(trace) = self
            .state
            .lock()
            .unwrap()
            .peers
            .get_mut(&id)
            .and_then(|p| p.trace.as_mut())
        {
            update(trace);
        }
    }

    fn input(&self, app: &App, id: u32, address: &str, text: Utf8Bytes) -> Result<(), End> {
        let route = Route::parse(&text);
        let mut state = self.state.lock().unwrap();
        let peer = &state.peers[&id];
        if peer.closing || (state.stopping && peer.restart.is_none()) {
            return Ok(());
        }
        // This socket's reads are ordered. All commands before the ACK
        // have entered the application FIFO, even if a write is blocked.
        if peer.restart.is_some()
            && peer.hello.is_none()
            && text.as_str() == r#"{"restartAck":true}"#
        {
            let pending = state.pending.contains(id);
            let peer = state.peers.get_mut(&id).unwrap();
            peer.restart = None;
            peer.handoff = Handoff::Paused;
            peer.restart_if_idle(pending);
            return Ok(());
        }
        if route == Route::BoardSeen {
            // Optional receipts are lossy and independent of command admission.
            #[cfg(feature = "native-metrics")]
            if peer.trace.is_some()
                && text.len() <= 256
                && let Some(metrics) = &app.telemetry
                && state.acknowledgements.take(address, 1)
                && let Some(event) = state
                    .peers
                    .get_mut(&id)
                    .and_then(|p| p.trace.as_mut())
                    .and_then(|trace| trace.seen(&text))
            {
                drop(state);
                metrics.socket_event(event);
            }
            return Ok(());
        }
        if route == Route::BrowserError {
            // Keep socket order without counting a diagnostic as a game
            // operation. Saturated queues drop reports without disconnecting.
            #[cfg(feature = "native-metrics")]
            if peer.hello.is_none()
                && text.len() <= crate::native::browser::MAX_BYTES
                && app
                    .telemetry
                    .as_ref()
                    .is_some_and(|m| m.browser_reports_enabled())
                && state.browser.admit(address)
            {
                let _ = state
                    .pending
                    .submit(id, false, || app.command(id, Bytes::from(text), None));
            }
            return Ok(());
        }
        if text.len() <= 512 && peer.hello.is_none() && route == Route::Pointer {
            if state.pointers.take(address, 1) {
                app.send(Input::Pointer(id, Bytes::from(text)));
            }
            return Ok(());
        }
        #[cfg(feature = "native-metrics")]
        let operation = app.telemetry.as_ref().map(|_| {
            use crate::native::metrics::Operation;
            if peer.hello.is_some() && !state.pending.contains(id) {
                Operation::HELLO
            } else if let Route::Command(Some(op)) = &route {
                Operation::new(op.as_ref())
            } else {
                Operation::new("invalid")
            }
        });
        #[cfg(feature = "native-metrics")]
        let prior = peer.prior.filter(|_| state.pending.contains(id));
        let archive = match route {
            Route::Command(Some(name)) => crate::app::ARCHIVE.contains(&name.as_ref()),
            Route::Unknown => true,
            _ => false,
        };
        if !state.messages.take(address, 1) {
            return Err(End::policy("rate_limit"));
        }
        state
            .pending
            .submit(id, archive, || {
                #[cfg(feature = "native-metrics")]
                let queued = app
                    .telemetry
                    .as_ref()
                    .zip(operation)
                    .map(|(m, op)| m.enqueue(op, prior));
                app.command(
                    id,
                    Bytes::from(text),
                    #[cfg(feature = "native-metrics")]
                    queued,
                )
            })
            .map_err(|error| match error {
                Full::Queue => End::policy("capacity"),
                Full::Archive | Full::Service => {
                    End::close("capacity", 1013, "Server busy. Please reconnect.")
                }
            })?;
        #[cfg(feature = "native-metrics")]
        if let Some(peer) = state.peers.get_mut(&id) {
            peer.prior = operation;
        }
        Ok(())
    }

    pub fn send(&self, id: u32, data: Bytes, disposable: bool) {
        if let Some(peer) = self.state.lock().unwrap().peers.get_mut(&id) {
            peer.send(&self.sending, data, disposable);
        }
    }

    pub fn close(&self, id: u32, code: u16, reason: &str) {
        if let Some(peer) = self.state.lock().unwrap().peers.get_mut(&id) {
            peer.close(code, reason.to_owned().into());
        }
    }

    /// Sent once by the authenticated hello, before its greeting. Keep the
    /// credential itself out of the transport and its outgoing queue.
    pub(crate) fn resumed(&self, id: u32) {
        if let Some(peer) = self.state.lock().unwrap().peers.get(&id) {
            let _ = peer.outgoing.send(Outbound::Resumed);
        }
    }

    pub fn enable_handoff(&self, id: u32) {
        if let Some(peer) = self.state.lock().unwrap().peers.get_mut(&id) {
            peer.handoff = Handoff::Enabled;
        }
    }

    pub fn complete(&self, id: u32, authenticated: bool) {
        let mut state = self.state.lock().unwrap();
        state.pending.complete(id);
        let pending = state.pending.contains(id);
        if let Some(peer) = state.peers.get_mut(&id) {
            if authenticated {
                peer.hello = None;
                peer.request_pause(&self.sending);
            }
            // Completion follows the private board and reply enqueues. The
            // close shares their FIFO and needn't wait for another player.
            peer.restart_if_idle(pending);
        }
    }

    // Stop upgrades first. Give each negotiated client one ordered chance
    // to pause its sends. Dropping the sender on ACK or disconnect seals
    // that peer's input without closing its outgoing reply queue.
    pub async fn drain(&self) {
        let mut waiting = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            if state.stopping {
                return;
            }
            state.stopping = true;
            for peer in state.peers.values_mut() {
                if peer.closing || (peer.hello.is_none() && peer.handoff == Handoff::Legacy) {
                    continue;
                }
                let (tx, rx) = oneshot::channel();
                peer.restart = Some(tx);
                peer.request_pause(&self.sending);
                waiting.push(rx);
            }
        }
        let _ = tokio::time::timeout(Duration::from_secs(1), async {
            for ack in waiting {
                let _ = ack.await;
            }
        })
        .await;
        self.stop();
    }

    // Serialize with input() so all accepted frames precede application stop.
    pub fn stop(&self) {
        let mut state = self.state.lock().unwrap();
        state.stopping = true;
        for peer in state.peers.values_mut() {
            peer.restart = None;
        }
    }

    pub async fn shutdown(&self) {
        let closed = self.closed.notified();
        {
            let mut state = self.state.lock().unwrap();
            state.stopping = true;
            if state.peers.is_empty() {
                return;
            }
            for peer in state.peers.values_mut() {
                peer.close(1012, Utf8Bytes::from_static("Server restarting"));
            }
        }
        closed.await;
    }
}
