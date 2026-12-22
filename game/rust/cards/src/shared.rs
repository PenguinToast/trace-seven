//! Reusable constructors and vocabulary for declarative card definitions.
use crate::{
    Ability, AbilityMode, Breaker, Class, CorpEffect, Cost, Effect, Ice, Pump, Subroutine,
};
use serde::{Deserialize, Serialize};

/// Public terms of an installment. Both resolution and Smart ordering
/// must agree on which payout consumes the last counter.
#[derive(Clone, Copy, Debug)]
pub struct Income {
    pub amount: i16,
    pub draw_on_empty: u8,
}

pub(crate) const fn campaign<const LOAD: i16, const AMOUNT: i16, const DRAW: u8>()
-> crate::Definition {
    use crate::{Definition, Event, ai::Hint, on};
    Definition {
        ai: &[Hint::DeferredIncome],
        turn_income: Some(Income {
            amount: AMOUNT,
            draw_on_empty: DRAW,
        }),
        triggers: const {
            &[
                on(Event::Rezzed, Effect::Load(LOAD)),
                on(Event::TurnStarted, Effect::Take(AMOUNT)),
                on(Event::Emptied, Effect::TrashSelf),
                on(Event::Emptied, Effect::Draw(DRAW)),
            ]
        },
        ..Definition::EMPTY
    }
}

pub(crate) const fn ice(subs: &'static [Subroutine]) -> Ice {
    Ice {
        subs,
        remote_strength: 0,
        break_clicks: 0,
    }
}

pub(crate) const fn click(effects: &'static [Effect]) -> Ability {
    action(Cost::Click(1), effects)
}

pub(crate) const fn breaker(class: Class, pump_cost: i16, pump: Pump) -> Breaker {
    Breaker {
        class,
        break_cost: 1,
        break_count: 1,
        pump_cost,
        pump,
        trash_after_run: false,
    }
}

pub(crate) const fn fixed(class: Class, price: i16, count: u8, fee: i16, boost: i16) -> Breaker {
    Breaker {
        break_cost: price,
        break_count: count,
        ..breaker(class, fee, Pump::Fixed(boost))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CampaignEffect {
    SecondInstall(u32),
    Swap,
    SwapIn(u32),
    JackOut { ice: bool, position: usize },
    TrashForNet(u8),
    AdvanceRoot,
    ChooseIncomeOrDamage { gain: i16, draw: u8, cap: u8 },
    TopOfDeck,
    AdvanceForLoss(i16),
}

pub(crate) const fn rule(effect: CampaignEffect) -> Effect {
    Effect::Corp(CorpEffect::Campaign(effect))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Orders {
    Place(u8),
    Distribute(u8),
    RevealAndAdvance(i16),
    ThreatTag(u8),
    ChooseTagOrTake(i16),
    RemoveTags(i16),
    PayForRecovery,
    Recover(i16),
    AfterRecovery,
    InstallFrom(Origin),
    Destination(Origin),
    PairDerez,
    ReturnResource,
    Move,
    AdvanceLocal { base: u8, bonus: u8 },
    Predict(i16),
    Reveal(i16),
    Look(u8),
    Arrange(u8),
    DrawIfBare(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Origin {
    Hand,
    Top(u8),
    HandOrArchives,
    Score,
}

pub(crate) const fn order(effect: Orders) -> Effect {
    Effect::Corp(CorpEffect::Orders(effect))
}

pub(crate) const fn action(cost: Cost, effects: &'static [Effect]) -> Ability {
    Ability {
        cost,
        effects,
        once: false,
        mode: None,
    }
}

impl Ability {
    pub(crate) const fn once(mut self) -> Self {
        self.once = true;
        self
    }

    pub(crate) const fn mode(mut self, id: &'static str, order: u8) -> Self {
        self.mode = Some(AbilityMode { id, order });
        self
    }
}

pub(crate) mod prelude {
    pub(crate) use super::{action, breaker, click, fixed, ice, order, rule};
    pub(crate) use crate::ai::{Hint, Payout};
    pub(crate) use crate::{
        Access as AccessCount, Breaker, CampaignEffect, Class, Condition, CorpEffect, Cost,
        Definition, Dividend, Effect, Event, Ice, Modifier, Orders, Origin, Pump, Response, Run,
        RunnerEffect, Subroutine, Target, Warning, on,
    };
    pub(crate) use trace7_catalog::Side;
}
