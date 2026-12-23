//! The two players' checked snapshots must agree on an installation's
//! handle. No card names, faces, controls or arbitrary payloads may cross.
use super::{commands::identifier, delivery::Board, now};
use serde_json::{Value, json};
use std::collections::HashSet;
use trace7_live::manual::{Game, Side};

pub(super) struct Targets {
    expires: u64,
    seat: Option<Side>,
    cards: HashSet<String>,
    servers: HashSet<String>,
}

impl Targets {
    pub(super) fn installed(g: &Game, seat: Option<Side>, expires: Option<u64>) -> Self {
        // Match the public top-level installations. Hosted cards, private
        // zones and overlays are never addressable, even by a full viewer.
        let mut cards: HashSet<_> = g
            .rig
            .iter()
            .filter(|p| p.host.is_none())
            .map(|p| g.handle(p))
            .collect();
        let mut servers = HashSet::with_capacity(g.servers.len());
        for server in &g.servers {
            servers.insert(server.id.clone());
            cards.extend(
                server
                    .root
                    .iter()
                    .filter(|p| p.host.is_none())
                    .chain(&server.ice)
                    .map(|p| g.handle(p)),
            );
        }
        Self {
            expires: expires.unwrap_or(u64::MAX),
            seat,
            cards,
            servers,
        }
    }

    fn visible(&self, target: &Value) -> bool {
        if target.is_null() {
            return true;
        }
        let Some(id) = target["id"].as_str() else {
            return false;
        };
        match target["kind"].as_str() {
            Some("card") => self.cards.contains(id),
            Some("server") => self.servers.contains(id),
            _ => false,
        }
    }
}

#[derive(Default)]
pub(super) struct Grant {
    board: Option<Board>,
    watching: Option<String>,
}

impl Grant {
    pub fn authorize(&mut self, board: &Board) {
        self.board = board.pointers.is_some().then(|| board.clone());
    }
    pub fn revoke(&mut self) {
        self.board = None;
    }
    pub fn invalidate_game(&mut self, game: &str) {
        if self.board.as_ref().is_some_and(|b| b.id == game) {
            self.revoke();
        }
    }
    pub fn invalidate(&mut self, board: &Board) {
        if let Some(b) = &self.board
            && board.id == b.id
            && board.revision > b.revision
        {
            self.revoke();
        }
    }

    pub fn watch(&mut self, value: &Value) {
        self.watching = identifier(value).map(String::from);
    }

    fn active(&self, frame: &Value) -> Option<&Board> {
        let b = self.board.as_ref()?;
        let targets = b.pointers.as_deref()?;
        (self.watching.as_ref() == Some(&b.id)
            && frame["match"] == b.id
            && frame["revision"] == b.revision
            && now() < targets.expires
            && targets.visible(frame.get("target")?))
        .then_some(b)
    }

    pub fn project(&self, frame: &Value) -> Option<Value> {
        let board = self.active(frame)?;
        let side = board.pointers.as_ref()?.seat?;
        let target = &frame["target"];
        let percent = |n: &Value| n.as_u64().filter(|p| *p <= 100);
        let point = if target.is_null() {
            Value::Null
        } else {
            json!({"kind":target["kind"], "id":target["id"], "x":percent(&target["x"])?,"y":percent(&target["y"])?})
        };
        Some(json!({"match":board.id,"revision":board.revision,"side":side,"target":point}))
    }

    pub fn receives(&self, pointer: &Value) -> bool {
        self.active(pointer).is_some_and(|board| {
            board
                .pointers
                .as_ref()
                .and_then(|p| p.seat)
                .map(|s| s.name())
                != pointer["side"].as_str()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relay_requires_a_common_live_handle_and_omits_private_fields() {
        let board = |seat, card: &str, revision| Board {
            id: "game".into(),
            revision,
            room: true,
            finished: false,
            spectator_chat: false,
            opponent: None,
            portraits: None,
            pointers: Some(std::sync::Arc::new(Targets {
                seat,
                expires: u64::MAX,
                cards: HashSet::from([card.to_owned()]),
                servers: HashSet::new(),
            })),
        };
        let seat = |side, card: &str| {
            let mut g = Grant::default();
            g.authorize(&board(side, card, 1));
            g.watch(&json!("game"));
            g
        };
        let from = seat(Some(Side::Runner), "a");
        let mut to = seat(Some(Side::Corp), "a");
        let frame = json!({"match":"game","revision":1,"side":"corp","target":{"kind":"card","id":"a","secret":"private","x":1,"y":2}});
        let point = from.project(&frame).unwrap();
        assert_eq!(point["side"], "runner");
        assert!(point["target"].get("secret").is_none());
        assert!(to.receives(&point));
        let mut observer = seat(None, "a");
        assert!(observer.receives(&point));
        assert!(observer.project(&frame).is_none());
        // A remote policy change can withdraw the grant at the same
        // revision. A different table's notification has no such effect.
        observer.invalidate_game("elsewhere");
        assert!(observer.receives(&point));
        observer.invalidate_game("game");
        assert!(!observer.receives(&point));
        assert!(!seat(Some(Side::Corp), "b").receives(&point));
        to.invalidate(&board(Some(Side::Corp), "b", 2));
        assert!(!to.receives(&point));
    }
}
