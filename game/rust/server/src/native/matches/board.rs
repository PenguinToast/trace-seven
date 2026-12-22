//! Adapt an already seat-filtered projection to the browser. Slot names are
//! public locations, never copy identifiers from a private pile. Only an
//! authenticated offer, scoped to this exact branch, can mutate the game.
use super::{INVALID, ManualMatch, Match, Result, Side, signing_key};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use subtle::ConstantTimeEq;
use trace7_entropy::tag;
use trace7_live::manual;

pub(super) fn omit_nulls(value: &mut Value) {
    if let Some(fields) = value.as_object_mut() {
        fields.retain(|_, v| !v.is_null());
    }
}

pub(super) fn view(game: &ManualMatch, side: Side) -> Value {
    // Checkpoints never contain action capabilities or private menu terms.
    let mut out = manual::view::view(game.trusted_game(), side, &[]);
    // Live seat controls must never follow the seat into a spectated
    // perspective or a shared recording.
    if let Some(fields) = out.as_object_mut() {
        fields.remove("turnPasses");
    }
    out["actions"] = json!([]);
    out["log"] = json!([]);
    omit_nulls(&mut out);
    out
}

fn capability(m: &Match, game: &ManualMatch, side: Side, i: usize) -> String {
    let terms = serde_json::to_vec(&game.menu(side)[i]).expect("typed action terms");
    let sig = tag(
        signing_key(),
        b"choice",
        &[
            m.id.as_bytes(),
            &m.branch.to_be_bytes(),
            // Declined votes change the command revision, but leave the
            // offered position intact. A successful fork changes the branch.
            &m.head.to_be_bytes(),
            side.name().as_bytes(),
            &(i as u64).to_be_bytes(),
            &terms,
        ],
    );
    format!("{i}.{}", URL_SAFE_NO_PAD.encode(sig))
}

pub(super) fn authorize(m: &Match, game: &ManualMatch, side: Side, key: &str) -> Result<usize> {
    let (prefix, _) = key.split_once('.').ok_or(INVALID)?;
    let i = prefix.parse::<usize>().map_err(|_| INVALID)?;
    if key.len() > 64
        || i >= game.menu(side).len()
        || !bool::from(
            capability(m, game, side, i)
                .as_bytes()
                .ct_eq(key.as_bytes()),
        )
    {
        return Err(INVALID.into());
    }
    Ok(i)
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
    game.menu(side)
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
            offer["key"] = capability(m, game, side, i).into();
            offer
        })
        .collect()
}
