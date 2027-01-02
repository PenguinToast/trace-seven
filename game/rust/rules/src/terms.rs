//! Rules terms for a single authenticated action. Presentation and advance
//! instructions share the same prices, restrictions and physical targets.
//! None of these values belongs in a player-visible checkpoint.
mod answer;
pub(crate) use answer::AccessOffer;
pub use answer::{AccessReply, DeclineScope, Reply, ReplyValue};
mod bid;
pub use bid::{Bid, Contest};
mod click;
mod cost;
pub use cost::{ActivationCost, CardPayment};
mod encounter;
mod grip;
mod modes;
mod offer;
pub(crate) use offer::InstallReview;
pub use offer::{Activation, ExecutionTerms};
mod names;
pub use names::{AccessKind, OfferKind, PickPurpose, RowAction};
mod pick;
mod price;
mod repeat;
pub use price::{HandCost, PriceQuote};
mod target;
pub use encounter::{BreakCost, BreakQuote, BreakRate, BreakTerms, FullBreakTerms};
pub use grip::{GripFollow, GripPump};
pub use target::{BoundTarget, ClickTarget};
#[cfg(test)]
mod tests;
use crate::{Action, Game, Phase, Piece, definition, run};
pub use click::{ClickTerms, ServerInstall, ServerQuote};
use serde::Serialize;
use trace7_cards::{Ability, Cost, ability::Encounter};

/// Resolve a stable ability ID against the text currently on a card. An
/// action, its costs and its effects still belong to the physical source.
/// This is a lookup in the parent position, never another saved copy of text.
pub struct PrintedAbility {
    pub print: crate::PrintId,
    pub definition: &'static trace7_cards::Definition,
    pub ability: &'static Ability,
}

impl Game {
    pub fn printed_ability(&self, source: &Piece, index: usize) -> Option<PrintedAbility> {
        let print = self.ability_print(source);
        let definition = definition(print)?;
        Some(PrintedAbility {
            print,
            definition,
            ability: definition.ability(index)?,
        })
    }
}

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

/// The role of this activation, distinct from an explicit printed mode.
/// A strength payment may place counters instead of changing strength
/// immediately and may also quote a follow-up break.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum DynamicAbility {
    Pump,
    Break,
}

/// Why an otherwise legal action should (or should not) count for advance
/// instructions. A player may always take these actions manually. The view
/// can promote any of them without changing this decision.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Priority {
    #[default]
    Ordinary,
    NoCurrentBenefit,
    DuplicateBreak,
    Warning,
}

impl Priority {
    fn for_effect(useful: bool) -> Self {
        if useful {
            Self::Ordinary
        } else {
            Self::NoCurrentBenefit
        }
    }

    fn signed_flag<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(*self != Self::Ordinary)
    }
}

#[derive(Default, Debug, Serialize)]
pub struct ActionTerms {
    /// Authenticated by offer_terms through click_terms. Bind the resolved
    /// consequence alongside its price, including any post-search effects.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub breach: Option<trace7_cards::selection::breach::Quote>,
    /// A classification of existing terms, not another price or effect.
    #[serde(skip)]
    pub dynamic_ability: Option<DynamicAbility>,
    /// Effective lifetime in this position. Never a client commitment.
    #[serde(skip)]
    pub boost_duration: Option<run::BoostDuration>,
    /// Live ice for an optional break following this boost, if available.
    #[serde(skip)]
    pub combined_target: Option<crate::Uid>,
    pub credits: Option<i16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price: Option<Box<PriceQuote>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hq_cost: Option<Box<price::HandCost>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grip_pump: Option<Box<GripPump>>,
    pub clicks: Option<u8>,
    #[serde(rename = "secondary", serialize_with = "Priority::signed_flag")]
    pub priority: Priority,
    pub early_answer: bool,
    ability: Option<Cost>,
    mode: Option<&'static str>,
    activation: bool,
    pub breaks: Option<encounter::BreakTerms>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_break: Option<Box<FullBreakTerms>>,
}

impl ActionTerms {
    /// The effective activation cost, including non-credit payments such
    /// as consuming counters or trashing the source.
    pub fn ability_cost(&self) -> Option<Cost> {
        self.ability
    }

    pub fn trash_from_hq(&self) -> Option<usize> {
        self.hq_cost.as_deref().map(HandCost::count)
    }

    /// A pass covers useful priority actions and never an early trigger answer.
    pub fn counts_for_priority(&self) -> bool {
        self.priority == Priority::Ordinary && !self.early_answer
    }

    /// Only a printed ability or a rez may be prepared. A single
    /// subroutine permits an ordinary activation, never a batch answer.
    pub fn preparable(&self, game: &Game) -> bool {
        self.activation
            && self.counts_for_priority()
            && (self.breaks.is_none() || game.run.as_ref().is_some_and(|r| r.subs.len() == 1))
    }
}

impl Game {
    pub fn early_answer(&self, action: &Action) -> bool {
        if self.prevention.is_some() && self.funding.is_none() {
            return false;
        }
        use run::Choice;
        (matches!(self.phase, Phase::Start | Phase::End | Phase::Action)
            && matches!(
                action,
                Action::CorpChoice(_) | Action::Answer(_) | Action::Runner(_) | Action::Select(_)
            )
            && self.start_question().is_some_and(|q| {
                let mut offers = Vec::new();
                q.options(self, &mut offers);
                offers.contains(action)
            }))
            || (matches!(
                action,
                Action::Answer(_)
                    | Action::Encounter(
                        Choice::Redirect(_) | Choice::Pay(_) | Choice::Spend(_) | Choice::EndRun
                    )
            ) && run::early(self).is_some())
    }

    pub fn threat_offer(&self) -> Option<trace7_cards::orders::ThreatOffer> {
        let crate::Effect::Corp(effect) = self.prompt?.effect else {
            return None;
        };
        effect.threat_offer()
    }

    pub fn action_terms(&self, action: &Action) -> ActionTerms {
        let mut t = ActionTerms {
            early_answer: self.early_answer(action),
            ..Default::default()
        };
        if let Some(quote) = self.breach_quote(action) {
            t.credits = quote.outcome.credits();
            t.clicks = quote.outcome.clicks();
            t.breach = Some(quote);
            return t;
        }
        if let Some((credits, clicks)) = self.granted_price(action) {
            t.credits = credits;
            t.clicks = Some(clicks);
            return t;
        }
        match action {
            Action::Answer(true) => {
                t.breaks = self.offered_break();
                t.credits = t
                    .breaks
                    .as_ref()
                    .map(|q| q.rate.credits)
                    .or_else(|| self.threat_offer().map(|offer| offer.credits));
            }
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
                    && let Some(text) = self.printed_ability(p, *index)
                {
                    self.activation_terms(p, p.uid, text.ability, &mut t);
                }
            }
            Action::Rez { uid, cost } => {
                t.price = self
                    .piece(*uid)
                    .and_then(|p| self.rez_quote(p))
                    .filter(|q| !q.parts.is_empty() && q.paid == *cost)
                    .map(Box::new);
                t.credits = Some(*cost);
                t.activation = true;
            }
            Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(n)) => {
                t.credits = match self.prompt.map(|p| p.effect) {
                    Some(crate::Effect::Corp(trace7_cards::CorpEffect::Orders(
                        trace7_cards::Orders::SpendToBoost,
                    ))) => Some(*n),
                    _ => crate::corp_extra::orders::runner_payment(self, *n).map(|(_, cost)| cost),
                };
            }
            Action::Encounter(c) => self.encounter_terms(*c, &mut t),
            Action::Advance(_) => t.credits = Some(1),
            Action::Trash { uid, rate } => {
                let (minimum, full) = self.resource_trash_prices();
                t.credits = Some(match rate {
                    crate::TrashRate::Minimum => minimum,
                    crate::TrashRate::Full => full,
                });
                t.hq_cost = self
                    .piece(*uid)
                    .and_then(|p| self.hand_cost(p))
                    .map(Box::new);
            }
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

    pub fn play_warning(
        &self,
        p: &Piece,
        d: &trace7_cards::Definition,
    ) -> Option<trace7_cards::Warning> {
        use trace7_cards::Warning;
        let g = self;
        match d.warning {
            Some(Warning::NoScoredPoints) if g.this_turn.scored_points == 0 => d.warning,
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

    fn activation_terms(&self, p: &Piece, from: crate::Uid, a: &Ability, t: &mut ActionTerms) {
        t.activation = !a.is_expend();
        let cost = self.break_ability_cost(a);
        t.ability = Some(cost);
        t.mode = a.mode.and_then(|m| m.id);
        let amount = ActivationCost::printed(cost);
        t.clicks = amount.clicks;
        t.credits = amount.credits;
        t.boost_duration = self.ability_boost_duration(p.uid, from, a);
        if let Some(pump) = a.pump {
            t.dynamic_ability = Some(DynamicAbility::Pump);
            let terms = self.ability_pump_terms(p, pump);
            t.priority = terms.priority;
            t.grip_pump = terms.grip;
        }
        if self.ability_warning(p, a).is_some() {
            t.priority = Priority::Warning;
        }
        if let Some(per) = a.encounter().and_then(Encounter::break_limit)
            && let Some(run) = &self.run
            && run.ice.is_some()
        {
            let plan = run::tool_plan(self, p, a);
            let mut quote = self.break_terms(
                run,
                p.uid,
                plan.as_ref()
                    .map_or_else(|| per.capacity(run.subs.len()), |plan| plan.max),
            );
            quote.rate = BreakRate {
                per,
                credits: t.credits.unwrap_or_default(),
                payment: plan.map(|p| p.payment).unwrap_or_default(),
                ability: Some(cost),
                ..Default::default()
            };
            t.breaks = Some(quote);
        }
    }
}
