//! Savings accounts convert hosted credits or power into spendable
//! credits. Future interest and installments cannot pay today's costs.
use super::*;
use trace7_rules::cards::{TurnQuestion, ability::Counters};

/// Value the deposit and withdrawal as a single stream of income.
/// Neither click pays at a fixed rate on its own.
pub(crate) fn deposit(d: &Definition) -> Option<i64> {
    let clicks = || {
        d.abilities
            .iter()
            .filter(|a| a.once && matches!(a.cost, Cost::Click(1)))
    };
    if !clicks().any(|a| matches!(a.effects(), [Effect::TakeAll])) {
        return None;
    }
    clicks().find_map(|a| match a.effects() {
        [Effect::Load(n)] if *n >= 2 => Some(i64::from(*n)),
        _ => None,
    })
}

impl Seat<'_> {
    pub(crate) fn deposit_priority(
        &self,
        a: &Offer,
        d: &Definition,
        p: &Seen,
        saving: bool,
    ) -> Option<i64> {
        if let Some(load) = deposit(d)
            && let Some(ability) = a.direct_ability()
        {
            let stored = p.counters.credit;
            match ability.effects() {
                [Effect::Load(_)] if stored < 3 * load => {
                    return Some(if saving { 56 } else { 20 });
                }
                [Effect::TakeAll] if stored >= 2 * load || stored >= load && self.credits < 2 => {
                    return Some(if saving { 80 } else { 25 });
                }
                [Effect::Load(_) | Effect::TakeAll] => return Some(0),
                _ => (),
            }
        }
        None
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Savings {
    Installs,
    Income,
    Success,
    Interest { minimum: i64, amount: i64 },
}

impl Savings {
    pub(crate) fn read(id: PrintId) -> Option<Self> {
        let d = definition(id)?;
        let [a] = d.abilities else { return None };
        // Keep advancement assets on their dedicated planner. Probe a
        // credit and a power counter so the printed yield stays authoritative.
        if !matches!(a.cost, Cost::ClickAndTrash(_) | Cost::TrashAndPay(_))
            || !matches!(
                a.cash_out_effect(Counters {
                    credits: 1,
                    power: 1,
                    ..Default::default()
                }),
                Some(Effect::Gain(1..))
            )
        {
            return None;
        }
        let observes = |event| d.triggers.iter().any(|t| t.on == event);
        if observes(Event::CorpInstalled) {
            Some(Self::Installs)
        } else if observes(Event::OtherCardIncome) {
            Some(Self::Income)
        } else if observes(Event::SuccessfulRun) {
            Some(Self::Success)
        } else {
            effects(id, Event::TurnStarted).find_map(|e| match e {
                Effect::Interest { minimum, amount } if amount > 0 => Some(Self::Interest {
                    minimum: minimum.into(),
                    amount: amount.into(),
                }),
                _ => None,
            })
        }
    }

    pub(crate) fn net(p: &Seen) -> Option<i64> {
        let [a] = rules(p)?.abilities else {
            return None;
        };
        let Effect::Gain(gross) = a.cash_out_effect(Counters {
            credits: p.counters.credit.try_into().ok()?,
            power: p.counters.power.try_into().ok()?,
            ..Default::default()
        })?
        else {
            return None;
        };
        let fee = match a.cost {
            Cost::ClickAndTrash(n) => i64::from(n),
            Cost::TrashAndPay(n) => i64::from(n),
            _ => return None,
        };
        Some(i64::from(gross) - fee)
    }
}

impl Seat<'_> {
    pub(crate) fn savings_install(&self, id: PrintId, price: i64) -> Option<i64> {
        if self.level != ARCHITECT {
            return None;
        }
        let plan = Savings::read(id)?;
        let turns = self.view.corp.deck;
        Some(match plan {
            Savings::Installs if turns >= 3 && self.credits >= price => 81,
            Savings::Income if turns >= 3 => 72,
            Savings::Interest { minimum, .. }
                if turns >= 5 && self.credits - price >= minimum + 2 =>
            {
                74
            }
            Savings::Success if turns >= 3 && self.credits - price >= 2 => 76,
            _ => 0,
        })
    }

    /// Save just enough to reach the printed interest threshold. Never
    /// consume the liquid reserve required to withdraw or defend.
    pub(crate) fn savings_choice(&self, a: &Offer) -> Option<i64> {
        if self.level != ARCHITECT || !matches!(a.kind, OfferKind::Choice | OfferKind::Ability) {
            return None;
        }
        // A power investment spends pool credits now. Price only the
        // increment to this copy's eventual cash-out, at its printed rate.
        if a.kind == OfferKind::Choice
            && let Some(n) = a.amount
            && let Some(p) = self.view.focus.as_ref()
            && matches!(p.print().and_then(Savings::read), Some(Savings::Income))
            && let Some(spec) = rules(p)?.amount
            && a.pick_purpose == Some(spec.purpose)
        {
            use trace7_rules::cards::{CorpEffect, orders::Budget};
            let budget = Budget {
                credits: self.credits.try_into().ok()?,
                ..Default::default()
            };
            let quote = spec.quote_for(budget, n.try_into().ok()?)?;
            if let [
                Effect::Gain(payment),
                Effect::Corp(CorpEffect::ChangePower(power)),
            ] = quote.then.as_slice()
            {
                let yield_at = |value| {
                    rules(p)?
                        .abilities
                        .first()?
                        .cash_out_effect(Counters {
                            power: value,
                            ..Default::default()
                        })?
                        .credit_gain()
                };
                let held = i16::try_from(p.counters.power).ok()?;
                let gain = i64::from(yield_at(held.checked_add(*power)?)?)
                    - i64::from(yield_at(held)?)
                    + i64::from(*payment);
                return Some(if n > 0 && self.credits + i64::from(*payment) < 4 {
                    0
                } else {
                    100 + gain
                });
            }
        }
        let id = a.id?;
        let saving = Savings::read(id)?;
        let uid = a.card.as_ref()?;
        let p = self
            .rig()
            .chain(self.view.servers.iter().flat_map(|s| s.root_contents()))
            .find(|p| &p.uid == uid)?;
        if let Some(TurnQuestion::Instruction(Effect::Deposit(cap))) = a.question {
            let Savings::Interest { minimum, .. } = saving else {
                return None;
            };
            let liquid = (self.credits - if self.corp() { 4 } else { 3 }).max(0);
            let need = (minimum - p.counters.credit).max(0);
            let put = if self.view.corp.deck > 2 && liquid >= need.min(i64::from(cap)) {
                need.min(i64::from(cap))
            } else {
                0
            };
            return Some(100 - (a.amount? - put).abs());
        }
        if a.kind != OfferKind::Ability
            || a.direct_ability()?
                .cash_out_effect(Counters::default())
                .is_none()
        {
            return None;
        }
        let net = Savings::net(p)?;
        let threatened = self.view.run.as_ref().is_some_and(|r| {
            self.corp()
                && self
                    .server(&r.server)
                    .root_contents()
                    .any(|x| x.uid == p.uid)
        });
        Some(if net <= 0 {
            0
        } else if threatened || self.view.corp.deck <= 2 || net >= 3 && self.credits < 4 {
            114
        } else if net >= 5 && self.credits < 10 && !matches!(saving, Savings::Interest { .. }) {
            91
        } else {
            0
        })
    }
}
