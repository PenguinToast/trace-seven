//! A restricted reward can pay for the next distinct click. A free rez
//! does not consume it. Two operations repeat the same basic action.
use super::*;
use trace7_rules::{
    cards::{Event, effects},
    observation::DistinctActions,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Bonus {
    Action,
    Gain,
}

#[derive(Clone, Copy)]
pub(super) enum ActionType {
    Draw,
    Advance,
    Credit,
    Install,
    Operation,
    Ability,
}

#[derive(Clone, Copy)]
pub(super) struct Pattern {
    history: DistinctActions,
    required: usize,
    payout: i64,
}

impl Seat<'_> {
    pub(super) fn distinct_pattern(&self) -> Option<Pattern> {
        let history = self.view.corp.distinct_actions?;
        let identity = self.view.corp.active_identity?;
        effects(identity, Event::CorpAction).find_map(|entry| {
            let Effect::Corp(CorpEffect::Orders(Orders::DistinctReward { actions, credits })) =
                entry
            else {
                return None;
            };
            let required = usize::from(actions);
            (history.count < required || history.restricted).then_some(Pattern {
                history,
                required,
                payout: i64::from(credits),
            })
        })
    }

    pub(in crate::corp) fn bonus_action(&self) -> Option<bool> {
        let c = &self.view.corp;
        let taken = c.distinct_actions?;
        let finish = !taken.advance
            && self
                .view
                .servers
                .iter()
                .flat_map(|s| s.root_contents())
                .filter(agenda)
                .any(|p| {
                    let need = left(p);
                    need > 0 && need <= self.clicks + 1 && self.credits >= need
                });
        let transaction = !taken.operation
            && self.hand.iter().filter_map(printed).any(|c| {
                c.has_subtype("transaction")
                    && i64::from(c.cost.unwrap_or_default()) <= self.credits
            });
        let defend = !taken.install
            && self
                .hand
                .iter()
                .any(|p| printed(p).is_some_and(|f| f.kind == Kind::Ice))
            && !self.exposes_hq();
        let refill =
            !taken.draw && self.credits >= 5 && (self.hand.len() as i64) < c.limit && c.deck > 5;
        Some(finish || !taken.credit || transaction || defend || refill)
    }
}

impl Progress {
    /// If a step earns the reward, search both continuations from the same state.
    pub(super) fn record(&mut self, action: Option<ActionType>) -> Result<Option<Self>, ()> {
        let Some(mut pattern) = self.pattern else {
            return Ok(None);
        };
        let Some(action) = action else {
            return Ok(None);
        };
        let history = &mut pattern.history;
        let repeated = match action {
            ActionType::Draw => std::mem::replace(&mut history.draw, true),
            ActionType::Advance => std::mem::replace(&mut history.advance, true),
            ActionType::Credit => std::mem::replace(&mut history.credit, true),
            ActionType::Install => std::mem::replace(&mut history.install, true),
            ActionType::Operation => std::mem::replace(&mut history.operation, true),
            // The search consumes an individual click ability just once.
            ActionType::Ability => false,
        };
        if history.restricted && repeated {
            return Err(());
        }
        history.count += 1;
        self.pattern = None;
        if repeated || history.restricted {
            return Ok(None);
        }
        if history.count < pattern.required {
            self.pattern = Some(pattern);
            return Ok(None);
        }
        let mut gain = *self;
        gain.reward = Some(Bonus::Gain);
        gain.credits += pattern.payout;
        self.clicks += 1;
        self.reward = Some(Bonus::Action);
        history.restricted = true;
        self.pattern = Some(pattern);
        Ok(Some(gain))
    }
}
