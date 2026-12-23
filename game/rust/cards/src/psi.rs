//! Resolve competing secret bids with card-owned stakes.
use crate::{Effect, ability::Text};

/// Available to observers only after both secret bids are paid and revealed.
#[derive(Clone, Copy, Debug)]
pub struct Bids {
    pub corp: u8,
    pub runner: u8,
    pub first_this_turn: bool,
}

/// What the two bids put at risk. The pilot prices these consequences
/// against its view of the board, independent of labels and execution order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stakes {
    AccessOnlySource,
    AdvanceAndEndRun,
    BonusAccessRd,
    ChooseHq,
    CoreInsteadOfNet,
    CoreOrTag,
    Damage { same: u8, different: u8 },
    DamageAfterDraw { draw: u8, damage: u8 },
    EndRun,
    FireSubroutine,
    ForceEncounter,
    LoseCredits(u8),
    MoveIce,
    NetPerGrip,
    Redirect,
    RepeatIce,
    StealUninstalled,
    TrashResource,
}

#[derive(Debug)]
pub struct Psi {
    pub stakes: Stakes,
    pub same: Text,
    pub different: Text,
    pub on_same: &'static [Effect],
    pub on_different: &'static [Effect],
}

impl Psi {
    pub const fn new(
        stakes: Stakes,
        same: Text,
        different: Text,
        on_same: &'static [Effect],
        on_different: &'static [Effect],
    ) -> Self {
        Self {
            stakes,
            same,
            different,
            on_same,
            on_different,
        }
    }
}
