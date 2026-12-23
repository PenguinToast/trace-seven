//! Adapt an already seat-filtered projection to the browser. Slot names are
//! public locations, never copy identifiers from a private pile. Only an
//! authenticated offer, scoped to this exact branch, can mutate the game.
mod keys;
use super::{ManualMatch, Match, Side};
pub(super) use keys::SignedMenu;
use serde_json::Value;
use trace7_live::manual;

pub(super) fn omit_nulls(value: &mut Value) {
    if let Some(fields) = value.as_object_mut() {
        fields.retain(|_, v| !v.is_null());
    }
}

pub(super) fn view(game: &ManualMatch, side: Side) -> Value {
    manual::view::recorded(game.trusted_game(), side)
}

pub(super) fn caption(a: &Value) -> String {
    match a["kind"].as_str().unwrap_or_default() {
        "keep" => "Keep hand",
        "mulligan" => "Take a mulligan",
        "credit" => "Gain 1 credit",
        "draw" => "Draw 1 card",
        "end-turn" => "End turn",
        "continue" => "Continue",
        "discard" => "Discard",
        "concede" => "Concede",
        _ => "Choose",
    }
    .to_owned()
}
pub(super) fn menu(m: &Match, game: &ManualMatch, side: Side) -> Vec<Value> {
    let actions = game.menu(side);
    if actions.is_empty() {
        return Vec::new();
    }
    let signed = SignedMenu::new(m, game, side);
    actions
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let mut offer = manual::view::action(game.trusted_game(), a);
            if offer["keepTurnPass"] == true
                && !m.allow_turn_pass()
                && let Some(fields) = offer.as_object_mut()
            {
                fields.remove("keepTurnPass");
            }
            offer["key"] = signed.key(i).into();
            offer
        })
        .collect()
}
