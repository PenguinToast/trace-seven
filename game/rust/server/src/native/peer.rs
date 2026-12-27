//! A single socket consumes commands and refreshes in order. Only verified
//! snapshots and subscriptions can authorize a subsequent delivery.
use super::{
    Identity, Request, State, account, audience, commands,
    delivery::{Addressed, Board},
    opponent::{Speed, Timers},
    registry::{self, Event},
    rooms,
};
use bytes::Bytes;
use serde_json::{Value, json};
use std::{
    borrow::Cow,
    hash::{BuildHasher, RandomState},
    sync::{
        Arc, LazyLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::sync::mpsc;
#[cfg(feature = "native-metrics")]
mod decoding;
mod viewers;

/// Proves the destination came from the socket handling this push.
/// A routing hint or a saved owner alone cannot open a private frame.
pub(super) struct Destination<'a>(&'a Identity);

impl<'a> Destination<'a> {
    pub(super) fn identity(self) -> &'a Identity {
        self.0
    }

    #[cfg(test)]
    pub(super) fn for_test(who: &'a Identity) -> Self {
        Self(who)
    }
}

struct Peer {
    state: Arc<State>,
    id: u32,
    identity: Identity,
    connection: String,
    neural_advertised: bool,
    initial_speed: Speed,
    timers: Timers,
    network: String,
    in_lobby: bool,
    lobby_hash: Option<u64>,
    watching: Option<String>,
    following: Option<Value>,
    waiting: Option<(super::delivery::Waiting, Value)>,
    subscribed: Vec<audience::Table>,
    preview: Option<String>,
    revision: i32,
    #[cfg(feature = "native-metrics")]
    deliveries: decoding::Deliveries,
    #[cfg(feature = "native-metrics")]
    replies: super::browser::Replies,
    expiry: tokio::time::Instant,
    disconnected: Arc<AtomicBool>,
}

// Serialize large state replies directly from borrowed command output.
#[derive(serde::Serialize)]
struct Response<'a> {
    id: &'a str,
    value: &'a Value,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum HelloFailure {
    Protocol,
    Account(account::HelloError),
    RateLimit,
    Pool,
    Connection,
}

impl HelloFailure {
    fn close(self, state: &State, id: u32) {
        match self {
            Self::Protocol => state.close(id, 1008, "Invalid request"),
            Self::RateLimit => state.close(id, 1013, "Reconnecting too quickly"),
            Self::Pool | Self::Connection => state.close(id, 1013, "Please reconnect."),
            Self::Account(error @ account::HelloError::InvalidGuest) => {
                state.close(id, 1008, error.message());
            }
            Self::Account(error) => {
                let auth = if error == account::HelloError::Claimed {
                    "claimed"
                } else {
                    "changed"
                };
                state.send(id, &json!({"auth":auth,"error":error.message()}));
                state.close(id, 4001, "Session changed");
            }
        }
    }
}

impl Peer {
    async fn hello(
        state: Arc<State>,
        id: u32,
        request: Request,
        data: Bytes,
        disconnected: Arc<AtomicBool>,
    ) -> Result<Self, HelloFailure> {
        let frame = serde_json::from_slice::<Value>(&data).map_err(|_| HelloFailure::Protocol)?;
        if frame["op"] != "hello" || frame["protocol"].as_f64() != Some(1.) {
            return Err(HelloFailure::Protocol);
        }
        let db = state
            .games
            .acquire()
            .await
            .map_err(|_| HelloFailure::Pool)?;
        let identity = account::hello(&db, &request, &frame)
            .await
            .map_err(HelloFailure::Account)?;
        if state.public && !state.refreshes.lock().unwrap().take(&identity.owner, 1) {
            return Err(HelloFailure::RateLimit);
        }
        let mut greeting = state.hello.clone();
        if identity.user.is_some()
            && super::reports::is_admin(&*db, &identity.owner)
                .await
                .unwrap_or(false)
        {
            greeting["role"] = json!("admin");
            if super::neural::ready() {
                greeting["neural"] = true.into();
            }
        }
        drop(db);
        let connection =
            super::receipts::connection_id(&identity).map_err(|_| HelloFailure::Connection)?;
        greeting["connectionId"] = json!(connection);
        let previous = super::receipts::predecessor(&frame, &identity);
        if previous.is_some() {
            state.sockets.resumed(id);
        }
        #[cfg(feature = "native-metrics")]
        if let Some(metrics) = state
            .telemetry
            .as_ref()
            .filter(|m| m.browser_reports_enabled())
        {
            greeting["browserErrors"] = json!(true);
            greeting["socketTraces"] = json!(true);
            state.sockets.trace_socket(
                id,
                super::metrics::SocketTrace::open(metrics, &connection, previous, &frame),
            );
        }
        if frame["handoff"] == true {
            state.sockets.enable_handoff(id);
        }
        state.send(id, &greeting);
        Ok(Self {
            state,
            id,
            identity,
            connection,
            neural_advertised: greeting["neural"] == true,
            initial_speed: Speed::read(&frame),
            timers: Timers::default(),
            network: request.client.network,
            in_lobby: false,
            lobby_hash: None,
            watching: None,
            following: None,
            waiting: None,
            subscribed: Vec::new(),
            preview: None,
            revision: 0,
            #[cfg(feature = "native-metrics")]
            deliveries: decoding::Deliveries::default(),
            #[cfg(feature = "native-metrics")]
            replies: Default::default(),
            expiry: tokio::time::Instant::now(),
            disconnected,
        })
    }

    // An error response would acknowledge the request and discard it
    // client-side. Reconnect so a committed receipt can be recovered, or
    // the original request can be retried if the transaction rolled back.
    fn reconnect(&self) -> bool {
        self.state.close(self.id, 1012, "Please reconnect.");
        false
    }

    fn revoked(&self) {
        if self.identity.user.is_some() && tokio::time::Instant::now() >= self.expiry {
            self.state.close(self.id, 4001, "Session expired");
        } else {
            self.state.close(self.id, 4001, "Session changed");
        }
    }

    // A stale capability must disappear on demotion, including when the
    // command deliberately returns the same error as an ordinary table.
    async fn lost_neural_access(&self) -> bool {
        if !self.neural_advertised {
            return false;
        }
        let Ok(db) = self.state.games.acquire().await else {
            return false;
        };
        matches!(
            super::reports::is_admin(&*db, &self.identity.owner).await,
            Ok(false)
        )
    }

    async fn deadline(&self, db: &tokio_postgres::Client) -> Option<tokio::time::Instant> {
        let interval = Duration::from_secs(30);
        let remaining = if self.identity.session.is_some() {
            account::lifetime(db, &self.identity).await
        } else {
            account::valid(db, &self.identity)
                .await
                .map(|ok| ok.then_some(interval))
        };
        match remaining {
            Ok(Some(time)) => Some(tokio::time::Instant::now() + time.min(interval)),
            Ok(None) => {
                self.revoked();
                None
            }
            Err(_) => {
                self.reconnect();
                None
            }
        }
    }

    fn board(&mut self, board: &Board) {
        self.revision = board.revision;
        registry::board(&self.state, self.id, board);
    }

    #[cfg(feature = "native-metrics")]
    fn sent(&mut self, board: &Board) {
        self.deliveries.sent(&board.id, board.revision);
        if self.state.telemetry.is_some() {
            self.state.sockets.trace_board(self.id, |t| t.sent(board));
        }
    }

    fn client(&self) -> commands::Client<'_> {
        commands::Client {
            hello: &self.state.hello,
            identity: &self.identity,
            network: &self.network,
            connection: &self.connection,
            disconnected: &self.disconnected,
            in_lobby: self.in_lobby,
            watching: self.watching.as_deref(),
            following: self.following.as_ref(),
            waiting: self.waiting.as_ref().map(|(room, _)| room.address.as_str()),
        }
    }

    fn follow(&mut self, frame: Option<&Value>) {
        self.following = frame.map(|frame| {
            // Do not copy an admin flag or viewing keys into the other subscription type.
            if frame["op"] == "adminSpectate" {
                return json!({"match":frame["match"],"admin":true});
            }
            let mut saved = json!({});
            for key in ["match", "watchKey", "fullKey", "perspective"] {
                if let Some(v) = frame.get(key) {
                    saved[key] = v.clone();
                }
            }
            saved
        });
        registry::follow(
            self.id,
            frame.and_then(|p| p["match"].as_str()),
            self.following.as_ref().is_some_and(|f| f["admin"] == true),
        );
    }

    async fn observe(&mut self) -> bool {
        let Some(frame) = &self.following else {
            return true;
        };
        let admin = frame["admin"] == true;
        let op = if admin { "adminUpdate" } else { "spectate" };
        match commands::read_snapshot(&self.state, &self.client(), op, frame).await {
            Ok(update) => {
                let Some(board) = update.board.filter(|b| frame["match"] == b.id) else {
                    self.follow(None);
                    return false;
                };
                if admin {
                    if board.revision > self.revision {
                        self.revision = board.revision;
                        #[cfg(feature = "native-metrics")]
                        self.sent(&board);
                        self.state
                            .send(self.id, &json!({"adminBoard":update.value}));
                    }
                } else if board.revision >= self.revision {
                    self.board(&board);
                    #[cfg(feature = "native-metrics")]
                    self.sent(&board);
                    self.state.send(self.id, &json!({"snapshot":update.value}));
                }
                true
            }
            Err(commands::Error::Unavailable) => self.reconnect(),
            Err(commands::Error::Expired) => {
                self.revoked();
                false
            }
            Err(commands::Error::Internal) if admin => {
                self.follow(None);
                true
            }
            Err(commands::Error::Message(message)) if admin => {
                if message == "Admin access required." {
                    self.state.send(self.id, &json!({"role":"player"}));
                }
                self.follow(None);
                true
            }
            Err(commands::Error::Message(_) | commands::Error::Internal) => {
                self.state
                    .send(self.id, &json!({"viewingClosed":frame["match"]}));
                self.follow(None);
                true
            }
        }
    }

    fn waiting_room(&mut self, feed: Value, room: Option<super::delivery::Waiting>) {
        self.state.send(self.id, &json!({"spectatorRoom":feed}));
        self.waiting = room.map(|r| (r, feed));
    }

    async fn refresh_rooms(&mut self) -> bool {
        if let Some((room, previous)) = &self.waiting {
            let request = json!({"room":room.address,"watch":true});
            match commands::read_snapshot(&self.state, &self.client(), "followSpectators", &request)
                .await
            {
                Ok(update)
                    if update.value != *previous || update.waiting.as_ref() != Some(room) =>
                {
                    self.waiting_room(update.value, update.waiting)
                }
                Ok(_) => {}
                Err(commands::Error::Unavailable) => return self.reconnect(),
                Err(commands::Error::Expired) => {
                    self.revoked();
                    return false;
                }
                Err(commands::Error::Message(_) | commands::Error::Internal) => return false,
            }
        }
        if let Some(room) = self.preview.clone() {
            let request = json!({"room":room});
            let result =
                commands::read_snapshot(&self.state, &self.client(), "inspect", &request).await;
            let (value, preview) = match result {
                Ok(update) => (update.value, update.preview),
                Err(commands::Error::Unavailable) => return self.reconnect(),
                Err(commands::Error::Expired) => {
                    self.revoked();
                    return false;
                }
                Err(commands::Error::Message(_) | commands::Error::Internal) => (Value::Null, None),
            };
            let mut message = json!({"id": room});
            if !value.is_null() {
                message["value"] = value;
            }
            self.state.send(self.id, &json!({"roomPreview":message}));
            self.preview = preview;
            registry::inspecting(self.id, self.preview.is_some());
        }
        true
    }

    async fn refresh_seat(
        &mut self,
        game: &str,
        event: Option<&audience::Event>,
        _stale: bool,
    ) -> bool {
        // Routing hints are not authority. The ordinary watch path checks
        // identity before and after the transaction, the actual seat and
        // playback eligibility, then projects only that owner's board.
        let request = json!({"match":game});
        match commands::read_snapshot(&self.state, &self.client(), "watch", &request).await {
            Ok(update) => {
                if let Some(board) = update.board.filter(|b| b.id == game) {
                    #[cfg(feature = "native-metrics")]
                    if _stale && let Some(metrics) = &self.state.telemetry {
                        metrics.expect_board(&self.state.sockets, self.id, &board, "watch");
                    }
                    self.deliver(&board, &json!({"snapshot":update.value}));
                }
                if let Some(e) = event {
                    self.state.send(self.id, &e.message(game));
                }
                true
            }
            Err(commands::Error::Unavailable) => self.reconnect(),
            Err(commands::Error::Expired) => {
                self.revoked();
                false
            }
            // An old routing address may no longer own the seat.
            Err(commands::Error::Message(_) | commands::Error::Internal) => true,
        }
    }

    async fn event(&mut self, event: Event, first: bool) -> bool {
        let change = if let Event::Audience(message) = &event {
            Some(message.clone())
        } else {
            None
        };
        let lobby = matches!(event, Event::Lobby | Event::Audience(_));
        if let Event::Demoted(game) = event {
            if self
                .following
                .as_ref()
                .is_some_and(|f| f["admin"] == true && f["match"] == game.as_ref())
            {
                self.follow(None);
                self.state.send(self.id, &json!({"role":"player"}));
            }
            return true;
        }
        if let Event::Reconnect = event {
            return self.reconnect();
        }
        if let Event::Observe = event {
            return self.observe().await;
        }
        if let Event::Seat(game) = event {
            return self.refresh_seat(&game, None, false).await;
        }
        if let Event::Chat = event
            && !self.in_lobby
        {
            return true;
        }
        let Ok(db) = self.state.games.acquire().await else {
            return false;
        };
        // Coalesce through pool acquisition. Never discard an invalidation
        // that arrives once the snapshot read has started.
        if matches!(event, Event::Lobby) {
            registry::start_refresh(self.id);
        }
        let mut member = None;
        let output = match &event {
            Event::Lobby | Event::Audience(_) => rooms::read_lobby(
                &*db,
                Some(self.id),
                &self.identity,
                &self.state.public_origins,
                change.as_ref().map(|e| &e.change.table),
            )
            .await
            .map(|(wire, address)| {
                member = address;
                Cow::Owned(wire)
            }),
            Event::Chat => rooms::chat(&*db, &self.identity.owner)
                .await
                .map(|chat| Cow::Owned(json!({"lobbyChat":chat}))),
            Event::Board(snapshot) => {
                let Some(payload) = snapshot.for_peer(Destination(&self.identity)) else {
                    return false;
                };
                Ok(Cow::Borrowed(payload))
            }
            Event::Account { profile } => {
                let Some(expiry) = self.deadline(&db).await else {
                    return false;
                };
                self.expiry = expiry;
                if *profile && self.identity.user.is_some() {
                    let Ok(row) = db
                        .query_one(
                            "SELECT version FROM accounts WHERE owner=$1",
                            &[&self.identity.owner],
                        )
                        .await
                    else {
                        return false;
                    };
                    self.state
                        .send(self.id, &json!({"profileVersion":row.get::<_, i32>(0)}));
                }
                return true;
            }
            Event::Demoted(_) | Event::Reconnect | Event::Observe | Event::Seat(_) => {
                unreachable!()
            }
        };
        let Some(expiry) = self.deadline(&db).await else {
            return false;
        };
        self.expiry = expiry;
        let Ok(mut output) = output else {
            return false;
        };
        drop(db);
        if lobby {
            // A peer joining or leaving can affect another player's visible
            // seats. Do not emit unchanged directories for unrelated peers,
            // and do not retain a copy of every player's directory.
            static HASHER: LazyLock<RandomState> = LazyLock::new(RandomState::new);
            let hash = HASHER.hash_one(output.as_ref());
            if self.lobby_hash.replace(hash) != Some(hash) {
                if first {
                    self.state.send(self.id, &json!({"lobby": output.as_ref()}));
                } else {
                    // Guests receive only personal game updates. The empty
                    // room directory is part of the hello, never a live feed.
                    if self.identity.user.is_none() {
                        output.to_mut().as_object_mut().unwrap().remove("rooms");
                    }
                    self.state.send(self.id, output.as_ref());
                }
            }
            if let Some(message) = change.as_ref() {
                self.seated(message);
            }
            if !self.refresh_rooms().await {
                return false;
            }
            return match change {
                Some(message) => self.viewers(&message, member.as_deref()).await,
                None => true,
            };
        }
        if let Event::Board(snapshot) = &event {
            self.deliver(snapshot.board(), &output);
        } else {
            self.state.send(self.id, output.as_ref());
        }
        true
    }

    fn deliver(&mut self, board: &Board, output: &Value) {
        self.timers.schedule(&self.identity.owner, board);
        // Each owner's tabs use seat snapshots to refresh their game
        // lists. A background game cannot replace the active board's
        // pointer grants, revision or spectator perspective.
        if let Some(subscription) = &self.following {
            if subscription["match"] == board.id {
                return;
            }
        } else if self.watching.as_ref().is_none_or(|id| *id == board.id) {
            // Equal revisions can carry new chat, sharing status or timing choices.
            if self.watching.is_some() && board.revision < self.revision {
                return;
            }
            self.board(board);
        }
        #[cfg(feature = "native-metrics")]
        self.sent(board);
        self.state.send(self.id, output);
    }

    // A successful receipt releases the client's controls. Deliver through
    // this publication's last board first, including earlier notifications
    // in FIFO order. Equal revisions may carry different private choices.
    async fn through_board(
        &mut self,
        notifications: &mut mpsc::Receiver<Event>,
        last: &Arc<Addressed>,
    ) -> bool {
        for _ in 0..notifications.len() {
            let Ok(event) = notifications.try_recv() else {
                break;
            };
            let done = matches!(&event, Event::Board(board) if Arc::ptr_eq(board, last));
            if !self.event(event, false).await {
                return self.reconnect();
            }
            if done {
                return true;
            }
            if !self.subscriptions(false).await {
                return false;
            }
        }
        // A full queue requires resynchronization. Never wait for a
        // notification that failed to enqueue or acknowledge a lost board.
        self.reconnect()
    }

    async fn command(
        &mut self,
        request: super::Frame,
        notifications: &mut mpsc::Receiver<Event>,
    ) -> bool {
        #[cfg(feature = "native-metrics")]
        let mut timing = request.queued.map(super::metrics::Queued::dequeue);
        let data = request.payload;
        // Admission only bypasses the game queue timer for one-way error
        // envelopes on an instrumented socket.
        #[cfg(feature = "native-metrics")]
        if timing.is_none()
            && let Some(metrics) = &self.state.telemetry
        {
            self.replies.report(metrics, &data, &self.identity.owner);
            return true;
        }
        let Ok(frame) = serde_json::from_slice::<Value>(&data) else {
            return false;
        };
        let Some(id) = commands::identifier(&frame["id"]) else {
            return false;
        };
        let op = frame["op"].as_str().unwrap_or_default();
        let opening = matches!(op, "spectate" | "adminSpectate");
        if opening {
            registry::opening(self.id, commands::identifier(&frame["match"]));
        }
        if op == "inspect" {
            registry::inspecting(self.id, true);
        }
        let dispatch = commands::dispatch(&self.state, self.client(), id, op, &frame, &data);
        #[cfg(feature = "native-metrics")]
        let dispatch = super::metrics::observe::operation(
            self.state.telemetry.as_ref(),
            timing.as_mut(),
            Box::pin(dispatch),
        );
        let result = dispatch.await;
        #[cfg(feature = "native-metrics")]
        if let Some(t) = &mut timing {
            if op == "solo" {
                t.solo(&frame);
            }
            if op == commands::DECODE_FAILURE {
                if let Some(game) = result
                    .as_ref()
                    .ok()
                    .and_then(|_| self.deliveries.rejected(&frame))
                {
                    t.board_rejected(&self.identity.owner, game, &frame);
                    self.replies.served(game);
                    self.replies.remember(id, t);
                } else {
                    t.dispatched("invalid", result.as_ref().err(), false);
                }
            } else {
                t.dispatched(
                    op,
                    result.as_ref().err(),
                    self.disconnected.load(Ordering::Acquire),
                );
                t.identify(&self.identity.owner, self.watching.as_deref(), &frame);
                self.replies.remember(id, t);
            }
            t.correlate_failure(&self.connection);
        }
        if op == "inspect" && result.is_err() {
            registry::inspecting(self.id, self.preview.is_some());
        }
        if opening && result.is_err() {
            registry::opening(self.id, None);
        }
        let mut update = match result {
            Err(commands::Error::Internal) => {
                #[cfg(feature = "native-metrics")]
                let _reply = timing.as_mut().map(|t| t.phase("ws.reply"));
                self.state.send(
                    self.id,
                    &json!({"id":id,"error":commands::Error::INTERNAL_MESSAGE}),
                );
                return true;
            }
            Ok(update) => update,
            Err(commands::Error::Unavailable) => return self.reconnect(),
            Err(commands::Error::Expired) => {
                self.revoked();
                return false;
            }
            Err(commands::Error::Message(error)) => {
                // A different tab or a missed update can leave a seat behind.
                // Refresh via the authorized watch path, never retry the action.
                if error == super::matches::STALE
                    && let Some(game) = frame["match"].as_str()
                    && self.watching.as_deref() == Some(game)
                    && !self.refresh_seat(game, None, true).await
                {
                    return false;
                }
                if error == "Admin access required."
                    || (matches!(error.as_str(), "Table unavailable" | "Choose a difficulty")
                        && self.lost_neural_access().await)
                {
                    self.neural_advertised = false;
                    if self.following.as_ref().is_some_and(|s| s["admin"] == true) {
                        self.follow(None);
                    }
                    self.state.send(self.id, &json!({"role":"player"}));
                }
                #[cfg(feature = "native-metrics")]
                let _reply = timing.as_mut().map(|t| t.phase("ws.reply"));
                self.state.send(self.id, &json!({"id":id,"error":error}));
                return true;
            }
        };
        #[cfg(feature = "native-metrics")]
        if let Some(metrics) = &self.state.telemetry
            && matches!(op, "watch" | "spectate" | "adminSpectate")
        {
            let mut events = Vec::new();
            self.state.sockets.trace_board(self.id, |t| {
                events = t.watch(update.board.as_ref(), op != "watch")
            });
            metrics.socket_events(events);
        }
        match op {
            commands::DECODE_FAILURE => {
                self.state.send(
                    self.id,
                    &Response {
                        id,
                        value: &Value::Null,
                    },
                );
                return true;
            }
            "playSpeed" => registry::set_speed(self.id, Speed::read(&frame)),
            "inspect" if frame["watch"] == true => {
                self.preview = update.preview.take();
                registry::inspecting(self.id, self.preview.is_some());
            }
            "inspect"
                if frame["watch"] == false && frame["room"].as_str() == self.preview.as_deref() =>
            {
                self.preview = None;
                registry::inspecting(self.id, false);
            }
            "followSpectators" if frame["watch"] == true => {
                self.waiting_room(update.value.take(), update.waiting.take())
            }
            "followSpectators" if frame["room"].as_str() == self.client().waiting => {
                self.waiting = None
            }
            "watch" => {
                self.follow(None);
                self.watching = frame["match"].as_str().map(String::from);
                // A finished, imported TS recording has no live board grant.
                self.revision = 0;
                if let Some(board) = &update.board {
                    self.board(board);
                    self.timers.schedule(&self.identity.owner, board);
                }
            }
            "adminSpectate" | "spectate" => {
                let Some(board) = update.board.as_ref().filter(|b| frame["match"] == b.id) else {
                    return false;
                };
                self.watching = None;
                self.follow(Some(&frame));
                self.board(board);
            }
            "unfollow"
                if self
                    .following
                    .as_ref()
                    .is_some_and(|p| p["match"] == frame["match"]) =>
            {
                self.follow(None)
            }
            "followLobby" => {
                self.in_lobby = frame["watch"] == true;
                registry::chat(self.id, self.in_lobby);
            }
            _ => {}
        }
        if opening {
            registry::opening(self.id, None);
        }
        let (value, sender_board) = {
            #[cfg(feature = "native-metrics")]
            let _publish = timing.as_mut().map(|t| t.phase("ws.publish"));
            registry::deliver(&self.state, update, &self.identity.owner, self.id, op).await
        };
        #[cfg(feature = "native-metrics")]
        if let Some(last) = &sender_board
            && timing.as_ref().is_some_and(|t| t.committed())
            && let Some(metrics) = &self.state.telemetry
        {
            metrics.expect_board(&self.state.sockets, self.id, last.board(), op);
        }
        if let Some(last) = sender_board
            && !self.through_board(notifications, &last).await
        {
            return false;
        }
        // The client reads its personalized transcript as soon as either
        // request resolves. Other tabs are notified through their own queues.
        if self.in_lobby
            && matches!(op, "followLobby" | "lobbyChat")
            && !self.event(Event::Chat, false).await
        {
            return false;
        }
        if !self.subscriptions(false).await {
            #[cfg(feature = "native-metrics")]
            if let Some(t) = &mut timing {
                t.delivery_failed();
                t.identify(&self.identity.owner, self.watching.as_deref(), &frame);
                t.correlate_failure(&self.connection);
            }
            return false;
        }
        #[cfg(feature = "native-metrics")]
        if self.disconnected.load(Ordering::Acquire)
            && let Some(t) = &mut timing
        {
            t.delivery_failed();
            t.identify(&self.identity.owner, self.watching.as_deref(), &frame);
            t.correlate_failure(&self.connection);
        }
        #[cfg(feature = "native-metrics")]
        let _reply = timing.as_mut().map(|t| t.phase("ws.reply"));
        #[cfg(feature = "native-metrics")]
        if op == "watch" || opening {
            self.deliveries.watch_reply(&value);
            if let Some(game) = value["brief"]["id"].as_str() {
                self.replies.served(game);
            }
        } else if matches!(op, "history" | "replay" | "linkedReplay" | "adminReplay")
            && let Some(game) = frame["match"].as_str()
        {
            // Only successful reads that authorize the exact requested game.
            self.replies.served(game);
        }
        self.state.send(self.id, &Response { id, value: &value });
        true
    }

    async fn opponent(&mut self, id: String, revision: i32) -> bool {
        #[cfg(feature = "native-metrics")]
        let _busy =
            super::metrics::Job::start(self.state.telemetry.as_ref(), super::metrics::Work::Bot);
        let job = commands::opponent(&self.state, self.client(), &id, revision);
        #[cfg(feature = "native-metrics")]
        let job =
            super::metrics::observe::operation(self.state.telemetry.as_ref(), None, Box::pin(job));
        match job.await {
            Ok(Some(update)) => {
                registry::deliver(&self.state, update, &self.identity.owner, self.id, "bot").await;
            }
            Ok(None) => {} // A competing tab or replica already advanced it.
            Err(commands::Error::Unavailable) => return self.reconnect(),
            Err(commands::Error::Expired) => {
                self.revoked();
                return false;
            }
            Err(commands::Error::Message(_) | commands::Error::Internal) => {
                // Never disclose a private AI error or pause a newer offer.
                // Reopening the board schedules a fresh authorized retry.
                let request = json!({"match":id});
                if let Ok(mut board) =
                    commands::read_snapshot(&self.state, &self.client(), "watch", &request).await
                    && let Some(meta) = board.board.as_mut()
                    && meta.id == id
                    && meta.revision == revision
                {
                    meta.opponent = None;
                    board.value["botError"] = "Opponent paused. Retry the decision.".into();
                    self.deliver(meta, &json!({"snapshot":board.value}));
                }
            }
        }
        true
    }

    async fn listen(
        &mut self,
        rx: &mut mpsc::UnboundedReceiver<super::Frame>,
        mut notifications: mpsc::Receiver<Event>,
    ) {
        if !self.event(Event::Lobby, true).await {
            return;
        }
        while !self.disconnected.load(Ordering::Acquire) {
            tokio::select! {
                command = rx.recv() => {
                    let Some(data) = command else {return};
                    let keep = self.command(data, &mut notifications).await;
                    if !keep { self.state.close(self.id,1008,"Invalid request"); }
                    self.state.sockets.complete(self.id,false);
                    if !keep { return; }
                }
                Some(event) = notifications.recv() => {
                    if !self.event(event,false).await || !self.subscriptions(false).await {return;}
                }
                (id,revision) = self.timers.next() => {
                    if !self.opponent(id,revision).await {return;}
                }
                _ = tokio::time::sleep_until(self.expiry) => {
                    let Ok(db) = self.state.games.acquire().await else {return};
                    let Some(expiry)=self.deadline(&db).await else { return;
                    };
                    self.expiry=expiry;
                }
            }
        }
    }
}

pub(super) async fn serve(
    state: Arc<State>,
    id: u32,
    request: Request,
    mut rx: mpsc::UnboundedReceiver<super::Frame>,
    disconnected: Arc<AtomicBool>,
) {
    let Some(data) = rx.recv().await else { return };
    #[cfg(feature = "native-metrics")]
    let timing = data.queued.map(super::metrics::Queued::dequeue);
    let peer = Peer::hello(state.clone(), id, request, data.payload, disconnected).await;
    if let Err(reason) = &peer {
        reason.close(&state, id);
    }
    #[cfg(feature = "native-metrics")]
    if let Some(mut t) = timing {
        t.hello(peer.as_ref().err().copied());
    }
    state.sockets.complete(id, peer.is_ok());
    if let Ok(mut peer) = peer {
        let lease = state
            .cluster
            .as_ref()
            .filter(|_| peer.identity.user.is_some());
        let joined = match lease {
            None => true,
            Some(cluster) => cluster
                .presence(&peer.identity.owner, true)
                .await
                .unwrap_or(false),
        };
        if joined {
            let notifications = registry::connect(&state, id, &peer.identity, peer.initial_speed);
            // Pin the listener once per socket. Its command and notification
            // futures include board projections. Keep those out of the
            // enclosing presence scopes on the worker stack.
            let listener = Box::pin(peer.listen(&mut rx, notifications));
            state.audience.project(listener).await;
            peer.subscriptions(true).await;
            if let Some(cluster) = lease {
                let _ = cluster.presence(&peer.identity.owner, false).await;
            }
            registry::disconnect(&state, id);
        }
        if !rx.is_closed() {
            state.close(id, 1013, "Please reconnect.");
        }
    }
    rx.close();
    while rx.recv().await.is_some() {
        state.sockets.complete(id, false);
    }
}
