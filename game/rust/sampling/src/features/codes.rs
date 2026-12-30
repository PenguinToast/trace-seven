//! Stable coordinates used by the training data. Append new entries only.
use super::Offer;
use trace7_rules::observation::{OfferKind, PickPurpose};

const PHASES: &[&str] = &[
    "mulligan",
    "action",
    "choice",
    "access",
    "start-window",
    "response",
    "end-window",
    "initiation",
    "approach-ice",
    "encounter-ice",
    "movement",
    "inward",
    "approach-server",
    "success",
    "breach",
    "run-end",
];
const KINDS: &[&str] = &[
    "credit",
    "draw",
    "run",
    "play",
    "advance",
    "score",
    "rez",
    "ability",
    "runner-ability",
    "dynamic-ability",
    "expend",
    "continue",
    "end-turn",
    "jack-out",
    "purge",
    "trash-resource",
    "remove-tag",
    "keep",
    "mulligan",
    "choice",
    "select",
    "pass",
    "discard",
];
const PURPOSES: &[&str] = &[
    "optional",
    "accessLimit",
    "access",
    "markIce",
    "hostOnIce",
    "host",
    "install",
    "replace",
    "trash",
    "discard",
    "recover",
    "order",
    "run",
    "targetServer",
    "mode",
    "jackOut",
    "fireSub",
    "playOperation",
    "moveUpgrade",
    "advance",
    "removeAdvancement",
    "derez",
    "recycle",
    "returnToDeck",
    "draw",
    "forfeit",
    "psiBid",
    "preventDamage",
    "removeTags",
    "recoverAgenda",
    "purge",
];
fn code(values: &[&str], name: &str, offset: i32, default: i32) -> i32 {
    values
        .iter()
        .position(|x| *x == name)
        .map_or(default, |i| i as i32 + offset)
}
pub fn phase(p: &str) -> i32 {
    code(PHASES, p, 1, 0)
}
pub fn kind(a: &Offer) -> i32 {
    if let Some(access) = a.access {
        code(
            &["steal", "trash", "leave", "ability"],
            access.key(),
            112,
            111,
        )
    } else if let Some(purpose) = a.pick_purpose.map(PickPurpose::key) {
        let base = if a.kind == OfferKind::Select { 72 } else { 32 };
        code(PURPOSES, purpose, base, base - 1)
    } else {
        code(KINDS, a.kind.key(), 1, 127)
    }
}
