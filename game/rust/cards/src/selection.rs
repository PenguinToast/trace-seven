//! Selections with physical targets. Retain historical serialized names
//! for partially resolved prompts while the generic handlers evolve.
use crate::{CorpEffect, Effect};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Selection {
    #[serde(rename = "SecondInstall")]
    InstallInOtherRemote(u32),
    Swap,
    SwapIn(u32),
    JackOut {
        ice: bool,
        position: usize,
    },
    TrashForNet(u8),
    AdvanceRoot,
    /// Historical checkpoints. New choices use the source’s Played callback.
    ChooseIncomeOrDamage {
        gain: i16,
        draw: u8,
        cap: u8,
    },
    TopOfDeck,
    AdvanceForLoss(i16),
}

pub(crate) const fn selection(effect: Selection) -> Effect {
    Effect::Corp(CorpEffect::SelectCards(effect))
}
