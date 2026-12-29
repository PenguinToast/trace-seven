//! A queued click is private intent for the next action window. Only the
//! passes and the eventual ordinary click enter the authenticated timeline.
//! Rebuild offers from the two passes instead of saving any board or menu.
use super::super::{Match, board, hints, signing_key, timing::Offer};
use super::{Action, Choice, ManualMatch, Plan, Request, Result, Side, Submission, Target};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use subtle::ConstantTimeEq;
use trace7_entropy::tag;
use trace7_live::manual::priority::PaidWindow;
use trace7_live::manual::{Phase, view};

const MISSING: &str = "That next action is unavailable.";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in super::super) struct Intent {
    side: Side,
    head: i32,
    key: String,
    plan: Click,
}

/// Even a stored command can only carry an action-window plan. Other
/// selections bind to the immediate menu and cannot survive a pass.
#[derive(Serialize, Deserialize)]
enum Click {
    Single,
    Discards(Vec<String>),
    Install(Vec<String>),
    Review(Option<String>),
    Target(Target),
}

impl Click {
    fn plan(&self) -> Plan {
        match self {
            Self::Single => Plan::Single,
            Self::Discards(ids) => Plan::Discards(ids.clone()),
            Self::Install(ids) => Plan::Install(ids.clone()),
            Self::Review(target) => Plan::Review(target.clone()),
            Self::Target(target) => Plan::Target(target.clone()),
        }
    }
}

fn pass(game: &ManualMatch, side: Side) -> Option<usize> {
    let state = game.trusted_game();
    if state.paid_window() != Some(PaidWindow::Response) || state.run.is_some() {
        return None;
    }
    game.menu(side).iter().position(|a| *a == Action::Continue)
}

// Both first and last priority are ordinary Response windows. Passing here
// may not enter any other decision, including a payment, trigger or run.
fn after_passes(game: &ManualMatch, side: Side, waiting: bool) -> Option<ManualMatch> {
    let state = game.trusted_game();
    if state.phase != Phase::Response
        || state.paid_window() != Some(PaidWindow::Response)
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
fn quote(m: &Match, head: i32, side: Side, game: &ManualMatch, action: &Action) -> String {
    let offer = Offer::new(game.trusted_game(), action);
    let hash = tag(
        signing_key(),
        b"next",
        &[
            m.id.as_bytes(),
            &m.branch.to_be_bytes(),
            &head.to_be_bytes(),
            side.name().as_bytes(),
            offer.bytes(),
        ],
    );
    format!("next/{head}.{}", URL_SAFE_NO_PAD.encode(hash))
}

impl Intent {
    fn find(&self, m: &Match, game: &ManualMatch) -> Option<Choice> {
        let mut candidates = game
            .menu(self.side)
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                let key = quote(m, self.head, self.side, game, a);
                bool::from(key.as_bytes().ct_eq(self.key.as_bytes())).then_some(i)
            });
        let i = candidates.next()?;
        if candidates.next().is_some() {
            return None;
        }
        let choice = Choice::planned(game, self.side, i, self.plan.plan()).ok()?;
        // Install, review and discard plans must be valid both at submission
        // and again before execution. Never reject the other seat's pass
        // because a private selection became stale.
        if !matches!(self.plan, Click::Single | Click::Target(_)) {
            Choice {
                index: i,
                plan: self.plan.plan(),
            }
            .apply(&mut game.clone(), self.side)
            .ok()?;
        }
        Some(choice)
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
        let plan = match self.submission {
            Submission::Direct(Plan::Single) => Click::Single,
            Submission::Direct(Plan::Discards(ids)) => Click::Discards(ids),
            Submission::Direct(Plan::Install(ids)) => Click::Install(ids),
            Submission::Direct(Plan::Review(target)) => Click::Review(target),
            Submission::Direct(Plan::Target(target)) => Click::Target(target),
            _ => return Err(MISSING.into()),
        };
        if !m.allow_turn_pass() || m.rewind.is_some() || m.next_action.is_some() {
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
        m.next_action = Some(intent);
        Ok(index.into())
    }
}

impl Match {
    pub(in super::super) fn queued_for(&self, side: Side) -> bool {
        self.next_action.as_ref().is_some_and(|q| q.side == side)
    }

    pub(in super::super) fn cancel_click(&mut self, side: Side, key: &str) -> Result<()> {
        let explicit = key == "next/cancel";
        if explicit || matches!(key, "hold" | "windows") || key.starts_with("stop/response/") {
            if self.queued_for(side) {
                self.next_action = None;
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
        if let Some(q) = &self.next_action {
            if q.side == side
                && let Some(preview) = after_passes(game, side, true)
                && let Some(choice) = q.find(self, &preview)
            {
                let mut offer =
                    view::action(preview.trusted_game(), &preview.menu(side)[choice.index]);
                offer["key"] = q.key.as_str().into();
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
            offer["key"] = quote(self, self.head, side, &preview, action).into();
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
        let q = self.next_action.as_ref()?;
        let state = game.trusted_game();
        let same = passed && self.winner.is_none() && state.run.is_none() && state.active == q.side;
        if same && state.side == q.side.other() && state.passed && pass(game, state.side).is_some()
        {
            return None;
        }
        let q = self.next_action.take()?;
        if !same || state.side != q.side || state.phase != Phase::Action {
            return None;
        }
        let choice = q.find(self, game)?;
        Some((q.side, choice))
    }
}

#[cfg(test)]
fn queue_match() -> Match {
    use serde_json::json;
    crate::native::KEY.get_or_init(|| [42; 32]);
    serde_json::from_value(json!({
        "id":"cash","title":"Cash out","seed":"seed","at":10,"room":"abc",
        "revision":7,"branch":1,"head":7,"score":{},"seats":crate::native::matches::test_seats()
    }))
    .unwrap()
}

#[cfg(test)]
#[test]
fn a_queued_install_survives_reordered_destinations_but_expires_on_an_ice_price_change() {
    use Side::Corp;
    use serde_json::json;
    let m = queue_match();
    let after = |server: &str| {
        let game = ManualMatch::from_puzzle(&json!({
            "id":"ice","side":"corp","clicks":3,"target":{"kind":"points"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"hand":["palisade"],"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":["sure_gamble"]},
            "servers":[{"id":server,"ice":["enigma"]}]
        })).unwrap();
        after_passes(&game, Corp, false).unwrap()
    };
    let old = after("rd");
    let moved = after("hq");
    let action = Action::Install {
        uid: old.trusted_game().corp.hand[0].uid,
        server: Some("hq".into()),
        cost: 0,
    };
    let mut intent = Intent {
        side: Corp,
        head: m.head,
        key: quote(&m, m.head, Corp, &old, &action),
        plan: Click::Single,
    };
    let mut menu = old.menu(Corp).to_vec();
    menu.reverse();
    let selected = menu
        .iter()
        .find(|a| quote(&m, m.head, Corp, &old, a) == intent.key)
        .unwrap();
    assert_eq!(selected, &action);
    assert_eq!(
        &old.menu(Corp)[intent.find(&m, &old).unwrap().index],
        selected
    );
    assert!(moved.menu(Corp).contains(&Action::Install {
        uid: old.trusted_game().corp.hand[0].uid,
        server: Some("hq".into()),
        cost: 1
    }));
    assert!(intent.find(&m, &moved).is_none());
    intent.key = format!(
        "next/{}.PXzIHvfxNVsGjatqsvS5XSsa6q_M2TvfGGWouFdISrY",
        m.head
    );
    assert!(intent.find(&m, &old).is_none());
    assert!(intent.find(&m, &moved).is_none());
}

#[cfg(test)]
#[test]
fn a_queued_cash_out_is_cancelled_if_the_same_ability_would_do_more_damage() {
    use Side::Corp;
    use serde_json::json;
    let m = queue_match();
    let after = |power: u8| {
        let game = ManualMatch::from_puzzle(&json!({
            "id":"cash","side":"corp","target":{"kind":"points"},"clicks":3,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":["sure_gamble","sure_gamble"]},
            "servers":[{"id":"remote1","root":[{"id":"prana_condenser","rezzed":true,"counters":{"power":power}}]}]
        })).unwrap();
        after_passes(&game, Corp, false).unwrap()
    };
    let one = after(1);
    let two = after(2);
    let source = one.trusted_game().server("remote1").unwrap().root[0].uid;
    let action = one
        .menu(Corp)
        .iter()
        .find(|a| matches!(a, Action::Ability { uid, .. } if *uid == source))
        .unwrap();
    assert!(two.menu(Corp).contains(action));
    let q = Intent {
        side: Corp,
        head: m.head,
        key: quote(&m, m.head, Corp, &one, action),
        plan: Click::Single,
    };
    assert_eq!(&one.menu(Corp)[q.find(&m, &one).unwrap().index], action);
    assert!(q.find(&m, &two).is_none());
}
