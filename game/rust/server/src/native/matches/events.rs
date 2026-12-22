//! Decision-local facts needed when projecting a checkpoint without its
//! predecessor. Current cards (including private looks and public reveals)
//! are already in the authenticated position. Never store a second board.
use super::{ManualMatch, SIDES, Side, receipts, transcript};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use trace7_live::manual::{PrintId, id};

#[derive(Serialize, Deserialize)]
pub(super) enum Access {
    Masked,
    Runner(PrintId),
}

#[derive(Serialize, Deserialize, PartialEq)]
pub(super) enum Run {
    Succeeded,
    Ended { successful: bool },
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Events {
    log: [u64; 2],
    counts: [u64; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) disclosed: Option<Access>,
    #[serde(skip_serializing_if = "empty")]
    pub(super) drawn: [u64; 2],
    #[serde(skip_serializing_if = "empty")]
    pub(super) discarded: usize,
    #[serde(skip_serializing_if = "empty")]
    pub(super) mulligan: u64,
    #[serde(skip_serializing_if = "empty")]
    pub(super) turn: bool,
    #[serde(skip_serializing_if = "empty")]
    pub(super) mandatory_draw: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) movement: Option<receipts::RootMove>,
    #[serde(skip_serializing_if = "empty")]
    pub(super) finished_access: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) run: Option<Run>,
    #[serde(skip_serializing_if = "empty")]
    pub(super) simple_pass: bool,
    #[serde(skip_serializing_if = "empty")]
    pub(super) spent: bool,
    #[serde(skip_serializing_if = "empty")]
    changed: [bool; 2],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) counters: Vec<receipts::Counter>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) scores: Vec<receipts::Score>,
    #[serde(skip_serializing_if = "empty")]
    pub(super) archives_flipped: bool,
}

fn empty<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

fn successful(run: &Value) -> bool {
    matches!(run["phase"].as_str(), Some("success" | "breach"))
}

impl Events {
    pub(super) fn capture(
        game: &ManualMatch,
        actor: Side,
        kind: &str,
        prior: Option<&[Value; 2]>,
        boards: &[Value; 2],
    ) -> Self {
        let Some(previous) = prior else {
            return Self::default();
        };
        // Both seats see zone sizes, score areas and run state. Only a
        // generic board change can be visible to one seat but not the other.
        let old = &previous[0];
        let state = game.trusted_game();
        let hand = old[actor.name()]["hand"].as_array().map_or(0, Vec::len);
        let after = &boards[0];
        let turn = old["turn"] != after["turn"] || old["active"] != after["active"];
        let prior = &old["run"];
        let run = if prior.is_object() && after["run"].is_null() {
            Some(Run::Ended {
                successful: successful(prior),
            })
        } else if successful(&after["run"]) && !successful(prior) {
            Some(Run::Succeeded)
        } else {
            None
        };
        let drawn = SIDES.map(|s| {
            old[s.name()]["deck"]
                .as_u64()
                .unwrap_or_default()
                .saturating_sub(state.player(s).deck.len() as u64)
        });
        // Record what was actually disclosed, independently of any
        // future changes in how access windows are projected.
        let runner = &boards[Side::Runner as usize];
        let disclosed =
            (runner["phase"] == "access" && runner["decision"] == "runner" && kind != "preference")
                .then(|| {
                    runner["accessing"]["id"]
                        .as_str()
                        .and_then(|s| id(s).ok())
                        .map_or(Access::Masked, Access::Runner)
                });
        Self {
            disclosed,
            log: previous
                .each_ref()
                .map(|v| v["logCount"].as_u64().unwrap_or_default()),
            counts: previous
                .each_ref()
                .map(|v| v["eventCount"].as_u64().unwrap_or_default()),
            drawn,
            discarded: if matches!(kind, "select" | "end-turn")
                && (turn || after["phase"] == "end-window")
            {
                hand.saturating_sub(state.player(actor).hand.len())
            } else {
                0
            },
            mulligan: if kind == "mulligan" { hand as u64 } else { 0 },
            turn,
            mandatory_draw: state.active.is_corp()
                && ((state.turn > 0 && turn) || old["window"] == "start-window")
                && drawn[Side::Corp as usize] > 0,
            movement: receipts::RootMove::capture(previous, runner, kind),
            finished_access: kind == "choice" && old["phase"] == "access" && after["run"].is_null(),
            run,
            simple_pass: prior["ice"].is_null()
                && ((kind == "continue" && prior.is_object())
                    || (kind == "choice" && old["phase"] == "access")),
            spent: SIDES.iter().any(|&s| {
                old[s.name()]["credits"]
                    .as_i64()
                    .is_some_and(|value| value > i64::from(state.player(s).credits))
            }),
            changed: std::array::from_fn(|i| receipts::changed(&previous[i], &boards[i])),
            counters: receipts::counter_changes(old, after),
            scores: receipts::scores(old, after),
            // The rules freeze only handles and prints actually disclosed.
            // This receipt lasts one decision, unlike the inspection panel.
            archives_flipped: after["archivesRevealed"].is_array()
                && after["archivesRevealed"] != old["archivesRevealed"],
        }
    }

    pub(super) fn project(
        &self,
        game: &ManualMatch,
        viewer: Side,
        actor: Side,
        kind: &str,
        caption: String,
        view: &mut Value,
    ) {
        let i = viewer as usize;
        let lines = transcript::lines(game, viewer, actor, kind, caption, view, self);
        view["logCount"] = (self.log[i] + lines.len() as u64).into();
        view["log"] = Value::Array(lines.into_iter().map(Value::String).collect());
        receipts::append(actor, kind, self, self.changed[i], self.counts[i], view);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn swapping_identical_agendas_keeps_both_movements_and_their_public_copies() {
        let agenda = |uid: &str| json!({"id":"offworld_office","uid":uid});
        let prior =
            json!({"run":{"server":"hq"},"runner":{"scored":[agenda("gone"),agenda("kept")]}});
        let mut next = json!({"logCount":12,"runner":{"scored":[agenda("kept"),agenda("new")]}});
        let facts = Events {
            scores: receipts::scores(&prior, &next),
            ..Default::default()
        };
        receipts::append(Side::Runner, "choice", &facts, true, 5, &mut next);
        assert_eq!(
            next["events"],
            json!([
                {"kind":"forfeit","side":"runner","id":"offworld_office","uid":"gone","points":-2,"at":12},
                {"kind":"steal","side":"runner","id":"offworld_office","uid":"new","points":2,"from":"hq","at":12,"offset":1}
            ])
        );
        assert_eq!(next["eventCount"], 7);
    }
}
