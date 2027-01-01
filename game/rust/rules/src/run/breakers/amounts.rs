//! Suggestions for one open amount menu. Compute from public cards at
//! projection time so hints never become part of a saved or signed decision.
use super::{Game, Position, Uid, Window, breaker, definition, matches, strength};
use crate::{
    Action,
    corp_extra::orders::Choice as Order,
    pay,
    runner::{Choice, Pending},
};
use trace7_cards::{
    CorpEffect, Effect, Orders, Selection,
    ice::{Budget, Defense},
};

impl Game {
    pub fn breaker_amount_hint(&self) -> Option<Action> {
        match self.side {
            crate::Side::Corp => {
                let prompt = self.prompt?;
                let amount = match prompt.effect {
                    Effect::Corp(CorpEffect::Orders(Orders::BuyIcePower)) => {
                        self.ice_boost_amount(prompt.source, 0)
                    }
                    Effect::Corp(CorpEffect::Orders(Orders::SpendToBoost)) => {
                        // X is chosen before a target. Recommend it only if
                        // every eligible ice gives the same answer.
                        let mut offers =
                            crate::corp_extra::selection::boostable(self, prompt.source, true)
                                .map(|p| self.ice_boost_amount(p.uid, 1));
                        let amount = offers.next()??;
                        offers.all(|n| n == Some(amount)).then_some(amount)
                    }
                    Effect::Corp(CorpEffect::SelectCards(Selection::PayToBoostIce(uid))) => {
                        self.ice_boost_amount(uid, 1)
                    }
                    _ => None,
                }?;
                Some(Action::CorpChoice(Order::Amount(amount)))
            }
            crate::Side::Runner => {
                let amount = match *self.runner_pending.as_ref()? {
                    Pending::BuyPower { source } => self.power_amount(source),
                    Pending::CombinedPump { source, from, fee } => {
                        let max = pay::ability(self, source).saturating_sub(fee);
                        let (_, limit, gap) = self.bound_break_target(source, from)?;
                        let rows = i16::try_from(limit).unwrap_or(i16::MAX);
                        (gap <= max && max > 0).then_some(gap.max(rows).min(max))
                    }
                    Pending::VariablePump { source, from } => {
                        let run = self
                            .run
                            .as_ref()
                            .filter(|r| r.phase == Window::EncounterIce)?;
                        let ice = self.piece(run.ice?)?;
                        let tool = definition(self.piece(from)?.id)?.breaker?;
                        let gap = strength(self, ice.uid)?.checked_sub(strength(self, source)?)?;
                        (matches(self, ice, tool.class)
                            && gap > 0
                            && gap <= pay::ability(self, source))
                        .then_some(gap)
                    }
                    _ => None,
                }?;
                Some(Action::Runner(Choice::Amount(amount)))
            }
        }
    }

    fn power_amount(&self, source: Uid) -> Option<i16> {
        let p = self.piece(source)?;
        let terms = self.ability_text(p)?.power_purchase?;
        let budget = Budget {
            credits: pay::ability(self, source),
            strength: strength(self, source).unwrap_or_default(),
            power: p.power,
        };
        let current = self
            .run
            .as_ref()
            .filter(|r| {
                r.phase == Window::ApproachIce
                    || (r.phase == Window::EncounterIce && self.break_limits(source).total > 0)
            })
            .and_then(|r| r.ice);
        let mut defense = self
            .rezzed_ice()
            .filter(|ice| !self.denies_ai_breaks(ice))
            .filter_map(|ice| {
                Some(Defense {
                    current: current == Some(ice.uid),
                    strength: strength(self, ice.uid)?,
                    rows: crate::run::live_subroutines(self, ice).count(),
                })
            });
        (terms.suggest)(&budget, &mut defense)
    }

    /// A credit buys one point of ice strength. Outgrow the largest
    /// compatible breaker we can see, without enabling an exact match.
    fn ice_boost_amount(&self, uid: Uid, fallback: i16) -> Option<i16> {
        use trace7_cards::ice::StrengthRule;
        let max = self.corp.credits;
        if max < 4 {
            return None;
        }
        let ice = self.piece(uid)?;
        let base = strength(self, uid)?;
        let site = self
            .servers
            .iter()
            .find(|s| s.ice.iter().any(|p| p.uid == uid))?;
        let mut steps = vec![fallback.min(max), 0];
        let denies_ai = self.denies_ai_breaks(ice);
        let mut exact = Vec::new();
        for p in self
            .rig
            .iter()
            .filter(|p| p.faceup && p.id.card().has_subtype("icebreaker"))
        {
            if denies_ai && self.is_ai(p) {
                continue;
            }
            let Some(b) = breaker(self, p.id) else {
                continue;
            };
            let Some(value) = strength(self, p.uid) else {
                continue;
            };
            if b.target_strength == StrengthRule::Exact {
                exact.push(value.saturating_sub(base));
                continue;
            }
            let compatible = |class| matches(self, ice, class);
            let restriction = definition(p.id).and_then(|d| d.breaker_target);
            let fits = compatible(b.class)
                && restriction.is_none_or(|f| {
                    f(&Position {
                        game: self,
                        site: Some(site),
                        program: p,
                        ice: uid,
                    })
                    .is_none()
                });
            if !fits
                && !self
                    .alternate_break(p)
                    .is_some_and(|(a, why)| why.is_none() && compatible(a.class))
            {
                continue;
            }
            let target = if b.target_strength == StrengthRule::Maximum(0) {
                0
            } else {
                value
            };
            let n = target.saturating_sub(base).saturating_add(1);
            if n > 0 && n <= max {
                steps.push(n);
            }
        }
        steps.sort_unstable_by(|a, b| b.cmp(a));
        let fallback = steps[0];
        for mut n in steps {
            while n < max && exact.contains(&n) {
                n += 1;
            }
            if !exact.contains(&n) {
                return Some(n);
            }
        }
        Some(fallback)
    }
}
