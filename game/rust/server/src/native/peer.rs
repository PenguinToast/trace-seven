//! A single socket consumes commands and refreshes in order. Only verified
//! snapshots and subscriptions can authorize a subsequent delivery.
use super::{
    Identity, Request, State, account, audience, commands,
    opponent::{Speed, Timers},
    registry::{self, Event},
    rooms,
};
use bytes::Bytes;
use serde_json::{Value, json};
use std::{
    hash::{BuildHasher, RandomState},
    sync::{
        Arc, LazyLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::sync::mpsc;
mod viewers;

struct Peer {
    state: Arc<State>,
    id: u32,
    identity: Identity,
    connection: String,
    initial_speed: Speed,
    timers: Timers,
    network: String,
    in_lobby: bool,
    lobby_hash: Option<u64>,
    watching: Option<String>,
    following: Option<Value>,
    waiting: Option<Value>,
    waiting_table: Option<audience::Table>,
    subscribed: Vec<audience::Table>,
    preview: Option<String>,
    revision: u64,
    expiry: tokio::time::Instant,
    disconnected: Arc<AtomicBool>,
}

// Serialize large state replies directly from borrowed command output.
#[derive(serde::Serialize)]
struct Response<'a> {
    id: &'a str,
    value: &'a Value,
}

fn auth_error(state: &State, id: u32, error: &str) {
    if error == "Invalid guest" {
        state.close(id, 1008, error);
    } else {
        let auth = if error == "Sign in to recover this seat." {
            "claimed"
        } else {
            "changed"
        };
        state.send(id, &json!({"auth":auth,"error":error}));
        state.close(id, 4001, "Session changed");
    }
}

impl Peer {
    async fn hello(
        state: Arc<State>,
        id: u32,
        request: Request,
        data: Bytes,
        disconnected: Arc<AtomicBool>,
    ) -> Option<Self> {
        let Ok(frame) = serde_json::from_slice::<Value>(&data) else {
            state.close(id, 1008, "Invalid request");
            return None;
        };
        if frame["op"] != "hello" || frame["protocol"].as_f64() != Some(1.) {
            state.close(id, 1008, "Invalid request");
            return None;
        }
        let Ok(db) = state.games.acquire().await else {
            state.close(id, 1013, "Please reconnect.");
            return None;
        };
        let identity = match account::hello(&db, &request, &frame).await {
            Ok(identity) => identity,
            Err(message) => {
                auth_error(&state, id, message);
                return None;
            }
        };
        if state.public && !state.refreshes.lock().unwrap().take(&identity.owner, 1) {
            state.close(id, 1013, "Reconnecting too quickly");
            return None;
        }
        let mut greeting = state.hello.clone();
        if identity.user.is_some()
            && matches!(
                db.query_opt(
                    "SELECT 1 FROM admin_accounts WHERE owner=$1",
                    &[&identity.owner]
                )
                .await,
                Ok(Some(_))
            )
        {
            greeting["role"] = json!("admin");
        }
        drop(db);
        let Ok(connection) = super::receipts::connection_id(&identity) else {
            state.close(id, 1013, "Please reconnect.");
            return None;
        };
        greeting["connectionId"] = json!(connection);
        state.send(id, &greeting);
        Some(Self {
            state,
            id,
            identity,
            connection,
            initial_speed: Speed::read(&frame),
            timers: Timers::default(),
            network: request.client.network,
            in_lobby: false,
            lobby_hash: None,
            watching: None,
            following: None,
            waiting: None,
            waiting_table: None,
            subscribed: Vec::new(),
            preview: None,
            revision: 0,
            expiry: tokio::time::Instant::now(),
            disconnected,
        })
    }

    fn revoked(&self) {
        if self.identity.user.is_some() && tokio::time::Instant::now() >= self.expiry {
            self.state.close(self.id, 4001, "Session expired");
        } else {
            self.state.close(self.id, 4001, "Session changed");
        }
    }

    async fn deadline(
        db: &tokio_postgres::Client,
        identity: &Identity,
    ) -> Option<tokio::time::Instant> {
        let interval = Duration::from_secs(30);
        let next = if identity.session.is_some() {
            account::lifetime(db, identity).await?.min(interval)
        } else if account::valid(db, identity).await {
            interval
        } else {
            return None;
        };
        Some(tokio::time::Instant::now() + next)
    }

    fn board(&mut self, snapshot: &Value) {
        self.revision = snapshot["brief"]["revision"].as_u64().unwrap_or_default();
        registry::board(self.id, snapshot);
    }

    fn client(&self) -> commands::Client<'_> {
        commands::Client {
            hello: &self.state.hello,
            identity: &self.identity,
            network: &self.network,
            connection: &self.connection,
            disconnected: &self.disconnected,
            in_lobby: self.in_lobby,
            following: self.following.as_ref(),
            waiting: self.waiting.as_ref().and_then(|feed| feed["id"].as_str()),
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
        registry::follow(self.id, frame.and_then(|p| p["match"].as_str()));
    }

    async fn observe(&mut self) -> bool {
        let Some(frame) = &self.following else {
            return true;
        };
        let admin = frame["admin"] == true;
        let op = if admin { "adminUpdate" } else { "spectate" };
        match commands::read_snapshot(&self.state, &self.client(), op, frame).await {
            Ok(update) if admin => {
                if let Some(revision) = update.value["brief"]["revision"]
                    .as_u64()
                    .filter(|r| *r > self.revision)
                {
                    self.revision = revision;
                    self.state
                        .send(self.id, &json!({"adminBoard":update.value}));
                }
                true
            }
            Ok(update) => {
                if stale(&update.value, self.revision) {
                    return true;
                }
                self.board(&update.value);
                self.state.send(self.id, &json!({"snapshot":update.value}));
                true
            }
            Err(commands::Error::Expired) => {
                self.revoked();
                false
            }
            Err(commands::Error::Message(message)) if admin => {
                if message == "Admin access required." {
                    self.state.send(self.id, &json!({"role":"player"}));
                }
                self.follow(None);
                true
            }
            Err(commands::Error::Message(_)) => {
                self.state
                    .send(self.id, &json!({"viewingClosed":frame["match"]}));
                self.follow(None);
                true
            }
        }
    }

    fn waiting_room(&mut self, feed: Value, table: Option<audience::Table>) {
        self.state.send(self.id, &json!({"spectatorRoom":feed}));
        self.waiting_table = table;
        self.waiting = (feed["closed"] != true && feed["match"].is_null()).then_some(feed);
    }

    async fn refresh_rooms(&mut self) -> bool {
        if let Some(previous) = &self.waiting {
            let request = json!({"room":previous["id"],"watch":true});
            match commands::read_snapshot(&self.state, &self.client(), "followSpectators", &request)
                .await
            {
                Ok(update) if update.value != *previous => {
                    self.waiting_room(update.value, update.waiting)
                }
                Ok(_) => {}
                Err(commands::Error::Expired) => {
                    self.revoked();
                    return false;
                }
                Err(commands::Error::Message(_)) => return false,
            }
        }
        if let Some(room) = self.preview.clone() {
            let request = json!({"room":room});
            let result =
                commands::read_snapshot(&self.state, &self.client(), "inspect", &request).await;
            let value = match result {
                Ok(update) => update.value,
                Err(commands::Error::Expired) => {
                    self.revoked();
                    return false;
                }
                Err(commands::Error::Message(_)) => Value::Null,
            };
            self.state
                .send(self.id, &json!({"roomPreview":{"id":room,"value":value}}));
            if value.is_null() || !value["match"].is_null() || !value["side"].is_null() {
                self.preview = None;
            }
        }
        true
    }

    async fn refresh_seat(&mut self, game: &str, event: Option<&audience::Event>) -> bool {
        // Routing hints are not authority. The ordinary watch path checks
        // identity before and after the transaction, the actual seat and
        // playback eligibility, then projects only that owner's board.
        let request = json!({"match":game});
        match commands::read_snapshot(&self.state, &self.client(), "watch", &request).await {
            Ok(update) => {
                self.deliver(&json!({"snapshot":update.value}));
                if let Some(e) = event {
                    self.state.send(self.id, &e.message(game));
                }
                true
            }
            Err(commands::Error::Expired) => {
                self.revoked();
                false
            }
            // An old routing address may no longer own the seat.
            Err(commands::Error::Message(_)) => true,
        }
    }

    async fn event(&mut self, event: Event, first: bool) -> bool {
        let change = if let Event::Audience(message) = &event {
            Some(message.clone())
        } else {
            None
        };
        let lobby = matches!(event, Event::Lobby | Event::Audience(_));
        if lobby && !first && change.is_none() {
            registry::start_refresh(self.id);
        }
        if let Event::Observe = event {
            return self.observe().await;
        }
        if let Event::Seat(game) = event {
            return self.refresh_seat(&game, None).await;
        }
        if let Event::Chat = event
            && !self.in_lobby
        {
            return true;
        }
        let Ok(db) = self.state.games.acquire().await else {
            return false;
        };
        let output = match event {
            Event::Lobby | Event::Audience(_) => {
                rooms::lobby(&*db, &self.identity, &self.state.public_origins)
                    .await
                    .map(Arc::new)
            }
            Event::Chat => rooms::chat(&*db, &self.identity.owner)
                .await
                .map(|chat| Arc::new(json!({"lobbyChat":chat}))),
            Event::Message(value) => Ok(value),
            Event::Account { profile } => {
                let Some(expiry) = Self::deadline(&db, &self.identity).await else {
                    self.revoked();
                    return false;
                };
                self.expiry = expiry;
                if profile && self.identity.user.is_some() {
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
            Event::Observe | Event::Seat(_) => unreachable!(),
        };
        let Some(expiry) = Self::deadline(&db, &self.identity).await else {
            self.revoked();
            return false;
        };
        self.expiry = expiry;
        let Ok(output) = output else {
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
                Some(message) => self.viewers(&message, &output).await,
                None => true,
            };
        }
        self.deliver(output.as_ref());
        true
    }

    fn deliver(&mut self, output: &Value) {
        if let Some(snapshot) = output.get("snapshot") {
            self.timers.schedule(&self.identity.owner, snapshot);
            // Each owner's tabs use seat snapshots to refresh their game
            // lists. A background game cannot replace the active board's
            // pointer grants, revision or spectator perspective.
            let brief = &snapshot["brief"];
            if let Some(subscription) = &self.following {
                if subscription["match"] == brief["id"] {
                    return;
                }
            } else if self.watching.as_ref().is_none_or(|id| brief["id"] == *id) {
                if self.watching.is_some() && stale(snapshot, self.revision) {
                    return;
                }
                self.board(snapshot);
            }
        }
        self.state.send(self.id, output);
    }

    async fn command(&mut self, data: Bytes) -> bool {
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
        let result = commands::dispatch(&self.state, self.client(), id, op, &frame, &data).await;
        if opening && result.is_err() {
            registry::opening(self.id, None);
        }
        let mut update = match result {
            Ok(update) => update,
            Err(commands::Error::Expired) => {
                self.revoked();
                return false;
            }
            Err(commands::Error::Message(error)) => {
                if error == "Admin access required." {
                    if self.following.as_ref().is_some_and(|s| s["admin"] == true) {
                        self.follow(None);
                    }
                    self.state.send(self.id, &json!({"role":"player"}));
                }
                self.state.send(self.id, &json!({"id":id,"error":error}));
                return true;
            }
        };
        match op {
            "playSpeed" => registry::set_speed(self.id, Speed::read(&frame)),
            "inspect" if frame["watch"] == true => {
                self.preview = frame["room"]
                    .as_str()
                    .filter(|_| update.value["match"].is_null() && update.value["side"].is_null())
                    .map(String::from);
            }
            "inspect"
                if frame["watch"] == false && frame["room"].as_str() == self.preview.as_deref() =>
            {
                self.preview = None
            }
            "followSpectators" if frame["watch"] == true => {
                self.waiting_room(update.value.take(), update.waiting.take())
            }
            "followSpectators" if frame["room"].as_str() == self.client().waiting => {
                self.waiting_table = None;
                self.waiting = None
            }
            "watch" => {
                self.follow(None);
                self.watching = frame["match"].as_str().map(String::from);
                self.board(&update.value);
                self.timers.schedule(&self.identity.owner, &update.value);
            }
            "adminSpectate" => {
                self.watching = None;
                self.follow(Some(&frame));
                // Admin boards never grant pointer or seat capabilities.
                self.revision = update.value["brief"]["revision"]
                    .as_u64()
                    .unwrap_or_default();
            }
            "spectate" => {
                self.watching = None;
                self.follow(Some(&frame));
                self.board(&update.value);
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
        let value = registry::deliver(&self.state, update, &self.identity.owner, self.id, op);
        // The client reads its personalized transcript as soon as either
        // request resolves. Other tabs are notified through their own queues.
        if self.in_lobby
            && matches!(op, "followLobby" | "lobbyChat")
            && !self.event(Event::Chat, false).await
        {
            return false;
        }
        if !self.subscriptions(false).await {
            return false;
        }
        self.state.send(self.id, &Response { id, value: &value });
        true
    }

    async fn opponent(&mut self, id: String, revision: i32) -> bool {
        match commands::opponent(&self.state, self.client(), &id, revision).await {
            Ok(Some(update)) => {
                registry::deliver(&self.state, update, &self.identity.owner, self.id, "bot");
            }
            Ok(None) => {} // A competing tab or replica already advanced it.
            Err(commands::Error::Expired) => {
                self.revoked();
                return false;
            }
            Err(commands::Error::Message(_)) => {
                // Never disclose a private AI error or pause a newer offer.
                // Reopening the board schedules a fresh authorized retry.
                let request = json!({"match":id});
                if let Ok(mut board) =
                    commands::read_snapshot(&self.state, &self.client(), "watch", &request).await
                    && board.value["brief"]["revision"] == revision
                {
                    board.value["botError"] = "Opponent paused. Retry the decision.".into();
                    self.deliver(&json!({"snapshot":board.value}));
                }
            }
        }
        true
    }

    async fn listen(
        &mut self,
        rx: &mut mpsc::UnboundedReceiver<Bytes>,
        mut notifications: mpsc::Receiver<Event>,
    ) {
        if !self.event(Event::Lobby, true).await {
            return;
        }
        while !self.disconnected.load(Ordering::Acquire) {
            tokio::select! {
                command = rx.recv() => {
                    let Some(data) = command else {return};
                    let keep = self.command(data).await;
                    self.state.sockets.event(24,self.id,Bytes::new());
                    if !keep {self.state.close(self.id,1008,"Invalid request"); return;}
                }
                Some(event) = notifications.recv() => {
                    if !self.event(event,false).await || !self.subscriptions(false).await {return;}
                }
                (id,revision) = self.timers.next() => {
                    if !self.opponent(id,revision).await {return;}
                }
                _ = tokio::time::sleep_until(self.expiry) => {
                    let Ok(db) = self.state.games.acquire().await else {return};
                    let Some(expiry)=Self::deadline(&db,&self.identity).await else {
                        self.revoked(); return;
                    };
                    self.expiry=expiry;
                }
            }
        }
    }
}

// Equal revisions can carry new chat, sharing status or timing choices.
fn stale(snapshot: &Value, revision: u64) -> bool {
    snapshot["brief"]["revision"]
        .as_u64()
        .is_some_and(|r| r < revision)
}

pub(super) async fn serve(
    state: Arc<State>,
    id: u32,
    request: Request,
    mut rx: mpsc::UnboundedReceiver<Bytes>,
    disconnected: Arc<AtomicBool>,
) {
    let Some(data) = rx.recv().await else { return };
    let peer = Peer::hello(state.clone(), id, request, data, disconnected).await;
    state.sockets.event(
        24,
        id,
        if peer.is_some() {
            Bytes::from_static(&[1])
        } else {
            Bytes::new()
        },
    );
    if let Some(mut peer) = peer {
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
            peer.listen(&mut rx, notifications).await;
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
        state.sockets.event(24, id, Bytes::new());
    }
}
