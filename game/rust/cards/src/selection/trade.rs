//! One physical card exchanged for an ordered sequence of effects. Terms
//! belong to the source. A committed exchange queues the resulting effects
//! before either card moves, so interruptions cannot reprice the trade.
use crate::{Effect, ability::Text};
use serde::Serialize;
use std::borrow::Cow;
use trace7_catalog::PrintId;

#[derive(Clone, Copy, Debug, Serialize)]
pub enum Area {
    Grip,
    OtherInstalled,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub enum Payment {
    /// An ordinary trash can be prevented. Costs cannot.
    Trash,
    TrashAsCost,
    TrashBothAsCost,
    ReturnToGrip,
}

#[derive(Clone, Copy, Debug)]
pub enum Benefit {
    Steps(&'static [Effect]),
    /// The printed cost belongs to the actual copy used in the trade.
    PrintedCost {
        then: &'static [Effect],
    },
}

impl Benefit {
    /// A settled legacy payment may have released its selected copy. Only
    /// a benefit that actually uses that copy needs its physical identity.
    pub fn effects(self, target: Option<u32>) -> Option<Cow<'static, [Effect]>> {
        Some(match self {
            Self::Steps(effects) => Cow::Borrowed(effects),
            Self::PrintedCost { then } => {
                let mut steps = Vec::with_capacity(1 + then.len());
                steps.push(Effect::GainPrintedCost(target?));
                steps.extend_from_slice(then);
                Cow::Owned(steps)
            }
        })
    }
}

#[derive(Debug)]
pub struct Trade {
    pub area: Area,
    pub accepts: fn(PrintId) -> bool,
    pub payment: Payment,
    pub benefit: Benefit,
    pub optional: bool,
    pub prompt: &'static str,
    pub hint: Option<Text>,
    pub purpose: crate::selection::PickPurpose,
    /// A specialized tactical objective can have the same UI as other trades.
    pub objective: Option<crate::selection::PickPurpose>,
}

impl Trade {
    pub(crate) const fn trash(
        area: Area,
        prompt: &'static str,
        effects: &'static [Effect],
    ) -> Self {
        Self {
            area,
            accepts: |_| true,
            payment: Payment::TrashAsCost,
            benefit: Benefit::Steps(effects),
            optional: true,
            prompt,
            hint: None,
            purpose: crate::selection::PickPurpose::Trash,
            objective: None,
        }
    }

    pub fn intent(&self) -> Option<crate::selection::PickPurpose> {
        self.objective.or(self.purpose.named())
    }
}
