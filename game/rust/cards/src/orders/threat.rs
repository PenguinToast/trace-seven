//! Optional follow-ups on Corp operations. The same printed terms are
//! available to planning before the operation and to the active prompt.
use super::{Orders, order};
use crate::{CorpEffect, Effect};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bonus {
    GainClick,
    LoseClick,
    ShuffleGrip,
    GiveTags(u8),
}

impl Bonus {
    pub fn label(self) -> std::borrow::Cow<'static, str> {
        match self {
            Self::GainClick => "gain a click".into(),
            Self::LoseClick => "remove another click".into(),
            Self::ShuffleGrip => "shuffle another card away".into(),
            Self::GiveTags(n) => format!("give {n} more tags").into(),
        }
    }

    pub fn effect(self) -> Effect {
        match self {
            Self::GiveTags(n) => Effect::Tag(n.into()),
            Self::GainClick => Effect::GainClicks(1),
            Self::LoseClick => Effect::Corp(crate::CorpEffect::NextActions(-1)),
            Self::ShuffleGrip => order(Orders::RevealToStack {
                count: 1,
                shuffle: true,
            }),
        }
    }
}

/// Terms of an optional second effect. Re-evaluate against the public
/// position after the first effect and all its reactions have resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreatOffer {
    pub minimum: i16,
    pub credits: i16,
    pub reward: Bonus,
}

impl ThreatOffer {
    pub fn available(self, threat: i64, credits: i64, grip: usize) -> bool {
        credits >= i64::from(self.credits) && self.unlocked(threat, grip)
    }

    pub fn unlocked(self, threat: i64, grip: usize) -> bool {
        threat >= i64::from(self.minimum) && (self.reward != Bonus::ShuffleGrip || grip > 0)
    }

    pub fn purpose(self) -> Option<crate::selection::PickPurpose> {
        matches!(self.reward, Bonus::GiveTags(_)).then_some(crate::selection::PickPurpose::Optional)
    }
}

/// Printed effects of a play with compulsory tags and an optional
/// follow-up. The forecast uses the same purchase as live resolution.
pub struct TagPlay {
    pub initial: u16,
    pub purchase: ThreatOffer,
    pub additional: u8,
}

impl crate::Definition {
    pub fn tag_play(&self) -> Option<TagPlay> {
        let mut initial = 0u16;
        for &step in self.play {
            match step {
                Effect::Tag(n) => initial = initial.checked_add(n)?,
                Effect::Corp(effect) => {
                    let Some(purchase) = effect.threat_offer() else {
                        continue;
                    };
                    if let Bonus::GiveTags(additional) = purchase.reward {
                        return Some(TagPlay {
                            initial,
                            purchase,
                            additional,
                        });
                    }
                }
                _ => {}
            }
        }
        None
    }
}

impl CorpEffect {
    /// Older saves encoded the tag purchase outside the shared order.
    pub fn as_order(self) -> Option<Orders> {
        match self {
            Self::Orders(order) => Some(order),
            Self::OptionalTagForCredits {
                minimum,
                credits,
                tags,
            } => Some(Orders::OfferAtThreat(ThreatOffer {
                minimum: minimum.into(),
                credits,
                reward: Bonus::GiveTags(tags),
            })),
            _ => None,
        }
    }

    pub fn threat_offer(self) -> Option<ThreatOffer> {
        match self.as_order()? {
            Orders::OfferAtThreat(offer) => Some(offer),
            _ => None,
        }
    }
}
