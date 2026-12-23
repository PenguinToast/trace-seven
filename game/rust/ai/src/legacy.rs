//! One-way import of a TypeScript opponent's private notes. The caller
//! supplies the saved notes from this branch and the same seat's recorded
//! perspective. No deck, engine snapshot or opposing hand is an input.
//!
//! The old retry hashes, event cursors, loop counters and relative pile
//! predictions have no native continuity proof. Start those observations
//! again rather than treating an old ordinal as a native event reference.
use super::{
    List, Memory, PrintId,
    corp::Bluff,
    intent::{self, Intent, Parameter, Want},
    knowledge::Knowledge,
    psi::History,
    runs::Runs,
};
use serde::Deserialize;
use std::collections::BTreeMap;
use trace7_rules::Side;

#[derive(Deserialize)]
pub struct Board {
    side: Side,
    turn: u32,
    servers: Vec<Server>,
    rig: Vec<Face>,
    focus: Option<Face>,
}

#[derive(Deserialize)]
struct Server {
    id: String,
    ice: Vec<Face>,
    root: Vec<Face>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Face {
    uid: String,
    id: Option<PrintId>,
    seen_id: Option<PrintId>,
}

impl Board {
    fn root(&self, uid: &str) -> Option<&Face> {
        self.servers
            .iter()
            .flat_map(|s| &s.root)
            .find(|p| p.uid == uid)
    }

    fn server(&self, name: &str) -> bool {
        self.servers.iter().any(|s| s.id == name)
    }

    fn ice(&self, uid: &str) -> bool {
        self.servers
            .iter()
            .flat_map(|s| &s.ice)
            .any(|p| p.uid == uid)
    }
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Checkpoint {
    turn: Option<u32>,
    last_purge: Option<u32>,
    bluff_slot: Option<u8>,
    disguised: bool,
    bluff_failed: bool,
    shown: List,
    seen: BTreeMap<String, u32>,
    past_balance: BTreeMap<String, u32>,
    corp_balance: Option<u32>,
    known_roots: BTreeMap<String, PrintId>,
    hq_flood: Option<Flood>,
    runs: BTreeMap<String, u32>,
    reached: BTreeMap<String, bool>,
    bankhar: Option<String>,
    run_card: Option<PrintId>,
    marks: BTreeMap<String, String>,
    revealed: Option<Reveals>,
    intent: Option<Goal>,
}

#[derive(Deserialize)]
struct Flood {
    turn: u32,
    points: i16,
    count: u32,
}

#[derive(Deserialize)]
struct Reveals {
    side: Side,
    #[serde(default)]
    psi: Vec<Bid>,
}

#[derive(Deserialize)]
struct Bid {
    id: PrintId,
    limit: u8,
    bid: u8,
}

#[derive(Deserialize)]
struct Goal {
    source: String,
    title: Option<PrintId>,
    server: Option<String>,
    install: Option<Install>,
}

#[derive(Deserialize)]
struct Install {
    sacrifice: Option<String>,
    target: Option<String>,
    card: Option<String>,
    server: Option<String>,
    power: Option<u16>,
}

impl Goal {
    fn resume(self, board: &Board) -> Option<Intent> {
        if self.source != board.focus.as_ref()?.uid {
            return None;
        }
        let want = if let Some(plan) = self.install {
            if board.side.is_corp() {
                return None;
            }
            let finish = match (plan.card, plan.server, plan.power) {
                (Some(ice), None, None) if board.ice(&ice) => Some(Parameter::Ice(ice)),
                (None, Some(site), None) if board.server(&site) => Some(Parameter::Server(site)),
                (None, None, Some(n)) => Some(Parameter::Power(i64::from(n))),
                (None, None, None) => None,
                _ => return None,
            };
            Want::Install(intent::Install {
                sacrifice: plan.sacrifice,
                target: plan.target,
                title: None,
                finish,
            })
        } else if let Some(id) = self.title {
            (id.card().side == board.side).then_some(Want::Tutor(id))?
        } else {
            Want::Run(self.server.filter(|s| board.server(s))?)
        };
        Some(Intent::from_checkpoint(board.turn, self.source, want))
    }
}

impl Checkpoint {
    /// A turn transition is consumed by the native observer on the next
    /// decision. A future turn or a different seat is a broken binding.
    pub fn recover(mut self, side: Side, board: Board) -> Option<Memory> {
        if board.side != side
            || self.turn.is_some_and(|t| t > board.turn)
            || self.revealed.as_ref().is_some_and(|r| r.side != side)
            || self.shown.keys().any(|id| id.card().side == side)
        {
            return None;
        }
        let turn = self.turn.unwrap_or(0);
        let flood = self
            .hq_flood
            .filter(|f| side.is_corp() && f.turn <= turn && f.count <= f.turn.saturating_add(1));
        let mut memory = Memory {
            knowledge: Knowledge::from_checkpoint(
                side,
                self.shown,
                flood.map(|f| (f.turn, i64::from(f.points), f.count)),
            ),
            ..Memory::default()
        };
        if side.is_corp() {
            memory.last_purge = self.last_purge.filter(|&t| t <= turn);
            memory.bluff = Bluff::from_checkpoint(
                self.turn,
                self.bluff_slot,
                self.disguised,
                self.bluff_failed,
            );
        } else {
            // A remembered print belongs to one public installation. A
            // card returning to the same slot receives a different handle.
            self.known_roots.retain(|uid, id| {
                board.root(uid).and_then(|p| p.id.or(p.seen_id)) == Some(*id)
                    && id.card().side.is_corp()
            });
            self.seen
                .retain(|uid, t| *t <= turn && board.root(uid).is_some());
            self.past_balance.retain(|uid, _| board.root(uid).is_some());
            memory.knowledge.remember_checkpoint_roots(
                self.turn,
                self.seen,
                self.known_roots,
                self.corp_balance,
                self.past_balance,
            );
            self.marks.retain(|uid, target| {
                board.rig.iter().any(|p| p.uid == *uid)
                    && (board.ice(target) || board.server(target))
            });
            // A run on a now-vanished remote still counts as a visit.
            memory.runs = Runs::from_checkpoint(
                turn,
                self.runs,
                self.reached,
                self.run_card.filter(|id| id.card().side == side),
                self.bankhar.filter(|s| board.server(s)),
                self.marks,
            );
        }
        if let Some(r) = self.revealed {
            memory.psi = History::from_checkpoint(
                side.is_corp(),
                r.psi.into_iter().map(|bid| (bid.id, bid.limit, bid.bid)),
            );
        }
        // An intention can guide a later pick only at the original source.
        // No old action key or payment consent survives this conversion.
        if turn == board.turn
            && let Some(plan) = self.intent.and_then(|p| p.resume(&board))
        {
            memory.intent = plan;
        }
        Some(memory)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, from_value, json};
    use trace7_rules::id;

    fn board(side: Side) -> Board {
        from_value(json!({
            "side": side, "turn": 4, "focus": {"uid":"resolving"},
            "servers":[
                {"id":"hq","root":[],"ice":[{"uid":"ice"}]},
                {"id":"remote1","ice":[],"root":[
                    {"uid":"old","seenId":"offworld_office"},
                    {"uid":"unknown"}, {"uid":"other","id":"pad_campaign"}
                ]}
            ],
            "rig":[{"uid":"tool"}]
        }))
        .unwrap()
    }

    fn notes(raw: Value) -> Checkpoint {
        from_value(raw).unwrap()
    }

    #[test]
    fn a_branch_keeps_observed_installations_and_forgets_private_predictions() {
        let old = notes(json!({
            "turn":4,
            "shown":{"offworld_office":2},
            "knownRoots":{"old":"offworld_office", "other":"offworld_office",
                          "removed":"offworld_office", "unknown":"pad_campaign"},
            "seen":{"old":2,"removed":1},"pastBalance":{"old":8,"removed":4},
            "runs":{"hq":2},"reached":{"remote2":true},
            "marks":{"tool":"ice","former":"ice"},
            "revealed":{"side":"runner","hand":["hedge_fund"],"top":["offworld_office"],
                        "psi":[{"id":"caprice_nisei","limit":2,"bid":1}],
                        "contest":{"id":"caprice_nisei","limit":2}},
            "intent":{"source":"resolving","title":"unity"},
            "future":{"secret":42}
        }));
        let memory = old.recover(Side::Runner, board(Side::Runner)).unwrap();
        let reopened: Memory =
            serde_json::from_slice(&serde_json::to_vec(&memory).unwrap()).unwrap();
        assert_eq!(memory, reopened);
        assert_eq!(reopened.known_roots().len(), 1);
        assert_eq!(
            reopened.known_roots()["old"],
            id("offworld_office").unwrap()
        );
        assert_eq!(reopened.knowledge.first_seen("old"), Some(2));
        assert_eq!(reopened.knowledge.past_balance("old"), Some(8));
        assert_eq!(reopened.knowledge.first_seen("removed"), None);
        assert_eq!(reopened.knowledge.past_balance("removed"), None);
        assert!(reopened.known_hand().is_empty() && reopened.known_rd().is_empty());
        assert_eq!(reopened.run_visits("hq"), 2);
        assert!(reopened.runs.reached_server("remote2"));
        assert_eq!(reopened.runs.marked("tool"), Some("ice"));
        assert_eq!(reopened.runs.marked("former"), None);
        assert!(reopened.intent.has_tutor_goal());
        let saved = json!(reopened);
        assert_eq!(saved["knowledge"]["shown"]["offworld_office"], 2);
        assert_eq!(saved["psi"]["samples"][0][1], 1);
        assert!(saved["psi"]["pending"].is_null());
    }

    #[test]
    fn private_notes_cannot_jump_seats_or_advance_past_the_rewind() {
        let raw = json!({"turn":4, "lastPurge":3, "bluffSlot":1,
                         "hqFlood":{"turn":4,"count":2,"points":0},
                         "intent":{"source":"rotated","title":"offworld_office"}});
        let m = notes(raw.clone())
            .recover(Side::Corp, board(Side::Corp))
            .unwrap();
        assert_eq!(m.knowledge.flood_turns(), 2);
        assert_eq!(m.last_purge, Some(3));
        assert!(!m.intent.has_tutor_goal());
        assert!(
            notes(raw)
                .recover(Side::Corp, board(Side::Runner))
                .is_none()
        );
        for incompatible in [
            json!({"turn":5}),
            json!({"revealed":{"side":"runner"}}),
            json!({"shown":{"offworld_office":1}}),
        ] {
            assert!(
                notes(incompatible)
                    .recover(Side::Corp, board(Side::Corp))
                    .is_none()
            );
        }
    }
}
