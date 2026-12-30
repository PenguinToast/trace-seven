//! Public action semantics. Spelling belongs to the observation protocol.
//! Sorting and fingerprints of existing decisions also use those names,
//! so adding a variant cannot renumber old choices or change AI memory.

use trace7_cards::named_terms;
pub use trace7_cards::selection::PickPurpose;

named_terms! { OfferKind {
    Ability => "ability",
    Advance => "advance",
    Choice => "choice",
    Continue => "continue",
    Credit => "credit",
    Draw => "draw",
    DynamicAbility => "dynamic-ability",
    EndTurn => "end-turn",
    Expend => "expend",
    JackOut => "jack-out",
    Keep => "keep",
    Mulligan => "mulligan",
    Play => "play",
    Purge => "purge",
    RemoveTag => "remove-tag",
    Rez => "rez",
    Run => "run",
    RunnerAbility => "runner-ability",
    Score => "score",
    Select => "select",
    TrashResource => "trash-resource",
}}

// Fixture expectations and wire adapters may compare the stable spelling
// without reconstructing an action. Policy decisions use variants.
impl PartialEq<&str> for OfferKind {
    fn eq(&self, value: &&str) -> bool {
        self.key() == *value
    }
}

impl std::fmt::Display for OfferKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.key())
    }
}

impl Default for OfferKind {
    fn default() -> Self {
        Self::Choice
    }
}

named_terms! { AccessKind {
    Ability => "ability",
    Leave => "leave",
    Steal => "steal",
    Trash => "trash",
}}

// No private handle from a retained breaker exception crosses this boundary.
named_terms! { RowAction {
    Break => "break",
    Copy => "copy",
    Fire => "fire",
    Keep => "keep",
    KeepPaid => "keep-paid",
    Order => "order",
}}

impl RowAction {
    pub fn fires(self) -> bool {
        matches!(self, Self::Fire | Self::Copy)
    }
}
