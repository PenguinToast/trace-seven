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

/// Project knowledge of a central card without publishing its pile
/// position or handle. This never changes the authenticated action keys.
pub(super) fn mask_access(view: &mut Value) {
    trace7_archive::mask_central_access(view, |_, print| {
        manual::id(print).is_ok_and(|p| p.card().side == Side::Runner)
    });
}

pub(super) fn caption(a: &Value) -> String {
    default_caption(a["kind"].as_str().unwrap_or_default())
}

pub(super) fn default_caption(kind: &str) -> String {
    match kind {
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
    let mut offers = manual::view::action_offers(game.trusted_game(), actions);
    for (i, offer) in offers.iter_mut().enumerate() {
        if offer["keepTurnPass"] == true
            && !m.allow_turn_pass()
            && let Some(fields) = offer.as_object_mut()
        {
            fields.remove("keepTurnPass");
        }
        offer["key"] = signed.key(i).into();
    }
    offers
}
