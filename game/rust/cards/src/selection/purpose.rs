//! Named operations on printed instructions and their legal choices.
//! Only adapters need the stable observation and recording keys.

#[doc(hidden)]
#[macro_export]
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

// The empty key is a printed amount with no named purpose. It is distinct
// on the policy wire from a decision without an amount.
named_terms! { PickPurpose {
    Unspecified => "",
    Access => "access",
    AccessLimit => "accessLimit",
    AccessReplacement => "accessReplacement",
    AddAgenda => "addAgenda",
    Advance => "advance",
    Blank => "blank",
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
    RemoveFromGame => "removeFromGame",
    RemoveTags => "removeTags",
    RemoveVirus => "removeVirus",
    RepeatScore => "repeatScore",
    Replace => "replace",
    ReturnToDeck => "returnToDeck",
    ReturnToHq => "returnToHQ",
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
    TaxRez => "taxRez",
    TopHq => "topHQ",
    TradeForAccess => "tradeForAccess",
    Trash => "trash",
    TrashHq => "trashHQ",
    TurnFaceup => "turnFaceup",
    Virus => "virus",
}}

impl PickPurpose {
    pub const fn named(self) -> Option<Self> {
        match self {
            Self::Unspecified => None,
            purpose => Some(purpose),
        }
    }

    /// Board-target controls and portable scripts historically use one
    /// explicit marker. The prompt supplies all other target verbs.
    pub fn board_marker(self) -> Option<Self> {
        (self == Self::Trash).then_some(self)
    }
}

// Describe the selected copy's operation, independently of whether the
// printed instruction has already been paid or the source is still in play.
impl From<super::BoardAction> for PickPurpose {
    fn from(action: super::BoardAction) -> Self {
        use super::BoardAction as B;
        use PickPurpose::*;
        match action {
            B::RehostNonAi { .. } => Host,
            B::RemoveForNonVirus => RemoveFromGame,
            B::PayToDerezRecentIce | B::TrashToDerez | B::Derez => Derez,
            B::TurnFaceup => TurnFaceup,
            B::Blank => Blank,
            B::TaxRez(_) => TaxRez,
            B::ReturnToHq => ReturnToHq,
            B::Trash | B::BuyTrash => Trash,
        }
    }
}

impl From<crate::behavior::Confirmation> for PickPurpose {
    fn from(value: crate::behavior::Confirmation) -> Self {
        use crate::behavior::Confirmation::*;
        match value {
            Optional => Self::Optional,
            Draw => Self::Draw,
            Forfeit => Self::Forfeit,
            Purge => Self::Purge,
            AccessLimit => Self::AccessLimit,
        }
    }
}
