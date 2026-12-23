//! Selections with physical targets and their captured locations.
use crate::{CorpEffect, Effect};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// Public facts about an installed card for a Runner target selection.
pub struct BoardCard {
    pub print: Option<trace7_catalog::PrintId>,
    pub ice: bool,
    pub remote: bool,
    pub faceup: bool,
    pub rezzed: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum BoardAction {
    RehostNonAi { optional: bool },
    RemoveForNonVirus,
    PayToDerezRecentIce,
    TurnFaceup,
    Blank,
    TaxRez(i16),
    ReturnToHq,
    Trash,
    TrashToDerez,
    Derez,
    BuyTrash,
}

impl BoardAction {
    pub fn preselect(self) -> bool {
        matches!(self, Self::BuyTrash | Self::TrashToDerez)
    }

    pub fn purpose(self) -> &'static str {
        if matches!(self, Self::Trash | Self::BuyTrash) {
            "trash"
        } else {
            ""
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BoardTarget {
    pub side: trace7_catalog::Side,
    pub filter: fn(BoardCard) -> bool,
    pub action: BoardAction,
    pub after_hq: bool,
    pub prompt: &'static str,
    pub unavailable: &'static str,
}

/// An effect may restrict a search more than a normal install. Some
/// programs must retain their ordinary ice attachment instead of hosting.
#[derive(Clone, Copy, Debug)]
pub struct ProgramSearch {
    pub accepts: fn(trace7_catalog::PrintId) -> bool,
    pub prompt: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProgramArea {
    Stack,
    Heap,
    Grip,
}

impl ProgramArea {
    pub const ALL: [Self; 3] = [Self::Stack, Self::Heap, Self::Grip];
    pub fn label(self) -> &'static str {
        match self {
            Self::Stack => "Stack",
            Self::Heap => "Heap",
            Self::Grip => "Grip",
        }
    }
}

/// A rig host accepts an installed program rather than a facedown card.
/// Card limits and printed MU limits apply to direct children only.
#[derive(Clone, Copy, Debug)]
pub struct ProgramHost {
    pub kind: trace7_catalog::Kind,
    pub accepts: fn(trace7_catalog::PrintId) -> bool,
    pub slots: usize,
    pub capacity: i16,
    pub capacity_per_copy: bool,
    pub discount: i16,
    pub waive_memory: bool,
    pub protected_virus: i16,
    pub ordinary: bool,
    pub search: Option<ProgramSearch>,
}

impl ProgramHost {
    pub const ANY: Self = Self {
        kind: trace7_catalog::Kind::Program,
        accepts: |_| true,
        slots: usize::MAX,
        capacity: i16::MAX,
        capacity_per_copy: false,
        discount: 0,
        waive_memory: false,
        protected_virus: 0,
        ordinary: true,
        search: None,
    };
    pub const FREE_MEMORY: Self = Self {
        waive_memory: true,
        ..Self::ANY
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Program {
    Virus,
    Deva,
    NonVirus,
}

impl Program {
    pub fn accepts(self, id: trace7_catalog::PrintId) -> bool {
        let card = id.card();
        card.kind == trace7_catalog::Kind::Program
            && match self {
                Self::Virus => card.has_subtype("virus"),
                Self::NonVirus => !card.has_subtype("virus"),
                Self::Deva => card.has_subtype("deva"),
            }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Rewards {
    pub prompt: Option<&'static str>,
    pub options: &'static [Reward],
}

#[derive(Clone, Copy, Debug)]
pub struct Reward {
    pub label: crate::ability::Text,
    pub mode: Option<&'static str>,
    pub power: u8,
    pub effect: Option<crate::Effect>,
    pub requires_tag: bool,
}

impl Reward {
    pub(crate) const fn new(label: crate::ability::Text, effect: crate::Effect) -> Self {
        Self {
            label,
            effect: Some(effect),
            power: 0,
            mode: None,
            requires_tag: false,
        }
    }

    pub(crate) const fn power(
        mode: &'static str,
        label: crate::ability::Text,
        effect: crate::Effect,
    ) -> Self {
        Self {
            mode: Some(mode),
            power: 1,
            ..Self::new(label, effect)
        }
    }

    pub(crate) const fn if_tagged(self) -> Self {
        Self {
            requires_tag: true,
            ..self
        }
    }

    pub(crate) const fn decline(mode: Option<&'static str>) -> Self {
        Self {
            mode,
            label: crate::ability::Text::Key("Decline"),
            power: 0,
            effect: None,
            requires_tag: false,
        }
    }

    pub fn available(self, power: i16, tags: u8) -> bool {
        power >= i16::from(self.power) && (!self.requires_tag || tags > 0)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RigTrade {
    pub prompt: &'static str,
    pub exchange: Exchange,
}

#[derive(Clone, Copy, Debug)]
pub enum Exchange {
    TrashFor(i16),
    TrashForReward,
    TrashForPrice { draw: u8 },
    ReturnNonVirusTrojan { store: i16 },
}

impl Exchange {
    pub fn accepts(self, print: trace7_catalog::PrintId) -> bool {
        match self {
            Self::TrashFor(_) | Self::TrashForReward | Self::TrashForPrice { .. } => true,
            Self::ReturnNonVirusTrojan { .. } => {
                print.card().has_subtype("trojan") && !print.card().has_subtype("virus")
            }
        }
    }

    pub fn returns(self) -> bool {
        matches!(self, Self::ReturnNonVirusTrojan { .. })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunBoost {
    Link(i16),
    NextRun(i16),
    Strength(i16),
    TrashForGrip,
    TurnStrength(i16),
}

/// What a stack search may find, and where the selected card goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StackChoice {
    Program {
        virus: bool,
        discount: i16,
    },
    TemporaryProgram(i16),
    /// Take any card without revealing it.
    Take,
    Hardware,
    Connection,
    RevealCopy(trace7_catalog::PrintId),
    MillCopies(trace7_catalog::PrintId),
    Install,
    InstallCopy(trace7_catalog::PrintId),
}

impl StackChoice {
    pub fn installs(self) -> bool {
        matches!(
            self,
            Self::Program { .. } | Self::Install | Self::InstallCopy(_) | Self::TemporaryProgram(_)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GripInstall {
    JustFound(u32),
    RevealedTop(u32),
    ReinstallProgram,
    Copy(trace7_catalog::PrintId),
    Connection,
    SameType(trace7_catalog::Kind),
    Resources,
    Hardware,
    Icebreaker,
    Equipment,
    Any,
    /// An unrestricted discounted install was optional before card pool 6.
    Discounted,
    ProgramsDuringRun,
    ProgramsOnPower,
    ProgramsUpTo(u8),
    PrintedCostAtMost(i16),
    Programs,
}

impl GripInstall {
    pub fn optional(self, pool_version: u8) -> bool {
        matches!(
            self,
            Self::JustFound(_)
                | Self::RevealedTop(_)
                | Self::Hardware
                | Self::ProgramsUpTo(_)
                | Self::Icebreaker
                | Self::Connection
                | Self::SameType(_)
                | Self::Copy(_)
        ) || (matches!(self, Self::Equipment | Self::Discounted) && pool_version < 6)
    }
}

/// Type declarations are menu indexes. Only after a declaration does
/// the effect bind actual copies from the grip, HQ, or the installed rig.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Inspection {
    /// Choose one kind, then reveal the grip to both players.
    Name(GripMatch),
    AdvanceThenName {
        amount: u8,
        next: GripMatch,
    },
    PayForAdvancement(i16),
    PlacePaid(i16),
    ShuffleGrip {
        kind: trace7_catalog::Kind,
        max: u8,
    },
    RevealGripToTrash(u16),
    TrashGrip(u16),
    RevealHq(u8),
    ShuffleHq(u8),
    /// A Runner may prevent each trash separately. All losses are simultaneous.
    NameInstalled {
        price: i16,
    },
    Save {
        kind: trace7_catalog::Kind,
        price: i16,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GripMatch {
    Shuffle(u8),
    BuyAdvancements,
    Gain(i16),
}

/// Resolve one access outside a run, followed by an optional second
/// access. Follow-up instructions are saved alongside ordinary effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Aside {
    FromTop(u8),
    Pick,
    Access,
    Grip,
    Resume,
    Finish,
}

/// Numeric predictions are made for a run. A subtype prediction is
/// resolved against a selected piece of ice only after a successful expose.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Prediction {
    Number(u8),
    CheckAccess(u32),
    NameClass,
    Expose(crate::Class),
    ReturnMatch(u32, crate::Class),
}

/// Re-evaluate the passed subject after trashing the installed source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Passing {
    /// Offer the Runner a trash cost. Only then ask for a target.
    TrashForCopy,
    TrashToForceRez,
    SwapOnce,
    MillForFired,
    TrashRd(u16),
    FollowCopy,
    RezOrReturn,
}

/// Rules attached to the source of a successful run, resolved before breach.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Instead {
    Transfer {
        limit: u8,
        multiplier: u8,
        tags: u8,
    },
    PayToDrain,
    TrashPerClick,
    TrashRoot,
    ShuffleRoot,
    ShuffleUnadvancedRoot,
    RevealHq,
    TrashTopRd(u8),
    HeapProgram,
    OrderRd(u8),
    RevealAndTrash {
        count: u8,
        reward: i16,
    },
    RestoreAndTrash(u8),
    OrderHand,
    /// Swap any number of pairs. The chosen first ice can be reselected.
    SwapPairs(Option<u32>),
    /// Reveal copies of the source to increase the number of cards trashed.
    RevealToMill(u8),
    RemoveAdvancement {
        limit: u8,
        target: Option<u32>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
/// A numbered tag-removal option can include the verb or only the amount.
pub enum TagOffer {
    /// A credit per removed tag from the installed ability budget.
    PayToRemove,
    /// Spend ability credits per incoming tag avoided.
    PayToAvoid(i16),
    Remove(u8),
    Amount(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VirusGrant {
    /// Add a counter to a virus program, with the option to decline.
    Program,
    /// Move one from this card to a virus program, with the option to decline.
    Transfer,
    /// Move one to any other in-play card with virus counters.
    Bearing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoubleFor {
    Directive,
}

impl DoubleFor {
    pub fn subtype(self) -> &'static str {
        match self {
            Self::Directive => "directive",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunnerPile {
    StoreFacedown(u8),
    StoreNonProgram,
    StartProject,
    AdvanceProject(u32),
    TrashToInstall,
    ReturnUnrezzed(trace7_catalog::Side),
    ExposeOptional,
    InstallFacedown,
    OmitStartingCard,
    CreateEvents,
    ReplayEvent {
        free: bool,
    },
    ExtraEvent,
    RecoverFaction,
    SwapStolen(u32),
    TrashHardwareToStore(i16),
    PlayHeld,
    ShuffleHeld(u8),
    TakeHeld,
    ExpiringInstall,
    /// Return only a card which remains in the grip from this draw batch.
    BottomDrawn {
        first: u64,
        count: u16,
    },
    ShuffleFromGrip,
    TrashCopies(u8),
    TakeProgram(u8),
    OrderPrefix {
        count: u8,
        bottom: bool,
    },
    OfferHeapPair,
    RemoveFromPair([u32; 2]),
    /// Optionally put one of the top N cards on the bottom.
    Look(u8),
    RecoverOne,
    BottomProgram,
    RecycleDifferent(u8),
    Recycle(u8),
    RunToll(u8),
    TrashGrip(u8),
    TrashOne,
    TrashToWeakenIce(i16),
    TrashPrograms {
        limit: u8,
        gain: i16,
    },
    Forfeit,
    DerezIce,
    DerezMany(u8),
    TrashNewIce,
    TrashPassedIce,
    VirusOnEmpty(i16),
    VirusOnCorp,
    BottomAndDraw,
    TrashAsCost(u8),
    VirusOnGains(i16),
    AddPrimarySubtypes,
    AccessRoot,
    AdvanceRemote {
        limit: u8,
        reward: i16,
    },
    ExposeRemote,
    TrashForPrice(trace7_catalog::Kind),
    BlockRemoteRez,
    WatchRez,
    ForceRez,
    TrashForDraw {
        limit: u8,
        double_for: DoubleFor,
    },
    Expose,
    ExposeRoot,
    PredictExposure {
        kind: trace7_catalog::Kind,
        reward: i16,
    },
    ExposeMany(u8),
}

/// Distinct zones imply distinct visibility, ordering and shuffle rules.
/// The optional heap pair is committed together after the second answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToGrip {
    Heap { first_virus: Option<u32> },
    Top { count: u8, max: u8 },
    Breaker,
    Installed { max: u8, optional: bool },
}

impl ToGrip {
    pub fn group(self) -> Option<(usize, &'static str)> {
        match self {
            Self::Top { max, .. } if max > 1 => Some((max.into(), "Select")),
            Self::Installed { max, .. } if max > 1 => Some((max.into(), "Return")),
            _ => None,
        }
    }

    pub fn optional(self) -> bool {
        matches!(
            self,
            Self::Heap { .. } | Self::Breaker | Self::Installed { optional: true, .. }
        )
    }
}

/// A printed predicate receives only the card being evaluated and the
/// public terms of the choice. The winning margin is captured in the task.
pub struct Candidate<'a> {
    pub card: &'a trace7_catalog::Card,
    pub rezzed: bool,
    pub attacked: bool,
    pub source: bool,
    pub same_print: bool,
    pub advanceable: bool,
    pub advancement: i16,
    pub can_score: bool,
    pub power: i16,
    pub faceup: bool,
    pub runner_faction: &'a str,
    pub margin: i32,
    pub tags: u8,
}

#[derive(Debug, Clone, Copy)]
pub enum Destination {
    Trash,
    TrashFor(i16),
    TrashForQuoted(i16),
    TrashForCost,
    /// Trash a card, then constrain the second selection by its printed cost.
    MatchTrashCost,
    Score,
    GrantSubroutine,
    /// Amount derived from the source's advancement at resolution.
    Advance(fn(i16) -> u8),
    AdvanceAndLock(u8),
    MoveAdvancement(u8),
    MarkWhileRezzed {
        ice_subtype: Option<&'static str>,
    },
    ReturnToRd,
    TrashAsCost,
    SpendAdvancementFor(i16),
    PayToAdvance(u8),
    TrashForStrength(i16),
    OfferCounters(crate::orders::Counter, u8),
    AdvancementCredits {
        per: i16,
        trash: bool,
    },
    TrashUnlessTag,
    OfferPenalty(Penalty),
    RevealAndTrash,
    Grip,
    Stack,
    StackBottom,
    Removed,
}

/// The Corp picks an installed Runner card. The Runner chooses the
/// consequence, without returning the target selection to the Corp.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Penalty {
    TrashOrMeat(u8),
    TagsOrStack(u8),
}

#[derive(Debug)]
pub struct Target {
    pub prompt: &'static str,
    /// Optional second localized phrase joined to the target prompt.
    pub detail: Option<&'static str>,
    pub purpose: &'static str,
    pub focus: bool,
    pub owner: Option<trace7_catalog::Side>,
    pub optional: bool,
    pub remote_root: bool,
    /// For mixed-side selections the printed list fixes the action order.
    pub runner_first: bool,
    pub eligible: fn(Candidate<'_>) -> bool,
    pub destination: Destination,
}

impl Target {
    pub const RETURN_TO_GRIP: Self = Self {
        prompt: "Return an installed card to the grip",
        purpose: "",
        destination: Destination::Grip,
        ..Self::trash(|_| true)
    };

    pub const fn trash(eligible: fn(Candidate<'_>) -> bool) -> Self {
        Self {
            prompt: "Trash",
            detail: None,
            purpose: "trash",
            focus: true,
            owner: Some(trace7_catalog::Side::Runner),
            optional: false,
            remote_root: false,
            runner_first: false,
            eligible,
            destination: Destination::Trash,
        }
    }
}

#[derive(Debug)]
pub struct Swap {
    pub outgoing: &'static str,
    pub outgoing_hint: &'static str,
    pub incoming: &'static str,
    pub incoming_hint: &'static str,
    pub after: Option<FollowUp>,
}

impl crate::Definition {
    pub fn target(&self) -> Option<&Target> {
        match self.order_rule {
            Some(
                crate::orders::Rule::Target(rule)
                | crate::orders::Rule::TargetThenInstall { target: rule, .. },
            ) => Some(rule),
            _ => None,
        }
    }

    pub fn swap(&self) -> Option<&Swap> {
        match self.order_rule {
            Some(crate::orders::Rule::Swap(rule)) => Some(rule),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub struct FollowUp {
    pub prompt: &'static str,
    pub effect: fn(Slot) -> Effect,
}

/// A placement can open other decisions before its originating ability
/// resumes. Bind the location once, before either card leaves its zone.
pub struct Slot {
    pub site: Site,
    pub ice: bool,
    pub position: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Site {
    Hq,
    Rd,
    Archives,
    Remote(u16),
}

impl Site {
    pub fn id(self) -> Cow<'static, str> {
        match self {
            Self::Hq => "hq".into(),
            Self::Rd => "rd".into(),
            Self::Archives => "archives".into(),
            Self::Remote(n) => format!("remote{n}").into(),
        }
    }
}

impl FollowUp {
    pub fn bind(&self, server: &str, ice: bool, position: usize) -> Result<Effect, &'static str> {
        let site = match server {
            "hq" => Site::Hq,
            "rd" => Site::Rd,
            "archives" => Site::Archives,
            id => id
                .strip_prefix("remote")
                .and_then(|s| s.parse().ok())
                .map(Site::Remote)
                .ok_or("Unknown swap server")?,
        };
        Ok((self.effect)(Slot {
            site,
            ice,
            position,
        }))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Selection {
    PutOnTop,
    /// Each chosen copy moves immediately. Shuffle only after all picks.
    RecycleAgendas {
        limit: u8,
        moved: u8,
    },
    SearchMatching,
    SearchToHq,
    ReturnForInstall,
    ReturnInstalled,
    TrashProgramToExit,
    DestroyServer,
    TraceDestroyed(i16),
    ChooseFiringIce,
    RevealArchivedIce,
    FireIce,
    FireAndTrash(u32),
    ConfirmFire {
        ice: u32,
        row: u16,
    },
    PeekForSwap(u8),
    SwapWithRd {
        top: u8,
        chosen: Option<u32>,
    },
    UninstallBreaker,
    BottomUsedBreaker,
    HostAndRez(i16),
    BoostIce {
        local: bool,
        power: u8,
    },
    PayToBoostIce(u32),
    OptionalRez {
        uid: u32,
        discount: i16,
    },
    RezHosted {
        uid: u32,
        discount: i16,
    },
    ScoreByAdvancement,
    ExchangeIce(Option<u32>),
    OfferPaidRootAdvancement(i16),
    InstallDrawn(u32),
    SearchToTop,
    ScoreMatchingPower,
    RevealAndProtect,
    SpendAgenda,
    RecycleAgendaForPoints,
    ChooseTransferDestination,
    MoveToRezzedIce(u32),
    Transfer {
        from: Option<u32>,
        to: Option<u32>,
    },
    OfferAdvancement,
    BottomAgenda {
        archives: bool,
    },
    ChooseRez(i16),
    InstallFromArchives,
    ReturnFromArchives,
    OutsideRdAmount,
    DamageOrPoints {
        damage: i16,
        points: i16,
    },
    ShuffleExcept {
        spend: i16,
        per_card: i16,
    },
    JackOutOrCore(u8),
    InstallDrawnIce {
        uid: u32,
        discount: i16,
    },
    SwapDrawn(u32),
    RevealGrip,
    TrashRevealedGrip,
    EncounterLocalIce,
    RevealCopyToEncounter(u32),
    SwapHere(u32),
    TrashToRepeat(u32),
    DerezToBoost {
        ice: u32,
        amount: i16,
    },
    TraceForRequirement(u32),
    SearchSubtype(u8),
    PayTrash,
    OfferFaceup,
    FilterRd(u8),
    RevealToHq(u8),
    OrderTop(u8),
    DerezCopies(u16),
    InstallInOtherRemote(u32),
    Swap,
    SwapIn(u32),
    SwapApproached,
    JackOut {
        ice: bool,
        position: usize,
        site: Site,
    },
    TrashFromHq,
    TrashOrReveal,
    TrashRunnerUpTo(i16),
    TrashEquipment(i16),
    /// Commit both targets together, including when the first type is absent.
    TrashKinds {
        kind: trace7_catalog::Kind,
        next: Option<trace7_catalog::Kind>,
    },
    SwapScored(Option<u32>),
    AdvanceRoot,
    AdvanceProtectingIce,
    OfferFirstAdvancement,
    TopOfDeck,
    ReturnTop,
    BottomHq,
    BottomDrawn,
    Installed {
        margin: i32,
    },
    TagToPreventTrash,
    PenaltyFor(u32, Penalty),
}

pub(crate) const fn selection(effect: Selection) -> Effect {
    Effect::Corp(CorpEffect::SelectCards(effect))
}

/// Distinct events created from the pinned card pool, held on a source.
#[derive(Clone, Copy, Debug)]
pub struct EventSupply {
    pub subtype: &'static str,
    pub prompt: &'static str,
    pub count: u8,
    pub viruses: i16,
}
