//! Earlier puzzle scripts could contain two consecutive paid-row selections
//! where the last row is now mandatory. Consume that redundant answer only
//! when the current action actually broke both authorized rows together.
use super::{Command, ManualMatch, Step, Value};
use serde::Deserialize;
use trace7_live::manual::{Action, RowId, RunChoice, Side};

pub(super) struct Pair([RowId; 2]);

impl Pair {
    pub(super) fn offered(
        game: &ManualMatch,
        step: &Step,
        index: usize,
        following: Option<&Value>,
    ) -> Option<Self> {
        let plain_break = |s: &Step| {
            s.actor == Side::Runner
                && s.bundle.is_none()
                && s.resume_timing.is_none()
                && s.credits.is_none()
                && s.clicks.is_none()
                && matches!(&s.command, Command::Subroutine { effect, .. } if effect == "break")
        };
        if !plain_break(step) {
            return None;
        }
        let next = Step::deserialize(following?).ok()?;
        if !plain_break(&next) {
            return None;
        }
        let run = game.trusted_game().run.as_ref()?;
        let row = |slot| {
            let Action::Encounter(RunChoice::Sub(i)) = game.menu(Side::Runner).get(slot)? else {
                return None;
            };
            run.row_id(*i)
        };
        let pair = [
            row(index)?,
            row(super::menu::Menu::new(game, Side::Runner)?.index(&next)?)?,
        ];
        (pair[0] != pair[1]).then_some(Self(pair))
    }

    pub(super) fn completed(self, game: &ManualMatch) -> bool {
        let Some(run) = &game.trusted_game().run else {
            return false;
        };
        let cause = |id| {
            let sub = run.subs.get(run.row_index(id)?)?;
            sub.broken.then_some(sub.by).flatten()
        };
        matches!(self.0.map(cause), [Some(a), Some(b)] if a == b)
    }
}

/// The earliest printed books omitted automatic payments and one install.
/// Recover those instructions only for an exact first-party edition. A draft,
/// an edited puzzle or an unknown ID must still validate its own commands.
pub(in crate::native::matches::puzzles) fn catalog(p: &Value) -> &Value {
    use std::sync::OnceLock;
    static BOOKS: OnceLock<Vec<Value>> = OnceLock::new();
    let timing = trace7_live::manual::CURRENT_TIMING as u64;
    let Some(version) = p
        .get("solutionVersion")
        .map_or(Some(1), Value::as_u64)
        .filter(|v| (1..timing).contains(v))
    else {
        return p;
    };
    let books = BOOKS.get_or_init(|| {
        [
            include_str!("../../../../../../../puzzles/catalog.json"),
            include_str!("../../../../../../../puzzles/expansion.json"),
        ]
        .into_iter()
        .flat_map(|s| serde_json::from_str::<Vec<Value>>(s).expect("validated puzzle catalog"))
        .collect()
    });
    let Some(seed) = books.iter().find(|s| s["id"] == p["id"]) else {
        return p;
    };
    // The published book can predate the writer. Its omitted-step
    // compatibility applies only to editions older than that book.
    if seed["solutionVersion"]
        .as_u64()
        .is_none_or(|edition| version >= edition || edition > timing)
    {
        return p;
    }
    let mut old = p.clone();
    old["solutionVersion"] = seed["solutionVersion"].clone();
    if old == *seed {
        return seed;
    }
    let auto_payment = p.get("solutionVersion").is_none()
        && matches!(p["id"].as_str(), Some("service-entrance" | "leapfrog"))
        && p["moves"]
            .as_array()
            .is_some_and(|ms| ms.iter().all(|m| m["kind"] != "pay"));
    let auto_program = p["id"] == "leapfrog" && version < 6;
    if !auto_payment && !auto_program {
        return p;
    }
    let mut previous = seed.clone();
    previous["moves"].as_array_mut().unwrap().retain(|m| {
        !(auto_payment && m["kind"] == "pay"
            || auto_program && m["kind"] == "install" && m["card"]["id"] == "flux_capacitor")
    });
    if previous == old { seed } else { p }
}

/// A handful of legacy scripts were addressed by the old message key.
/// Only compute this adapter when no semantic decision address matches.
pub(in super::super) fn legacy_question(game: &ManualMatch) -> Option<String> {
    let v = game.view(game.trusted_game().side)?;
    v["promptMessage"]["key"].as_str().map(str::to_owned)
}

/// Prior to solution format 6, an install granted during a run could be
/// omitted between the grant and its host selection. An explicit zero-price
/// command restores the missing link. It must validate against today's offers
/// like any authored command, including duplicate-copy checks.
pub(super) fn moves<'a>(def: &Value, steps: &'a [Value]) -> std::borrow::Cow<'a, [Value]> {
    use std::borrow::Cow;
    if !def
        .get("solutionVersion")
        .map_or(Some(1), Value::as_u64)
        .is_some_and(|v| (1..6).contains(&v))
    {
        return Cow::Borrowed(steps);
    }
    let mut out = Vec::new();
    for (i, pair) in steps.windows(2).enumerate() {
        let prior = &pair[0];
        let at = &pair[1];
        if prior["actor"] != "runner"
            || at["actor"] != "runner"
            || prior["kind"] != "ability"
            || at["kind"] != "select"
            || at["purpose"] != "hostOnIce"
            || !at["source"]["id"].is_string()
        {
            continue;
        }
        out.push((
            i + 1,
            serde_json::json!({"actor":"runner","kind":"install","card":at["source"],"credits":0}),
        ));
    }
    if out.is_empty() {
        return Cow::Borrowed(steps);
    }
    let mut moves = steps.to_vec();
    for (i, command) in out.into_iter().rev() {
        moves.insert(i, command);
    }
    Cow::Owned(moves)
}
