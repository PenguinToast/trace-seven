//! A breach replacement quotes its payment and the instruction that follows
//! it together. None of these terms identifies a card in HQ or the stack.
use super::{Instead, StackChoice};
use crate::{Effect, RunnerEffect};
use serde::Serialize;
use smallvec::{SmallVec, smallvec};
use trace7_catalog::Side::Corp;

#[derive(Clone, Copy, Default)]
pub struct Budget {
    pub credits: i16,
    pub clicks: u8,
    pub corp_credits: i16,
    pub hq: usize,
    pub ice: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Quote {
    pub outcome: Outcome,
    /// A recommendation is never an additional condition on consent.
    #[serde(skip)]
    pub preferred: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub enum Outcome {
    Drain { credits: i16, loss: i16, tags: u8 },
    RandomTrash { clicks: u8, count: u8 },
    InstallProgram { discount: i16, tags: u8 },
}

impl Instead {
    pub fn amount_limit(self, budget: Budget) -> Option<i16> {
        match self {
            Self::PayToDrain => Some(budget.credits),
            Self::TrashPerClick => Some(budget.clicks.into()),
            _ => None,
        }
    }

    /// An affirmative answer and a numerical zero both replace the breach.
    /// Declining is a different action and must never produce a quote.
    pub fn breach_quote(self, budget: Budget, amount: Option<i16>) -> Option<Quote> {
        if let Some(n) = amount
            && !(0..=self.amount_limit(budget)?).contains(&n)
        {
            return None;
        }
        Some(match (self, amount) {
            (Self::PayToDrain, Some(credits)) => Quote {
                outcome: Outcome::Drain {
                    credits,
                    loss: credits.min(budget.corp_credits),
                    tags: u8::from(credits > 0),
                },
                preferred: credits == budget.credits.min(budget.corp_credits),
            },
            (Self::TrashPerClick, Some(n)) => {
                let clicks = u8::try_from(n).ok()?;
                let hand = u8::try_from(budget.hq).unwrap_or(u8::MAX);
                Quote {
                    outcome: Outcome::RandomTrash {
                        clicks,
                        count: clicks.min(hand),
                    },
                    preferred: clicks == budget.clicks.min(hand),
                }
            }
            (
                Self::InstallFromStack {
                    discount_per_ice,
                    tags,
                },
                None,
            ) => Quote {
                outcome: Outcome::InstallProgram {
                    discount: discount_per_ice
                        .saturating_mul(i16::try_from(budget.ice).unwrap_or(i16::MAX)),
                    tags,
                },
                preferred: false,
            },
            _ => return None,
        })
    }
}

impl Outcome {
    pub fn credits(self) -> Option<i16> {
        if let Self::Drain { credits, .. } = self {
            Some(credits)
        } else {
            None
        }
    }

    pub fn clicks(self) -> Option<u8> {
        if let Self::RandomTrash { clicks, .. } = self {
            Some(clicks)
        } else {
            None
        }
    }

    /// The player commits X, even when HQ or the pool currently holds
    /// fewer than X. Clamp only when resolving the instruction, after
    /// payment reactions. Zero payment still replaces HQ. A follow-up
    /// survives a suspended or unsuccessful search.
    pub fn effects(self) -> SmallVec<[Effect; 2]> {
        match self {
            Self::Drain { credits: 0, .. } => smallvec![],
            Self::Drain { credits, tags, .. } => {
                smallvec![Effect::GainFor(Corp, -credits), Effect::Tag(tags.into()),]
            }
            Self::RandomTrash { clicks, .. } => smallvec![Effect::TrashRandomHq {
                by: Corp,
                count: clicks.into()
            },],
            Self::InstallProgram { discount, tags } => smallvec![
                Effect::Runner(RunnerEffect::SearchStack(StackChoice::AnyProgram(discount))),
                Effect::Tag(tags.into()),
            ],
        }
    }
}
