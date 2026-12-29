//! Printed interrupts. Re-evaluate against current resources after each
//! response, including when a game resumes in the middle of a damage batch.
use crate::{
    Effect,
    ability::Text,
    behavior::{Damage, Result},
};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

pub type Rule = fn(Facts) -> Option<Offer>;
#[derive(Clone, Copy)]
pub struct Facts {
    pub kind: Damage,
    pub first: bool,
    pub remaining: usize,
    pub power: i16,
    pub funds: i16,
    pub copies: usize,
    pub access: bool,
    pub during_run: bool,
}

/// The printed order within one trash payment also determines heap order.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, serde::Deserialize)]
pub enum TrashPart {
    Source,
    Grip,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub enum Cost {
    Free,
    Trash,
    Credits(i16),
    TrashAndCredits(i16),
    /// Prevention is mandatory. Pay a flat fee to retain the source.
    PayToKeep(i16),
    Power,
    TrashBatch(&'static [TrashPart]),
    TrashInstalled,
    TrashProgram,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Automatic,
    Confirm,
    Amount,
    TrashAmount,
}

type AfterPayment = fn(Paid) -> Result<Option<Consequence>>;

#[derive(Clone, Copy)]
pub struct Offer {
    pub limit: usize,
    pub cost: Cost,
    pub choice: Choice,
    after: Option<AfterPayment>,
}

/// The selected amount and the unspent counters on the activating copy.
/// The damage limit can be smaller than the number of counters available.
#[derive(Clone, Copy)]
pub struct Paid {
    pub amount: usize,
    pub power: i16,
}

/// The card quotes and schedules the same consequences. Only concrete
/// instructions go onto the engine's resumable effect stack.
#[derive(PartialEq, Eq)]
enum Timing {
    WhenPaid,
    AfterPrevention,
}

#[derive(Serialize)]
pub struct Consequence {
    #[serde(skip)]
    timing: Timing,
    #[serde(skip)]
    pub detail: Text,
    pub effects: Cow<'static, [Effect]>,
}

impl Consequence {
    pub fn new(detail: Text, effects: &'static [Effect]) -> Self {
        Self {
            detail,
            timing: Timing::AfterPrevention,
            effects: Cow::Borrowed(effects),
        }
    }

    pub fn single(detail: Text, effect: Effect) -> Self {
        Self {
            detail,
            timing: Timing::AfterPrevention,
            effects: Cow::Owned(vec![effect]),
        }
    }
}

#[derive(Serialize)]
pub struct Plan {
    #[serde(skip)]
    pub choice: Choice,
    pub amount: usize,
    pub cost: Cost,
    pub credits: Option<i16>,
    pub after: Option<Consequence>,
}

impl Plan {
    /// Emptying a card reacts to the debit. Other consequences follow
    /// the prevention instruction itself (for example, losing credits).
    pub fn payment_effects(&self) -> &[Effect] {
        self.after
            .as_ref()
            .filter(|a| a.timing == Timing::WhenPaid)
            .map_or(&[], |a| a.effects.as_ref())
    }

    pub fn into_follow_up(self) -> Vec<Effect> {
        self.after
            .filter(|a| a.timing == Timing::AfterPrevention)
            .map(|a| a.effects.into_owned())
            .unwrap_or_default()
    }
}

impl Offer {
    pub fn new(limit: usize, cost: Cost, choice: Choice) -> Self {
        Self {
            limit,
            cost,
            choice,
            after: None,
        }
    }
    pub fn automatic(limit: usize) -> Self {
        Self::new(limit, Cost::Free, Choice::Automatic)
    }
    pub fn amount(limit: usize, cost: Cost) -> Self {
        Self::new(limit, cost, Choice::Amount)
    }
    pub fn confirm(limit: usize, cost: Cost) -> Self {
        Self::new(limit, cost, Choice::Confirm)
    }
    pub fn then(self, after: AfterPayment) -> Self {
        Self {
            after: Some(after),
            ..self
        }
    }

    pub fn depleting_power(power: i16) -> Self {
        Self::amount(power.max(0) as usize, Cost::Power).then(|p| {
            Ok((p.amount == p.power as usize).then(|| Consequence {
                timing: Timing::WhenPaid,
                ..Consequence::new(Text::Key("Trash this card"), &[Effect::TrashSelf])
            }))
        })
    }

    pub fn plan(self, amount: usize, power: i16, retain: bool) -> Result<Plan> {
        if amount > self.limit {
            return Err("Invalid prevention amount");
        }
        let credits = match self.cost {
            Cost::PayToKeep(price) if retain => Some(price),
            Cost::Credits(unit) | Cost::TrashAndCredits(unit) if amount > 0 => Some(
                i16::try_from(amount)
                    .ok()
                    .and_then(|n| unit.checked_mul(n))
                    .ok_or("Invalid prevention price")?,
            ),
            _ => None,
        };
        let after = match self.after {
            Some(after) if amount > 0 => after(Paid { amount, power })?,
            _ => None,
        };
        Ok(Plan {
            choice: self.choice,
            amount,
            cost: self.cost,
            credits,
            after,
        })
    }
}

/// A fixed price with the same last-counter consequence as variable
/// power prevention. Preserve the numeric price in saved prompts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DepletePower(pub u8);

impl DepletePower {
    pub fn plan(self, power: i16) -> Result<Plan> {
        Offer::depleting_power(power).plan(usize::from(self.0), power, false)
    }

    pub fn answer(self, power: i16, yes: bool) -> Result<Text> {
        let plan = self.plan(power)?;
        Ok(Text::Key(if !yes {
            "Let it resolve"
        } else if plan.after.is_some() {
            "Spend last power · trash"
        } else {
            "Spend 1 power"
        }))
    }
}
