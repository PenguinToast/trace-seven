//! Recipient directory. Keep each critical section synchronous and bounded.
//! Notifications carry an intended owner or a refresh hint. No client
//! command can select a destination for board or account data.
use super::{
    Identity, State, Update, audience,
    cluster::Change,
    delivery::{Board, Notice, Snapshot},
    opponent::Speed,
    pointers::Grant,
};
use bytes::Bytes;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
};
use tokio::sync::mpsc;
use tokio::time::Instant;

pub(super) enum Event {
    Lobby,
    Audience(Arc<audience::Event>),
    Chat,
    Observe,
    Seat(Arc<str>),
    Account { profile: bool },
    Board(Arc<Snapshot>),
}

struct Recipient {
    owner: String,
    speed: Speed,
    speed_at: Instant,
    member: bool,
    tx: mpsc::Sender<Event>,
    grant: Grant,
    portraits: Option<super::portraits::Seats>,
    following: Option<String>,
    opening: Option<String>,
    chat: bool,
    lobby_pending: bool,
}

static PEERS: LazyLock<Mutex<HashMap<u32, Recipient>>> = LazyLock::new(Mutex::default);
pub(super) fn set_speed(id: u32, speed: Speed) {
    if let Some(p) = PEERS.lock().unwrap().get_mut(&id) {
        p.speed = speed;
        p.speed_at = Instant::now();
    }
}

pub(super) fn speed(owner: &str) -> Speed {
    PEERS
        .lock()
        .unwrap()
        .values()
        .filter(|p| p.owner == owner)
        .max_by_key(|p| p.speed_at)
        .map(|p| p.speed)
        .unwrap_or_default()
}
pub(super) fn online(owner: &str) -> bool {
    PEERS
        .lock()
        .unwrap()
        .values()
        .any(|peer| peer.member && peer.owner == owner)
}

// Full queues are resynchronized by reconnecting. Never wait for a slow
// recipient while committing or delivering another player's requests.
fn notify(state: &State, select: impl Fn(u32, &mut Recipient) -> Option<Event>) {
    for (&id, recipient) in PEERS.lock().unwrap().iter_mut() {
        let Some(event) = select(id, recipient) else {
            continue;
        };
        // A queued refresh loads the latest committed directory, so a
        // second notification needs no extra read until that load starts.
        if matches!(event, Event::Lobby) && std::mem::replace(&mut recipient.lobby_pending, true) {
            continue;
        }
        if recipient.tx.try_send(event).is_err() {
            state.close(id, 1013, "Please reconnect.");
        }
    }
}

pub(super) fn pointer(state: &State, id: u32, payload: &[u8]) {
    let Ok(frame) = serde_json::from_slice::<Value>(payload) else {
        return;
    };
    let mut peers = PEERS.lock().unwrap();
    let Some(sender) = peers.get_mut(&id).filter(|p| p.member) else {
        return;
    };
    if let Some(board) = frame.get("pointerWatch") {
        sender.grant.watch(board);
        return;
    }
    let Some(pointer) = sender.grant.project(&frame["pointer"]) else {
        return;
    };
    if !state.pointers.lock().unwrap().take(&sender.owner, 1) {
        return;
    }
    let owner = sender.owner.clone();
    let data = Bytes::from(serde_json::to_vec(&json!({"pointer":pointer})).unwrap());
    for (&recipient, other) in peers.iter() {
        if other.member && other.owner != owner && other.grant.receives(&pointer) {
            state.sockets.send(recipient, data.clone(), true);
        }
    }
}

pub(super) fn refresh(state: &State) {
    notify(state, |_, p| p.member.then_some(Event::Lobby));
}

pub(super) fn audience(state: &State, event: audience::Event) {
    let message = Arc::new(event);
    notify(state, |_, p| {
        p.member.then(|| Event::Audience(message.clone()))
    });
}

pub(super) fn account(state: &State, owner: &str, profile: bool) {
    notify(state, |_, p| {
        (p.owner == owner).then(|| {
            if !profile {
                p.grant.revoke();
            }
            Event::Account { profile }
        })
    });
}

pub(super) fn remote(state: &State, change: Change) {
    if let Some(owner) = &change.portrait_owner {
        state.portraits.invalidate(owner);
        notify(state, |_, peer| {
            let seats = peer.portraits.as_ref()?;
            seats.includes(owner).then(|| peer.reload(seats))
        });
    }
    if change.rooms {
        refresh(state);
    }
    if change.lobby_chat {
        notify(state, |_, p| p.chat.then_some(Event::Chat));
    }
    // Expiry invalidates observers and pointers, but never asks a seat
    // to fetch an expired board. An expiry hint carries no owner IDs.
    let Some(game) = change.game.as_deref().or(change.expired_game.as_deref()) else {
        return;
    };
    let key: Arc<str> = game.into();
    notify(state, |_, p| {
        if change.private_to.is_none() {
            p.grant.invalidate_game(game);
            if p.following.as_deref() == Some(game) || p.opening.as_deref() == Some(game) {
                return Some(Event::Observe);
            }
        }
        change
            .seats
            .contains(&p.owner)
            .then(|| Event::Seat(key.clone()))
    });
}

pub(super) fn deliver(state: &State, update: Update, owner: &str, sender: u32, op: &str) -> Value {
    let refresh_lobby = update.refresh_lobby && update.seating.is_none();
    if state.cluster.is_none()
        && let Some(event) = update.seating
    {
        audience::apply(state, 0, event);
    }
    // Only a change to the displayed activity minute may trail the board.
    // Finishes, reopens and viewing changes update the directory first,
    // in each recipient's FIFO. Solo results affect only their own tabs.
    let mut activity = false;
    if refresh_lobby {
        let board = update
            .notifications
            .first()
            .and_then(|notice| match notice {
                Notice::Seat { snapshot, .. } => Some(&snapshot.board),
                Notice::LobbyChat => None,
            });
        activity = matches!(op, "move" | "chat") && board.is_some_and(|b| !b.finished && b.room);
        if !activity {
            let solo = board.is_some_and(|b| !b.room);
            notify(state, |_, p| {
                (p.owner == owner || (p.member && !solo)).then_some(Event::Lobby)
            });
        }
    }
    // A match update contains both seats' private frames. Only the ID
    // crosses into a spectator subscription. Resolve its grants afresh,
    // even for same-revision chat and revoked links.
    let mut notified = std::collections::HashSet::new();
    for notice in update.notifications {
        let Notice::Seat {
            owner: target,
            snapshot,
        } = notice
        else {
            // The sender reads its own transcript before acknowledging the post.
            notify(state, |id, p| {
                (id != sender && p.chat).then_some(Event::Chat)
            });
            continue;
        };
        let game = snapshot.board.id.as_str();
        if !update.private && notified.insert(game.to_owned()) {
            notify(state, |_, p| {
                (p.following.as_deref() == Some(game) || p.opening.as_deref() == Some(game)).then(
                    || {
                        p.grant.revoke();
                        Event::Observe
                    },
                )
            });
        }
        let snapshot = Arc::new(snapshot);
        notify(state, |_, p| {
            p.grant.invalidate(&snapshot.board);
            (p.owner == target).then(|| Event::Board(snapshot.clone()))
        });
    }
    if activity {
        refresh(state);
    }
    update.value
}

impl Recipient {
    fn reload(&self, seats: &super::portraits::Seats) -> Event {
        if self.following.is_some() {
            Event::Observe
        } else {
            Event::Seat(seats.game.clone())
        }
    }
}

pub(super) fn board(state: &State, id: u32, snapshot: &Board) {
    if let Some(peer) = PEERS.lock().unwrap().get_mut(&id) {
        peer.grant.authorize(snapshot);
        peer.portraits.clone_from(&snapshot.portraits);
        // Invalidation between the artwork read and subscribing cannot
        // leave a newly opened board displaying an obsolete portrait.
        if let Some(seats) = &peer.portraits
            && state.portraits.changed(seats)
            && peer.tx.try_send(peer.reload(seats)).is_err()
        {
            state.close(id, 1013, "Please reconnect.");
        }
    }
}
pub(super) fn follow(id: u32, game: Option<&str>) {
    if let Some(peer) = PEERS.lock().unwrap().get_mut(&id) {
        peer.following = game.map(String::from);
        peer.portraits = None;
        peer.grant.revoke();
    }
}
// Subscribe before the repeatable-read snapshot is acquired. A commit
// between reading it and installing the checked grant schedules a recheck.
pub(super) fn opening(id: u32, game: Option<&str>) {
    if let Some(peer) = PEERS.lock().unwrap().get_mut(&id) {
        peer.opening = game.map(String::from);
    }
}
pub(super) fn chat(id: u32, watch: bool) {
    if let Some(peer) = PEERS.lock().unwrap().get_mut(&id) {
        peer.chat = peer.member && watch;
    }
}
pub(super) fn start_refresh(id: u32) {
    if let Some(peer) = PEERS.lock().unwrap().get_mut(&id) {
        peer.lobby_pending = false;
    }
}
pub(super) fn connect(
    state: &State,
    id: u32,
    identity: &Identity,
    speed: Speed,
) -> mpsc::Receiver<Event> {
    let (tx, notifications) = mpsc::channel(32);
    let member = identity.user.is_some();
    let first = member && !online(&identity.owner);
    PEERS.lock().unwrap().insert(
        id,
        Recipient {
            owner: identity.owner.clone(),
            speed,
            speed_at: Instant::now(),
            member,
            tx,
            grant: Grant::default(),
            portraits: None,
            following: None,
            opening: None,
            chat: false,
            lobby_pending: false,
        },
    );
    if first {
        notify(state, |_, p| {
            (p.member && p.owner != identity.owner).then_some(Event::Lobby)
        });
    }
    notifications
}
pub(super) fn disconnect(state: &State, id: u32) {
    let removed = PEERS.lock().unwrap().remove(&id);
    if let Some(peer) = removed
        && peer.member
        && !online(&peer.owner)
    {
        refresh(state);
    }
}
