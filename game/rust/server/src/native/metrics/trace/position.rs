//! Private diagnostics for a failed WebSocket command. A client may supply
//! a perfectly well-shaped credential in place of a match ID. Only name
//! games confirmed by the server. Keep all fields off metric labels.
use super::{Command, Details, Label, Write};
use crate::native::{commands, reports};
use serde_json::Value;
use sha2::{Digest, Sha256};

#[derive(Default)]
pub(super) struct Position {
    id: Option<String>,
    revision: Option<i32>,
    branch: Option<i32>,
    head: Option<i32>,
}

pub(super) fn shaped(id: &str) -> bool {
    id.len() == 24 && commands::valid_id(id)
}

pub(in crate::native) fn match_lookup(id: &str) -> String {
    format!("{:x}", Sha256::digest(id.as_bytes()))[..20].to_owned()
}

impl Details {
    /// Take the first owned snapshot before mutation or rollback. Loading a
    /// different game as part of cleanup must not overwrite the evidence.
    pub(in crate::native) fn loaded(&mut self, id: &str, revision: i32, branch: i32, head: i32) {
        if self.position.id.is_none() && shaped(id) {
            self.position = Position {
                id: Some(id.into()),
                revision: Some(revision),
                branch: Some(branch),
                head: Some(head),
            };
        }
    }
}

pub(super) struct Failure {
    reporter: String,
    socket: Option<String>,
    lookup: Option<String>,
    requested_revision: Option<i32>,
    requested_branch: Option<i32>,
    rewind_to: Option<i32>,
    action: Option<Label>,
}

fn index(value: &Value) -> Option<i32> {
    i32::try_from(value.as_u64()?).ok()
}

impl Command {
    pub(in crate::native) fn correlate_failure(&mut self, connection: &str) {
        if let Some(failure) = &mut self.details.failure {
            failure.socket = Some(match_lookup(connection));
        }
    }

    pub(in crate::native) fn identify(
        &mut self,
        owner: &str,
        watched: Option<&str>,
        frame: &Value,
    ) {
        if self.metrics.traces.is_none()
            || (self.outcome == "ok"
                && !(self.details.delivery_failure && self.details.write == Write::Committed))
        {
            return;
        }
        let requested = frame["match"].as_str().filter(|s| shaped(s));
        let position = &mut self.details.position;
        // Some failures (including an old receipt) precede the database
        // lookup. A previously authorized watch can still name that game.
        if position.id.as_deref() != requested {
            *position = Position::default();
        }
        if position.id.is_none() {
            position.id = watched
                .filter(|id| Some(*id) == requested)
                .map(String::from);
        }
        let lookup = requested
            .filter(|_| position.id.is_none())
            .map(match_lookup);
        // Guest owner keys can sign retry tokens. Use the report lookup
        // value instead, for both registered players and guests.
        let action = if self.path == "move" {
            [
                "undo",
                "concede",
                "windows",
                "hold",
                "keep",
                "mulligan",
                "free-play",
                "respond",
                "cancel-order",
            ]
            .into_iter()
            .find(|key| frame["key"] == *key)
        } else {
            None
        };
        self.details.failure = Some(Box::new(Failure {
            reporter: reports::reporter(owner),
            socket: None,
            lookup,
            requested_revision: index(&frame["revision"]),
            requested_branch: index(&frame["branch"]),
            rewind_to: (self.path == "rewind")
                .then(|| index(&frame["to"]))
                .flatten(),
            action,
        }));
    }
}

impl Failure {
    pub(super) fn fields(&self, position: &Position, fields: &mut Vec<Value>) {
        use super::wire::{attr, number};
        fields.push(attr("user_id", &self.reporter));
        if let Some(id) = &self.socket {
            fields.push(attr("socket_id", id));
        }
        if let Some(id) = &position.id {
            fields.push(attr("match_id", id));
        } else if let Some(lookup) = &self.lookup {
            fields.push(attr("match_lookup", lookup));
        }
        if let Some(action) = self.action {
            fields.push(attr("move_action", action));
        }
        for (key, value) in [
            ("match_revision", position.revision),
            ("match_branch", position.branch),
            ("match_head", position.head),
            ("requested_revision", self.requested_revision),
            ("requested_branch", self.requested_branch),
            ("rewind_to", self.rewind_to),
        ] {
            if let Some(n) = value.and_then(|n| u64::try_from(n).ok()) {
                fields.push(number(key, n));
            }
        }
    }
}
