//! Turn income depends only on public hand sizes, balances and the source's bank.
//! A forecast can inspect these printed steps but never run a callback.
use super::Income;
use crate::behavior::{Actions, Count, Result};
use crate::orders::{Reordered, Rule};
use crate::reactions::Condition;
use crate::{
    CorpEffect, Definition, Effect, Event, Orders, Trigger, TriggerCallback, TurnQuestion,
};
use trace7_catalog::Side;

#[derive(Clone, Copy, Debug)]
pub struct Counts {
    pub hq: usize,
    pub grip: usize,
    pub hosted: i64,
}

#[derive(Clone, Copy, Debug)]
pub enum Payout {
    /// The whole payment is guaranteed. Additional consequences are decided
    /// against the balance immediately before it was collected.
    Fixed {
        credits: i16,
        after: fn(&mut dyn Actions, i16) -> Result,
    },
    Conditional(fn(Counts) -> &'static [Effect]),
    /// Runner reward determined by the Corp's balance at turn start.
    Runner(fn(i16) -> Option<Effect>),
}

impl Payout {
    pub(crate) const fn trigger(self) -> Trigger {
        Income::TurnStart(self).on(Event::TurnStarted)
    }

    pub(super) fn apply(self, g: &mut dyn Actions) -> Result {
        let stats = g.context().stats;
        match self {
            Self::Fixed { credits, after } => {
                g.gain(Side::Corp, credits)?;
                after(g, stats.corp_credits)
            }
            Self::Runner(reward) => match reward(stats.corp_credits) {
                Some(Effect::Gain(n)) => g.gain(Side::Runner, n),
                Some(Effect::GainClicks(n)) => g.gain_clicks(Side::Runner, n),
                Some(effect) => g.queue(&[effect]),
                None => Ok(()),
            },
            Self::Conditional(steps) => {
                let effects = steps(Counts {
                    hq: stats.hq,
                    grip: stats.grip,
                    hosted: g.count(Count::SourceCredits).into(),
                });
                g.queue(effects)
            }
        }
    }
}

impl Definition {
    fn at_start(&self) -> impl Iterator<Item = &Trigger> {
        self.triggers.iter().filter(|t| t.on == Event::TurnStarted)
    }

    pub fn fixed_start_income(&self) -> Option<i16> {
        self.income_on(Event::TurnStarted)
            .find_map(|income| match income {
                Income::TurnStart(Payout::Fixed { credits, .. }) => Some(credits),
                _ => None,
            })
    }

    /// Only a transfer to the Corp pool can fund a play. Loading the
    /// source or an opportunity to draw contributes no spendable credits.
    pub fn start_income(&self, mut counts: Counts) -> i64 {
        let credit = |effect, counts: &mut Counts| match effect {
            Effect::Gain(n) => i64::from(n),
            Effect::Take(n) => {
                let amount = counts.hosted.min(i64::from(n));
                counts.hosted -= amount;
                amount
            }
            _ => 0,
        };
        self.at_start()
            .map(|t| match t.body.callback() {
                Some(TriggerCallback::Income(Income::TurnStart(payout))) => match payout {
                    Payout::Runner(_) => 0,
                    Payout::Fixed { credits, .. } => i64::from(credits),
                    Payout::Conditional(steps) => steps(counts)
                        .iter()
                        .copied()
                        .map(|step| credit(step, &mut counts))
                        .sum(),
                },
                _ => t.effect(None).map_or(0, |step| credit(step, &mut counts)),
            })
            .sum()
    }

    pub fn start_advancement(&self, last_turn_success: bool) -> Option<u8> {
        let Condition::PriorTurn(eligible) = self.reaction(Event::TurnStarted)?.condition else {
            return None;
        };
        if !eligible(last_turn_success) {
            return None;
        }
        self.at_start().find_map(|t| match t.effect(None)? {
            Effect::Corp(CorpEffect::Orders(Orders::OptionalPlaceAnywhere(n))) => Some(n),
            _ => None,
        })
    }

    /// Check the follow-up using the current public server defenses. Looking
    /// at the top of R&D by itself does not imply a right to draw.
    pub fn draw_after_look(&self, protected: bool) -> Option<u8> {
        let Rule::Reorder(after) = self.order_rule? else {
            return None;
        };
        let can_look = self.at_start().any(|t| {
            matches!(
                t.effect(None),
                Some(Effect::Corp(CorpEffect::Orders(Orders::Look(_))))
            )
        });
        if !can_look {
            return None;
        }
        match after(Reordered {
            looked: true,
            protected,
        })? {
            Orders::DrawIfBare(_) => Some(Orders::BARE_DRAW),
            _ => None,
        }
    }

    pub fn start_filter(&self) -> Option<u8> {
        self.at_start().find_map(|t| match t.preview_key()? {
            TurnQuestion::SpendPowerToFilterRd(_, look) => Some(look),
            _ => None,
        })
    }
}
