//! Paying a multi-click cost and completing an action are different events.
//! Exposure to the cost starts at rez. Completed actions use the whole turn.
use crate::{Definition, Effect, Event, Modifier, reactions::Condition};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepeatBasis {
    ClicksWhileActive,
    ActionsThisTurn,
}

#[derive(Clone, Copy, Debug)]
pub struct Refund {
    pub basis: RepeatBasis,
    pub threshold: u8,
    pub clicks: u8,
}

impl Definition {
    pub fn repeat_refund(&self) -> Option<Refund> {
        if let Some(terms) = self.modifiers.iter().find_map(|m| match *m {
            Modifier::RepeatActionRefund { threshold, clicks } => Some(Refund {
                basis: RepeatBasis::ClicksWhileActive,
                threshold,
                clicks,
            }),
            _ => None,
        }) {
            return Some(terms);
        }
        let Condition::RepeatedAction(threshold) = self.reaction(Event::CorpAction)?.condition
        else {
            return None;
        };
        self.triggers
            .iter()
            .filter(|t| t.on == Event::CorpAction)
            .find_map(|t| match t.effect(None)? {
                Effect::GainClicks(clicks) => Some(Refund {
                    basis: RepeatBasis::ActionsThisTurn,
                    threshold,
                    clicks,
                }),
                _ => None,
            })
    }
}
