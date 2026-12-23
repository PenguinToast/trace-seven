//! The two players' checked snapshots must agree on an installation's
//! handle. No card names, faces, controls or arbitrary payloads may cross.
use super::{commands::identifier, now};
use serde_json::{Value, json};
use std::collections::HashSet;

struct Board {
    game: String,
    revision: u64,
    expires: u64,
    side: Option<&'static str>,
    cards: HashSet<String>,
    servers: HashSet<String>,
}

impl Board {
    fn from_snapshot(snapshot: &Value) -> Option<Self> {
        let brief = &snapshot["brief"];
        if snapshot["livePointers"] != true
            || (!brief["room"].is_string() && !snapshot["spectator"].is_object())
            || !brief["winner"].is_null()
            || brief["openExpired"] == true
        {
            return None;
        }
        let view = &snapshot["view"];
        let mut board = Self {
            game: identifier(&brief["id"])?.to_owned(),
            revision: brief["revision"].as_u64()?,
            expires: brief["openExpiresAt"].as_u64().unwrap_or(u64::MAX),
            side: if snapshot["spectator"].is_object() {
                None
            } else {
                Some(match brief["side"].as_str()? {
                    "corp" => "corp",
                    "runner" => "runner",
                    _ => return None,
                })
            },
            cards: HashSet::new(),
            servers: HashSet::new(),
        };
        let mut cards = |list: &Value| {
            for card in list.as_array().into_iter().flatten() {
                if let Some(uid) = card["uid"].as_str() {
                    board.cards.insert(uid.to_owned());
                }
            }
        };
        cards(&view["rig"]);
        for server in view["servers"].as_array().into_iter().flatten() {
            if let Some(id) = server["id"].as_str() {
                board.servers.insert(id.to_owned());
            }
            cards(&server["ice"]);
            cards(&server["root"]);
        }
        Some(board)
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
    pub fn authorize(&mut self, snapshot: &Value) {
        self.board = Board::from_snapshot(snapshot);
    }
    pub fn revoke(&mut self) {
        self.board = None;
    }
    pub fn invalidate_game(&mut self, game: &str) {
        if self.board.as_ref().is_some_and(|b| b.game == game) {
            self.revoke();
        }
    }
    pub fn invalidate(&mut self, snapshot: &Value) {
        if let Some(b) = &self.board
            && snapshot["brief"]["id"] == b.game
            && snapshot["brief"]["revision"]
                .as_u64()
                .is_none_or(|r| r > b.revision)
        {
            self.revoke();
        }
    }

    pub fn watch(&mut self, value: &Value) {
        self.watching = identifier(value).map(String::from);
    }

    fn active(&self, frame: &Value) -> Option<&Board> {
        let b = self.board.as_ref()?;
        (self.watching.as_ref() == Some(&b.game)
            && frame["match"] == b.game
            && frame["revision"] == b.revision
            && now() < b.expires
            && b.visible(frame.get("target")?))
        .then_some(b)
    }

    pub fn project(&self, frame: &Value) -> Option<Value> {
        let board = self.active(frame)?;
        let side = board.side?;
        let target = &frame["target"];
        let percent = |n: &Value| n.as_u64().filter(|p| *p <= 100);
        let point = if target.is_null() {
            Value::Null
        } else {
            json!({"kind":target["kind"], "id":target["id"], "x":percent(&target["x"])?,"y":percent(&target["y"])?})
        };
        Some(json!({"match":board.game,"revision":board.revision,"side":side,"target":point}))
    }

    pub fn receives(&self, pointer: &Value) -> bool {
        self.active(pointer)
            .is_some_and(|board| board.side != pointer["side"].as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relay_requires_a_common_live_handle_and_omits_private_fields() {
        let seat = |side: &str, card: &str| {
            let mut g = Grant::default();
            g.authorize(&json!({"livePointers":true, "brief":{"id":"game","room":"a","revision":1,"side":side},
                "view":{"rig":[{"uid":card}]}}));
            g.watch(&json!("game"));
            g
        };
        let from = seat("runner", "a");
        let mut to = seat("corp", "a");
        let frame = json!({"match":"game","revision":1,"side":"corp","target":{"kind":"card","id":"a","secret":"private","x":1,"y":2}});
        let point = from.project(&frame).unwrap();
        assert_eq!(point["side"], "runner");
        assert!(point["target"].get("secret").is_none());
        assert!(to.receives(&point));
        let mut observer = Grant::default();
        observer.authorize(
            &json!({"livePointers":true, "spectator":{"corp":"A","runner":"B"},
            "brief":{"id":"game","revision":1,"side":"runner"}, "view":{"rig":[{"uid":"a"}]}}),
        );
        observer.watch(&json!("game"));
        assert!(observer.receives(&point));
        assert!(observer.project(&frame).is_none());
        // A remote policy change can withdraw the grant at the same
        // revision. A different table's notification has no such effect.
        observer.invalidate_game("elsewhere");
        assert!(observer.receives(&point));
        observer.invalidate_game("game");
        assert!(!observer.receives(&point));
        assert!(!seat("corp", "b").receives(&point));
        to.invalidate(&json!({"brief":{"id":"game","revision":2}}));
        assert!(!to.receives(&point));
    }
}
