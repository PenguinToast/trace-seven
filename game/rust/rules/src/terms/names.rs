//! Public action semantics. Spelling belongs to the observation protocol.
//! Sorting and fingerprints of existing decisions also use those names,
//! so adding a variant cannot renumber old choices or change AI memory.

macro_rules! named_terms {
    ($ty:ident { $($name:ident => $key:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
        pub enum $ty {
            $(#[serde(rename=$key)] $name),+
        }
        impl $ty {
            pub const fn key(self) -> &'static str {
                match self { $(Self::$name => $key),+ }
            }
            pub fn from_key(key: &str) -> Option<Self> {
                match key { $($key => Some(Self::$name),)+ _ => None }
            }
        }
        impl std::hash::Hash for $ty {
            fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
                self.key().hash(state)
            }
        }
        impl Ord for $ty {
            fn cmp(&self, other: &Self) -> std::cmp::Ordering {
                self.key().cmp(other.key())
            }
        }
        impl PartialOrd for $ty {
            fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
                Some(self.cmp(other))
            }
        }
    }
}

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

// The empty key is a printed amount with no named purpose. It is distinct
// on the policy wire from a decision without an amount.
named_terms! { PickPurpose {
    Unspecified => "",
    Access => "access",
    AccessLimit => "accessLimit",
    AccessReplacement => "accessReplacement",
    AddAgenda => "addAgenda",
    Advance => "advance",
    CopySub => "copySub",
    DamageOrPoints => "damageOrPoints",
    DamageTrash => "damageTrash",
    Derez => "derez",
    Discard => "discard",
    Draw => "draw",
    Encounter => "encounter",
    FireSub => "fireSub",
    Forfeit => "forfeit",
    GainTypes => "gainTypes",
    GrantCounters => "grantCounters",
    Host => "host",
    HostEvent => "hostEvent",
    HostOnIce => "hostOnIce",
    IncludeInBreach => "includeInBreach",
    InspectGrip => "inspectGrip",
    Install => "install",
    JackOut => "jackOut",
    MarkIce => "markIce",
    Mode => "mode",
    MoveFrom => "moveFrom",
    MoveUpgrade => "moveUpgrade",
    NameArchives => "nameArchives",
    NameDiscard => "nameDiscard",
    NameHeap => "nameHeap",
    Optional => "optional",
    Order => "order",
    PayToSearch => "payToSearch",
    PlaceRevealed => "placeRevealed",
    Play => "play",
    PlayOperation => "playOperation",
    Predict => "predict",
    PreventDamage => "preventDamage",
    PreventTags => "preventTags",
    PreventTrash => "preventTrash",
    PriceSearch => "priceSearch",
    Purge => "purge",
    Recover => "recover",
    RecoverAgenda => "recoverAgenda",
    Recycle => "recycle",
    RemoveAdvancement => "removeAdvancement",
    RemoveBadPublicity => "removeBadPublicity",
    RemoveTags => "removeTags",
    RemoveVirus => "removeVirus",
    RepeatScore => "repeatScore",
    Replace => "replace",
    ReturnToDeck => "returnToDeck",
    RevealAgenda => "revealAgenda",
    RevealForCredits => "revealForCredits",
    Reverse => "reverse",
    Run => "run",
    Search => "search",
    SearchAgendaPile => "searchAgendaPile",
    ShuffleCopy => "shuffleCopy",
    ShuffleHq => "shuffleHQ",
    ShuffleOptional => "shuffleOptional",
    TargetServer => "targetServer",
    TopHq => "topHQ",
    TradeForAccess => "tradeForAccess",
    Trash => "trash",
    TrashHq => "trashHQ",
    Virus => "virus",
}}

impl PickPurpose {
    /// A purpose supplied by a card is required to reach the policy intact.
    /// Only an absent declaration can mean "no purpose" here.
    pub(crate) fn printed(key: &'static str) -> Self {
        Self::from_key(key).unwrap_or_else(|| panic!("unknown printed pick purpose {key:?}"))
    }
}

impl From<trace7_cards::behavior::Confirmation> for PickPurpose {
    fn from(value: trace7_cards::behavior::Confirmation) -> Self {
        use trace7_cards::behavior::Confirmation::*;
        match value {
            Optional => Self::Optional,
            Draw => Self::Draw,
            Forfeit => Self::Forfeit,
            Purge => Self::Purge,
            AccessLimit => Self::AccessLimit,
        }
    }
}
