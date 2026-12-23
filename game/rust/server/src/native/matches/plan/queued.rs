//! A queued click is private intent for the next action window. Only the
//! passes and the eventual ordinary click enter the authenticated timeline.
//! Rebuild offers from the two passes instead of saving any board or menu.
use super::super::{Match, board, hints, signing_key};
use super::{Action, Choice, INVALID, ManualMatch, Phase, Plan, Request, Result, Side, Submission};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use subtle::ConstantTimeEq;
use trace7_entropy::tag;
use trace7_live::manual::view;

const FIELD: &str = "nextAction";
const MISSING: &str = "That next action is unavailable.";

#[derive(Serialize, Deserialize)]
struct Intent {
    side: Side,
    head: i32,
    key: String,
    plan: Plan,
}

fn pass(game: &ManualMatch, side: Side) -> Option<usize> {
    let state = game.trusted_game();
    if state.window() != Some("response") || state.run.is_some() {
        return None;
    }
    game.menu(side).iter().position(|a| *a == Action::Continue)
}

// Both first and last priority are ordinary Response windows. Passing here
// may not enter any other decision, including a payment, trigger or run.
fn after_passes(game: &ManualMatch, side: Side, waiting: bool) -> Option<ManualMatch> {
    let state = game.trusted_game();
    if state.phase != Phase::Response
        || state.window() != Some("response")
        || state.active != side
        || state.passed != waiting
        || state.side != if waiting { side.other() } else { side }
    {
        return None;
    }
    let mut preview = game.clone();
    if !waiting {
        let i = pass(&preview, side)?;
        preview.apply(side, preview.revision(), i).ok()?;
    }
    let i = pass(&preview, side.other())?;
    preview.apply(side.other(), preview.revision(), i).ok()?;
    let state = preview.trusted_game();
    (state.side == side && state.phase == Phase::Action && state.run.is_none()).then_some(preview)
}

// Bind the physical action, price and target set, excluding wording and menu
// position. Only a fresh offer from the exact original head may start a plan.
fn quote(m: &Match, head: i32, side: Side, action: &Action, offer: &Value) -> String {
    let terms = serde_json::to_vec(&(
        action,
        &offer["creditCost"],
        &offer["clickCost"],
        &offer["serverInstall"],
        &offer["runTargets"],
        &offer["iceHosts"],
        &offer["rigHosts"],
        &offer["discardCount"],
        &offer["replaces"],
        &offer["installCost"],
        &offer["programTargets"],
    ))
    .expect("typed click terms");
    let hash = tag(
        signing_key(),
        b"next",
        &[
            m.id.as_bytes(),
            &m.branch.to_be_bytes(),
            &head.to_be_bytes(),
            side.name().as_bytes(),
            &terms,
        ],
    );
    format!("next/{head}.{}", URL_SAFE_NO_PAD.encode(hash))
}

impl Intent {
    fn find(&self, m: &Match, game: &ManualMatch) -> Option<(Choice, Value)> {
        let mut candidates = game
            .menu(self.side)
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                let offer = view::action(game.trusted_game(), a);
                let key = quote(m, self.head, self.side, a, &offer);
                bool::from(key.as_bytes().ct_eq(self.key.as_bytes())).then_some((i, offer))
            });
        let (i, offer) = candidates.next()?;
        if candidates.next().is_some() {
            return None;
        }
        let choice = Choice::planned(game, self.side, i, self.plan.clone()).ok()?;
        // Install, review and discard plans must be valid both at submission
        // and again before execution. Never reject the other seat's pass
        // because a private selection became stale.
        if !matches!(self.plan, Plan::Single | Plan::Target(_)) {
            Choice {
                index: i,
                plan: self.plan.clone(),
            }
            .apply(&mut game.clone(), self.side, &offer)
            .ok()?;
        }
        Some((choice, offer))
    }
}

impl Request<'_> {
    pub(in super::super) fn start(
        self,
        m: &mut Match,
        game: &ManualMatch,
        side: Side,
    ) -> Result<Choice> {
        if !self.key.starts_with("next/") {
            return self.resolve(m, game, side);
        }
        let Submission::Direct(
            plan @ (Plan::Single
            | Plan::Discards(_)
            | Plan::Install(_)
            | Plan::Review(_)
            | Plan::Target(_)),
        ) = self.submission
        else {
            return Err(MISSING.into());
        };
        if !m.allow_turn_pass() || m.rewind.is_some() || m.settings.contains_key(FIELD) {
            return Err(MISSING.into());
        }
        let preview = after_passes(game, side, false).ok_or(MISSING)?;
        let intent = Intent {
            side,
            head: m.head,
            key: self.key.into(),
            plan,
        };
        intent.find(m, &preview).ok_or(MISSING)?;
        let index = pass(game, side).ok_or(MISSING)?;
        m.settings.insert(
            FIELD.into(),
            serde_json::to_value(intent).map_err(|_| INVALID)?,
        );
        Ok(index.into())
    }
}

impl Match {
    fn queued(&self) -> Option<Intent> {
        Intent::deserialize(self.settings.get(FIELD)?).ok()
    }

    pub(in super::super) fn cancel_click(&mut self, side: Side, key: &str) -> Result<()> {
        let explicit = key == "next/cancel";
        if explicit || matches!(key, "hold" | "windows") || key.starts_with("stop/response/") {
            if self.queued().is_some_and(|q| q.side == side) {
                self.settings.remove(FIELD);
            } else if explicit {
                return Err("No action is waiting.".into());
            }
        }
        Ok(())
    }

    pub(in super::super) fn expose_clicks(&self, game: &ManualMatch, side: Side, out: &mut Value) {
        if self.rewind.is_some() || self.winner.is_some() || !self.allow_turn_pass() {
            return;
        }
        if let Some(q) = self.queued() {
            if q.side == side
                && let Some(preview) = after_passes(game, side, true)
                && let Some((_, mut offer)) = q.find(self, &preview)
            {
                offer["key"] = q.key.into();
                out["nextAction"] = offer;
            }
            return;
        }
        let Some(preview) = after_passes(game, side, false) else {
            return;
        };
        let mut rows = Vec::new();
        for action in preview.menu(side) {
            let mut offer = view::action(preview.trusted_game(), action);
            offer["key"] = quote(self, self.head, side, action, &offer).into();
            rows.push(offer);
        }
        if !rows.is_empty() {
            let mut click_view = board::view(&preview, side);
            click_view["actions"] = Value::Array(rows);
            if let Some(hints) = hints::explain(&click_view, preview.trusted_game()) {
                out["nextUnavailable"] = hints;
            }
            out["nextActions"] = click_view["actions"].take();
        }
    }

    pub(super) fn after_pass(
        &mut self,
        game: &ManualMatch,
        passed: bool,
    ) -> Option<(Side, Choice)> {
        let q = self.queued()?;
        let state = game.trusted_game();
        let same = passed && self.winner.is_none() && state.run.is_none() && state.active == q.side;
        if same && state.side == q.side.other() && state.passed && pass(game, state.side).is_some()
        {
            return None;
        }
        self.settings.remove(FIELD);
        if !same || state.side != q.side || state.phase != Phase::Action {
            return None;
        }
        let (choice, _) = q.find(self, game)?;
        Some((q.side, choice))
    }
}
