//! Public consequences of a Runner's printed choices.
use super::Income;
use crate::{
    Definition, Effect, Event,
    behavior::{Actions, Count, Result},
    reactions::ChoiceFacts,
    selection::TagOffer,
};
use trace7_catalog::Side;

/// The optional branch offered when this card is trashed from the grip or
/// stack. A prospective payment can count the benefit, but only accepting
/// this branch actually grants it.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum TrashReward {
    Gain(i16),
    Draw(u8),
}

impl TrashReward {
    pub(crate) const fn optional(self) -> crate::Trigger {
        crate::on(
            Event::GripOrDeckTrash,
            Effect::Runner(crate::RunnerEffect::OptionalTrashReward(self)),
        )
    }

    pub fn effect(self) -> Effect {
        match self {
            Self::Gain(n) => Effect::Gain(n),
            Self::Draw(n) => Effect::Draw(n),
        }
    }
}

impl Definition {
    pub fn trash_reward(&self) -> Option<TrashReward> {
        self.triggers.iter().find_map(|trigger| {
            if trigger.on == Event::GripOrDeckTrash
                && let Some(Effect::Runner(crate::RunnerEffect::OptionalTrashReward(reward))) =
                    trigger.effect(None)
            {
                return Some(reward);
            }
            None
        })
    }

    /// The draw and tag-removal alternatives remain legal even at zero tags.
    /// Only the display of the latter depends on the number of removable tags.
    pub fn clear_or_draw(&self) -> Option<(i64, i64)> {
        let choice = self.optional_choice(Event::Played, ChoiceFacts::default())?;
        let [Effect::Draw(cards)] = choice.yes.instructions()? else {
            return None;
        };
        let [Effect::ChooseTags(TagOffer::Amount(tags))] = choice.no.instructions()? else {
            return None;
        };
        Some((i64::from(*tags), i64::from(*cards)))
    }

    /// Size of the stack needed to receive the full optional draw after
    /// trashing its top cards. The ability may legally resolve for less.
    pub fn root_install_draw_cost(&self) -> Option<i64> {
        let choice = self.optional_choice(
            Event::FirstRootInstall,
            ChoiceFacts {
                available: true,
                ..Default::default()
            },
        )?;
        let [
            Effect::TrashStack {
                by: Side::Runner,
                count,
            },
            Effect::Draw(cards),
        ] = choice.yes.instructions()?
        else {
            return None;
        };
        Some(i64::from(*count) + i64::from(*cards))
    }
}

/// The opponent's actual credit loss determines the controller's payout.
/// Tags are queued before that payout, even if the pool was empty.
#[derive(Clone, Copy, Debug)]
pub struct Transfer {
    pub maximum: i16,
    pub multiplier: i16,
    pub tags: u16,
}

impl Transfer {
    pub const fn immediate(maximum: i16, multiplier: i16) -> Self {
        Self {
            maximum,
            multiplier,
            tags: 0,
        }
    }

    pub fn payout(self, balance: i64) -> (i64, i64) {
        let lost = balance.clamp(0, i64::from(self.maximum));
        (lost, i64::from(self.multiplier) * lost)
    }

    pub fn before_gain(self) -> Option<Effect> {
        (self.tags > 0).then_some(Effect::Tag(self.tags))
    }
}

impl Definition {
    pub fn success_transfer(&self) -> Option<Transfer> {
        self.income_on(Event::OwnTargetSuccessful)
            .find_map(|rule| match rule {
                Income::Transfer(terms) => Some(terms),
                _ => None,
            })
    }
}

/// Loading the source and collecting it constitute a single ordered effect
/// sequence. The timing policy also uses this threshold before each run.
#[derive(Clone, Copy, Debug)]
pub struct Bank {
    pub load: i16,
    pub target: i16,
    pub payout: &'static [Effect],
}

impl Bank {
    pub fn pays(self, balance: i16) -> bool {
        balance.saturating_add(self.load) >= self.target
    }

    pub(super) fn apply(self, g: &mut dyn Actions) -> Result {
        let mut steps = smallvec::SmallVec::<[Effect; 4]>::new();
        steps.push(Effect::Load(self.load));
        if self.pays(g.count(Count::SourceCredits)) {
            steps.extend_from_slice(self.payout);
        }
        g.queue(&steps)
    }
}

/// Printed resources a rig can eventually yield. This describes its
/// potential, not whether a trade is affordable or a trigger will fire.
#[derive(Debug, Default)]
pub struct RigIncome {
    pub draw: bool,
    pub credits: bool,
}

impl RigIncome {
    fn record(&mut self, effect: Effect) {
        match effect {
            Effect::Draw(1..) => self.draw = true,
            Effect::Gain(1..) | Effect::Take(1..) | Effect::TakeAll => self.credits = true,
            _ => {}
        }
    }
}

impl Definition {
    pub fn rig_income(&self) -> RigIncome {
        use crate::selection::trade::Benefit;
        let mut income = RigIncome::default();
        for step in self.abilities.iter().flat_map(|a| a.effects()) {
            income.record(*step);
        }
        for trigger in self.triggers {
            if let Some(step) = trigger.effect(None) {
                income.record(step);
            }
            if let Some(crate::TriggerCallback::Income(Income::Accumulate(bank))) =
                trigger.body.callback()
            {
                for step in bank.payout {
                    income.record(*step);
                }
            }
        }
        if let Some(trade) = self.trade {
            let effects = match trade.benefit {
                Benefit::Steps(steps) => steps,
                Benefit::PrintedCost { then } => {
                    income.credits = true;
                    then
                }
            };
            for step in effects {
                income.record(*step);
            }
        }
        income
    }
}
