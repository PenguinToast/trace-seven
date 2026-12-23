//! Rules terms for a single authenticated action. Presentation and advance
//! instructions share the same prices, restrictions and physical targets.
//! None of these values belongs in a player-visible checkpoint.
mod click;
mod encounter;
mod grip;
mod modes;
mod offer;
mod target;
pub use encounter::BreakTerms;
pub use grip::{GripFollow, GripPump};
pub use target::{BoundTarget, ClickTarget};
#[cfg(test)]
mod tests;
use crate::{Action, Effect, Game, Phase, Piece, definition, run, runner};
pub use click::ClickTerms;
use serde::Serialize;
use trace7_cards::{Ability, Cost, ability::Encounter};

/// Revalidate a frozen set of alternatives without giving display order
/// any authority. The usual unchanged path allocates nothing. If a source
/// moves, consume each remaining offer once so duplicates cannot stand in
/// for a missing payment account or changed option.
pub(crate) fn same_offers<T: Eq>(quoted: &[T], current: impl IntoIterator<Item = T>) -> bool {
    let mut current = current.into_iter();
    for (index, expected) in quoted.iter().enumerate() {
        let Some(offer) = current.next() else {
            return false;
        };
        if offer == *expected {
            continue;
        }
        let mut remaining = quoted[index..].iter().collect::<Vec<_>>();
        for offer in std::iter::once(offer).chain(current) {
            let Some(i) = remaining.iter().position(|&item| item == &offer) else {
                return false;
            };
            remaining.swap_remove(i);
        }
        return remaining.is_empty();
    }
    current.next().is_none()
}

#[derive(Default, Debug, Serialize)]
pub struct ActionTerms {
    pub credits: Option<i16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grip_pump: Option<Box<GripPump>>,
    pub clicks: Option<u8>,
    pub secondary: bool,
    pub early_answer: bool,
    ability: Option<Cost>,
    mode: Option<&'static str>,
    activation: bool,
    breaks: Option<encounter::BreakTerms>,
}

impl ActionTerms {
    pub(crate) fn has_break_quote(&self) -> bool {
        self.breaks.is_some()
    }

    /// Only a printed ability or a rez may be prepared. A single
    /// subroutine permits an ordinary activation, never a batch answer.
    pub fn preparable(&self, game: &Game) -> bool {
        self.activation
            && !self.secondary
            && !self.early_answer
            && (self.breaks.is_none() || game.run.as_ref().is_some_and(|r| r.subs.len() == 1))
    }
}

impl Game {
    pub fn early_answer(&self, action: &Action) -> bool {
        if self.prevention.is_some() && self.funding.is_none() {
            return false;
        }
        use run::Choice;
        (matches!(self.phase, Phase::Start | Phase::End)
            && matches!(
                action,
                Action::CorpChoice(_)
                    | Action::Answer(_)
                    | Action::Runner(runner::Choice::Assign(_))
            )
            && self.start_question().is_some())
            || (matches!(
                action,
                Action::Answer(_)
                    | Action::Encounter(
                        Choice::Redirect(_) | Choice::Pay(_) | Choice::Spend(_) | Choice::EndRun
                    )
            ) && run::early(self).is_some())
    }

    pub fn action_terms(&self, action: &Action) -> ActionTerms {
        let mut t = ActionTerms {
            early_answer: self.early_answer(action),
            ..Default::default()
        };
        match action {
            Action::Install { cost, .. } => t.credits = Some(*cost),
            Action::Play { uid, cost } => {
                if let Some(p) = self.piece(*uid) {
                    t.clicks = Some(self.play_clicks(p.id));
                    if !definition(p.id).is_some_and(|d| d.variable_play_cost()) {
                        t.credits = Some(*cost);
                    }
                }
            }
            Action::Ability { uid, index } => {
                if let Some(p) = self.piece(*uid)
                    && let Some(a) =
                        definition(self.ability_print(p)).and_then(|d| d.ability(*index))
                {
                    self.activation_terms(p, a, &mut t);
                    t.secondary |= self.ability_warning(p, a).is_some();
                }
            }
            Action::Rez { cost, .. } => {
                t.credits = Some(*cost);
                t.activation = true;
            }
            Action::Encounter(c) => self.encounter_terms(*c, &mut t),
            Action::Advance(_) => t.credits = Some(1),
            Action::Trash(uid) => t.credits = Some(self.resource_trash_cost(*uid)),
            Action::Run(id) => {
                if let Some(site) = self.server(id) {
                    let cost = run::fees::basic(self, site);
                    t.credits = Some(cost.credits);
                    t.clicks = Some(cost.clicks.saturating_add(1));
                }
            }
            Action::RemoveTag => t.credits = Some(self.remove_tag_price()),
            Action::Purge => t.clicks = Some(3),
            _ => {}
        }
        t
    }

    pub fn run_warning(&self, d: &trace7_cards::Definition) -> Option<run::fees::RunWarning> {
        use run::fees::RunWarning;
        d.play.iter().rev().find_map(|e| {
            let Effect::StartRun(spec) = e else {
                return None;
            };
            if let Some((_, reason)) = self.prohibited_runs(spec.target).next() {
                return Some(reason);
            }
            match spec.target {
                trace7_cards::Target::Protected => Some(RunWarning::NoProtectedServer),
                trace7_cards::Target::WithUnrezzedIce | trace7_cards::Target::Remote => {
                    Some(RunWarning::NoAffordableServer)
                }
                _ => None,
            }
        })
    }
    pub fn play_warning(
        &self,
        p: &Piece,
        d: &trace7_cards::Definition,
    ) -> Option<trace7_cards::Warning> {
        use trace7_cards::Warning;
        let g = self;
        match d.warning {
            Some(Warning::NoScoredPoints) if g.scored_points == 0 => d.warning,
            Some(Warning::NoInstallFromHq) => {
                let spec = crate::corp_extra::orders::install::terms(g, p.uid);
                (!g.corp.hand.iter().any(|card| {
                    card.uid != p.uid && crate::corp_extra::orders::install::eligible(g, spec, card)
                }))
                .then_some(Warning::NoInstallFromHq)
            }
            Some(Warning::NoPreviousInstall) if g.installed().all(|q| q.installed == g.serial) => {
                d.warning
            }
            Some(Warning::NoProgramOrHardware)
                if g.installed_hardware_or_programs().next().is_none() =>
            {
                d.warning
            }
            _ => None,
        }
    }

    fn activation_terms(&self, p: &Piece, a: &Ability, t: &mut ActionTerms) {
        t.activation = !matches!(a.cost, Cost::Expend { .. });
        let cost = self.break_ability_cost(a);
        t.ability = Some(cost);
        t.mode = a.mode.and_then(|m| m.id);
        t.clicks = a.cost.clicks();
        t.credits = match cost {
            Cost::Pay(n)
            | Cost::Stealth(n)
            | Cost::TrashAndPay(n)
            | Cost::ClickAndPay(n)
            | Cost::ClickThenPay(n)
            | Cost::Expend { credits: n, .. } => Some(n),
            _ => None,
        };
        if let Some(pump) = (a.quote)(self.ability_counters(p)).pump {
            let terms = self.ability_pump_terms(p, pump);
            t.secondary = terms.secondary;
            t.grip_pump = terms.grip;
        }
        if let Some(
            Encounter::BreakType { count, .. }
            | Encounter::Break { count, .. }
            | Encounter::Interface(count),
        ) = a.encounter()
            && let Some(run) = &self.run
            && run.ice.is_some()
        {
            let max = run::tool_plan(self, p, a)
                .filter(|plan| plan.payment.counter().is_some())
                .map_or(usize::from(count), |plan| plan.max);
            t.breaks = Some(self.break_terms(run, p.uid, max));
        }
    }
}
