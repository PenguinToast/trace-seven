//! Ephemeral viewer membership. A socket is counted only after a checked
//! subscription. One account may have several tabs on several listeners.
use super::{Identity, State, now, registry};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};
use tokio::sync::Mutex as AsyncMutex;
use trace7_command::Side;

mod wire;
pub(super) use wire::{announce, receive};
#[cfg(test)]
mod tests;

/// All aliases of a waiting room address the same membership. A private
/// seat invitation must not be sent via NOTIFY or a viewer's chat events.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub(super) enum Table {
    Room(String),
    Game(String),
}

impl Table {
    pub fn room(id: &str) -> Self {
        Self::Room(format!("{:x}", Sha256::digest(id)))
    }
}

// The listener receives notices for this node. Its local subscriptions and
// replica membership must have the same lifetime as that listener.
#[derive(Default)]
pub(super) struct Presence {
    roster: Arc<Mutex<Roster>>,
    tabs: AsyncMutex<Subscriptions>,
}

// Keep connection-local presentation data out of match state and recordings.
// Only the replica serving this connection supplies a live roster.
tokio::task_local! {
    static DIRECTORY: Arc<Mutex<Roster>>;
}

impl Presence {
    pub(super) async fn project<F: std::future::Future>(&self, job: F) -> F::Output {
        DIRECTORY.scope(self.roster.clone(), job).await
    }
}

pub(super) fn names(table: impl FnOnce() -> Table) -> Vec<String> {
    DIRECTORY
        .try_with(|directory| {
            let roster = directory.lock().unwrap();
            // Most lobbies have no spectators. Skip hashing invitations on that path.
            if roster.0.is_empty() {
                return Vec::new();
            }
            let Some(members) = roster.0.get(&table()) else {
                return Vec::new();
            };
            let mut names: Vec<_> = members.values().map(|m| m.name.clone()).collect();
            names.sort();
            names
        })
        .unwrap_or_default()
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Notice {
    pub table: Table,
    pub owner: String,
    pub joined: bool,
    pub side: Option<Side>,
    pub at: u64,
    pub sync: bool,
}

pub(super) struct Event {
    pub change: Notice,
    name: String,
}

impl Event {
    pub fn seat(room: &str, owner: &str, name: &str, side: Side, joined: bool) -> Self {
        Self {
            change: Notice {
                table: Table::room(room),
                owner: owner.into(),
                joined,
                side: Some(side),
                at: now(),
                sync: false,
            },
            name: name.into(),
        }
    }

    pub fn message(&self, address: &str) -> Value {
        let n = &self.change;
        let mut line = json!({"at":n.at,"joined":n.joined,"name":self.name});
        if let Some(side) = n.side {
            line["side"] = side.name().into();
        }
        let key = if matches!(n.table, Table::Game(_)) {
            "match"
        } else {
            "room"
        };
        line[key] = address.into();
        json!({"spectatorEvent":line})
    }
}

#[derive(Default)]
struct Member {
    name: String,
    replicas: HashSet<i32>,
}

#[derive(Default)]
struct Roster(HashMap<Table, HashMap<String, Member>>);

impl Roster {
    // The seat transition is already a chat event. Remove all the account's
    // watcher leases immediately, even on nodes processing a delayed join.
    fn apply(&mut self, node: i32, e: &Event) -> bool {
        let n = &e.change;
        if n.side.is_some() && !n.joined {
            return true;
        }
        if n.joined && n.side.is_none() {
            let m = self
                .0
                .entry(n.table.clone())
                .or_default()
                .entry(n.owner.clone())
                .or_default();
            m.name.clone_from(&e.name);
            return m.replicas.insert(node) && m.replicas.len() == 1;
        }
        let Some(members) = self.0.get_mut(&n.table) else {
            return n.side.is_some();
        };
        if n.side.is_none() {
            let Some(member) = members.get_mut(&n.owner) else {
                return false;
            };
            if !member.replicas.remove(&node) || !member.replicas.is_empty() {
                return false;
            }
        }
        members.remove(&n.owner);
        if members.is_empty() {
            self.0.remove(&n.table);
        }
        true
    }
}

pub(super) fn apply(state: &State, node: i32, e: Event) {
    if state.audience.roster.lock().unwrap().apply(node, &e) {
        registry::audience(state, e);
    }
}

// Remove subscriptions from vanished listeners without replaying an
// arbitrary burst of old chat events on the surviving nodes.
pub(super) fn prune(state: &State, live: &HashSet<i32>) {
    let mut refresh = Vec::new();
    state
        .audience
        .roster
        .lock()
        .unwrap()
        .0
        .retain(|table, members| {
            let count = members.len();
            members.retain(|_, m| {
                m.replicas.retain(|node| live.contains(node));
                !m.replicas.is_empty()
            });
            if members.len() != count {
                refresh.push(table.clone());
            }
            !members.is_empty()
        });
    for table in refresh {
        registry::audience(
            state,
            Event {
                change: Notice {
                    table,
                    owner: String::new(),
                    joined: false,
                    side: None,
                    at: now(),
                    sync: true,
                },
                name: String::new(),
            },
        );
    }
}

type Subscriptions = HashMap<(Table, String), HashSet<u32>>;

// Serialize first/last announcements as well as membership changes so a
// simultaneous reconnect cannot overtake the previous tab's departure.
pub(super) async fn update(
    state: &State,
    who: &Identity,
    socket: u32,
    previous: &mut Vec<Table>,
    next: Vec<Table>,
) -> bool {
    if next == *previous {
        return true;
    }
    let Some(user) = &who.user else { return true };
    let mut tabs = state.audience.tabs.lock().await;
    let mut notices = Vec::new();
    for table in previous.iter().chain(&next) {
        let joined = next.contains(table);
        if joined == previous.contains(table) {
            continue;
        }
        let key = (table.clone(), who.owner.clone());
        let leases = tabs.entry(key.clone()).or_default();
        if joined {
            if !leases.insert(socket) || leases.len() > 1 {
                continue;
            }
        } else {
            if !leases.remove(&socket) || !leases.is_empty() {
                continue;
            }
            tabs.remove(&key);
        }
        notices.push(Notice {
            table: table.clone(),
            owner: who.owner.clone(),
            joined,
            side: None,
            at: now(),
            sync: false,
        });
    }
    *previous = next;
    if let Some(bus) = &state.cluster {
        bus.announce(&notices).await.is_ok()
    } else {
        for change in notices {
            apply(
                state,
                0,
                Event {
                    change,
                    name: user.clone(),
                },
            );
        }
        true
    }
}
