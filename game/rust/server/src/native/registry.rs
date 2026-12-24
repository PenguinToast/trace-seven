//! Recipient directory. Keep each critical section synchronous and bounded.
//! Notifications carry an intended owner or a refresh hint. No client
//! command can select a destination for board or account data.
use super::{
    Identity, State, Update, audience,
    cluster::{Change, PresenceKey, presence_hint},
    delivery::{Addressed, Board, Notice},
    opponent::Speed,
    pointers::Grant,
};
use bytes::Bytes;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, LazyLock, Mutex},
};
use tokio::sync::mpsc;
use tokio::time::Instant;

pub(super) enum Event {
    Lobby,
    Audience(Arc<audience::Event>),
    Chat,
    Observe,
    Reconnect,
    Demoted(Arc<str>),
    Seat(Arc<str>),
    Account { profile: bool },
    Board(Arc<Addressed>),
}

struct Recipient {
    // Each simulated replica owns its own sockets in the test process.
    #[cfg(test)]
    node: std::sync::Weak<super::Sockets>,
    owner: String,
    speed: Speed,
    speed_at: Instant,
    member: bool,
    tx: mpsc::Sender<Event>,
    grant: Grant,
    portraits: Option<super::portraits::Seats>,
    following: Option<String>,
    elevated: bool,
    opening: Option<String>,
    chat: bool,
    lobby_pending: bool,
    // Routing hints only. A refresh always rechecks the room and session.
    directory_seats: HashSet<PresenceKey>,
    inspecting: bool,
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
/// Take one snapshot for the whole directory. Looking every owner up
/// separately would rescan and lock the registry once for each seat.
pub(super) fn present<'a>(owners: &[&'a str]) -> HashSet<&'a str> {
    let peers = PEERS.lock().unwrap();
    let online: HashSet<_> = peers
        .values()
        .filter(|peer| peer.member)
        .map(|peer| peer.owner.as_str())
        .collect();
    owners
        .iter()
        .copied()
        .filter(|o| online.contains(o))
        .chain(["AI"])
        .collect()
}

/// Subscribe before reading presence. A transition before registration
/// will be in the read. A later one can queue a new refresh.
pub(super) fn directory<'a>(id: u32, owners: impl Iterator<Item = &'a str>) {
    let seats = owners.map(presence_hint).collect();
    if let Some(p) = PEERS.lock().unwrap().get_mut(&id) {
        p.directory_seats = seats;
    }
}

/// A private invitation can display more seats than the ordinary lobby.
/// Conservatively refresh an inspection until its watch is withdrawn.
pub(super) fn inspecting(id: u32, enabled: bool) {
    if let Some(p) = PEERS.lock().unwrap().get_mut(&id) {
        p.inspecting = enabled;
    }
}

pub(super) fn presence(state: &State, key: PresenceKey) {
    notify(state, |_, p| {
        (p.member && (p.inspecting || p.directory_seats.contains(&key))).then_some(Event::Lobby)
    });
}

// Full queues are resynchronized by reconnecting. Never wait for a slow
// recipient while committing or delivering another player's requests.
fn notify(state: &State, mut select: impl FnMut(u32, &mut Recipient) -> Option<Event>) {
    for (&id, recipient) in PEERS.lock().unwrap().iter_mut() {
        #[cfg(test)]
        if !std::ptr::eq(recipient.node.as_ptr(), Arc::as_ptr(&state.sockets)) {
            continue;
        }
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

// Stage the fallible role reads before a board reaches any recipient on
// this node. A failed role lookup is not a demotion. Retry it once, then
// resynchronize all affected subscriptions after the command's receipt.
// The observer still opens a fresh authenticated snapshot on delivery.
async fn stage_board(state: &State, game: &str, seated: impl Fn(&str) -> bool) -> bool {
    let observers = PEERS
        .lock()
        .unwrap()
        .values()
        .filter(|p| {
            #[cfg(test)]
            if !std::ptr::eq(p.node.as_ptr(), Arc::as_ptr(&state.sockets)) {
                return false;
            }
            p.elevated && p.following.as_deref() == Some(game)
        })
        .map(|p| p.owner.clone())
        .collect::<Vec<_>>();
    if observers.is_empty() {
        return true;
    }
    for _ in 0..2 {
        if let Ok(db) = state.games.acquire().await
            && let Ok(grants) = db
                .query(
                    "SELECT owner FROM admin_accounts WHERE owner = ANY($1)",
                    &[&observers],
                )
                .await
        {
            // The ordinary observer path rechecks authorized readers against
            // the current session. Drop revoked readers before any refresh.
            notify(state, |_, p| {
                (p.elevated
                    && p.following.as_deref() == Some(game)
                    && observers.contains(&p.owner)
                    && !grants.iter().any(|row| row.get::<_, &str>(0) == p.owner))
                .then(|| {
                    p.elevated = false;
                    p.following = None;
                    p.grant.revoke();
                    Event::Demoted(game.into())
                })
            });
            return true;
        }
    }
    notify(state, |_, p| {
        (seated(&p.owner)
            || p.following.as_deref() == Some(game)
            || p.opening.as_deref() == Some(game))
        .then(|| {
            p.grant.revoke();
            Event::Reconnect
        })
    });
    false
}

pub(super) async fn remote(state: &State, change: Change) {
    if let Some(game) = change.game.as_deref()
        && change.private_to.is_none()
        && !stage_board(state, game, |owner| change.seats.iter().any(|s| s == owner)).await
    {
        return;
    }
    if let Some(owner) = &change.portrait_owner {
        state.portraits.invalidate(owner);
        notify(state, |_, peer| {
            let seats = peer.portraits.as_ref()?;
            seats.includes(owner).then(|| peer.reload(seats))
        });
    }
    if change.lobby_chat {
        notify(state, |_, p| p.chat.then_some(Event::Chat));
    }
    // Expiry invalidates observers and pointers, but never asks a seat
    // to fetch an expired board. An expiry hint carries no owner IDs.
    let Some(game) = change.game.as_deref().or(change.expired_game.as_deref()) else {
        if change.rooms {
            refresh(state);
        }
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
    // A subscribing seat or spectator must observe the board before a lobby
    // refresh advertising its new activity minute, just as on the writer.
    if change.rooms {
        refresh(state);
    }
}

pub(super) async fn deliver(
    state: &State,
    update: Update,
    owner: &str,
    sender: u32,
    op: &str,
) -> (Value, Option<Arc<Addressed>>) {
    if !update.private
        && let Some(game) = update.notifications.iter().find_map(|notice| match notice {
            Notice::Seat(snapshot) => Some(snapshot.board().id.as_str()),
            Notice::LobbyChat => None,
        })
        && !stage_board(state, game, |owner| {
            update
                .notifications
                .iter()
                .any(|n| matches!(n, Notice::Seat(seat) if seat.owner() == owner))
        })
        .await
    {
        return (update.value, None);
    }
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
                Notice::Seat(snapshot) => Some(snapshot.board()),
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
    let mut sender_board = None;
    let mut notified = std::collections::HashSet::new();
    for notice in update.notifications {
        let Notice::Seat(snapshot) = notice else {
            // The sender reads its own transcript before acknowledging the post.
            notify(state, |id, p| {
                (id != sender && p.chat).then_some(Event::Chat)
            });
            continue;
        };
        let game = snapshot.board().id.as_str();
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
        notify(state, |id, p| {
            p.grant.invalidate(snapshot.board());
            // A historical guest may own an old multiplayer seat. Match
            // authenticated reads here too, before pushing any private data.
            snapshot.accepts(&p.owner, p.member).then(|| {
                if id == sender {
                    sender_board = Some(snapshot.clone());
                }
                Event::Board(snapshot.clone())
            })
        });
    }
    if activity {
        refresh(state);
    }
    (update.value, sender_board)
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
pub(super) fn follow(id: u32, game: Option<&str>, elevated: bool) {
    if let Some(peer) = PEERS.lock().unwrap().get_mut(&id) {
        peer.following = game.map(String::from);
        peer.elevated = elevated;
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
    let mut peers = PEERS.lock().unwrap();
    let first = member
        && !peers
            .values()
            .any(|p| p.member && p.owner == identity.owner);
    peers.insert(
        id,
        Recipient {
            #[cfg(test)]
            node: Arc::downgrade(&state.sockets),
            owner: identity.owner.clone(),
            speed,
            speed_at: Instant::now(),
            member,
            tx,
            grant: Grant::default(),
            portraits: None,
            following: None,
            elevated: false,
            opening: None,
            chat: false,
            // listen() always starts with a directory read.
            lobby_pending: true,
            directory_seats: HashSet::new(),
            inspecting: false,
        },
    );
    drop(peers);
    if first {
        presence(state, presence_hint(&identity.owner));
    }
    notifications
}
pub(super) fn disconnect(state: &State, id: u32) {
    let mut peers = PEERS.lock().unwrap();
    if let Some(peer) = peers.remove(&id)
        && peer.member
        && !peers.values().any(|p| p.member && p.owner == peer.owner)
    {
        drop(peers);
        presence(state, presence_hint(&peer.owner));
    }
}
