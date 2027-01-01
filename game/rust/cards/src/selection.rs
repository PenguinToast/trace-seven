//! Selections with physical targets and their captured locations.
use crate::{CorpEffect, Effect};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

mod purpose;
pub use purpose::PickPurpose;
pub mod batch;
pub mod breach;

/// A cost paid at the attacked server. Only the printed face and the
/// current or proposed rez state are needed to check a local candidate.
#[derive(Clone, Copy, Debug)]
pub struct SitePayment(pub(crate) fn(&trace7_catalog::Card, bool) -> bool);

impl SitePayment {
    pub fn accepts(self, card: &trace7_catalog::Card, rezzed: bool) -> bool {
        self.0(card, rezzed)
    }

    pub(crate) fn eligible(self, target: Candidate<'_>) -> bool {
        target.attacked && self.accepts(target.card, target.rezzed)
    }
}

/// Each designation stores the chosen server. The card also specifies
/// whether its menu exposes a named mode or a direct server target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Designation {
    Choice,
    Mode,
    Target,
}

impl Designation {
    pub fn has_mode(self) -> bool {
        matches!(self, Self::Mode | Self::Target)
    }
}

/// A card's uninstalled contents. Installed attachments use their normal
/// program or ice host requirements and count toward the installed limit.
#[derive(Clone, Copy, Debug)]
pub struct Storage {
    pub choices: &'static [StorageChoice],
    pub install: Option<StorageInstall>,
    pub batch: Option<StorageBatch>,
    pub side: trace7_catalog::Side,
    pub limit: usize,
    pub distinct: bool,
    pub faceup: Option<bool>,
    pub(crate) accepts: fn(trace7_catalog::PrintId, trace7_catalog::PrintId) -> bool,
}
impl Storage {
    /// The same owner and print constraints apply while selecting a card,
    /// placing a puzzle and proposing a copy for an unseen holding.
    pub fn permits_print(
        &self,
        host: trace7_catalog::PrintId,
        child: trace7_catalog::PrintId,
    ) -> bool {
        child.card().side == self.side && (self.accepts)(host, child)
    }

    pub fn permits(
        &self,
        host: trace7_catalog::PrintId,
        child: trace7_catalog::PrintId,
        faceup: bool,
    ) -> bool {
        self.faceup.is_none_or(|required| required == faceup) && self.permits_print(host, child)
    }

    pub fn choice(&self, step: StorageStep) -> Option<&'static StorageChoice> {
        self.choices.iter().find(|c| c.step == step)
    }

    pub const RUNNER: Self = Self {
        choices: &[],
        install: None,
        batch: None,
        side: trace7_catalog::Side::Runner,
        limit: usize::MAX,
        distinct: false,
        faceup: Some(true),
        accepts: |_, _| true,
    };
    pub const CORP: Self = Self {
        side: trace7_catalog::Side::Corp,
        ..Self::RUNNER
    };
    pub const EQUIPMENT: Self = Self {
        accepts: |_, child| {
            matches!(
                child.card().kind,
                trace7_catalog::Kind::Program | trace7_catalog::Kind::Hardware
            )
        },
        ..Self::RUNNER
    };
    pub const PROGRAMS: Self = Self {
        accepts: |_, child| child.card().kind == trace7_catalog::Kind::Program,
        ..Self::RUNNER
    };
}

/// The semantic address of one of the source's choices. Its position in
/// the definition and its localized question do not affect restoration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StorageStep {
    Host,
    SpendPower,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageArea {
    Grip,
    Held,
}

#[derive(Clone, Copy, Debug)]
pub struct StorageChoice {
    pub step: StorageStep,
    pub area: StorageArea,
    pub prompt: crate::ability::Text,
    pub hint: Option<crate::ability::Text>,
    pub repeat: Option<crate::ability::Text>,
    pub purpose: PickPurpose,
    pub focus: bool,
    pub accept: fn(trace7_catalog::PrintId, i16) -> bool,
    pub resolve: fn(&mut dyn SelectedCard) -> crate::behavior::Result,
}

impl StorageChoice {
    pub const fn host(prompt: crate::ability::Text) -> Self {
        Self {
            step: StorageStep::Host,
            area: StorageArea::Grip,
            prompt,
            hint: None,
            repeat: None,
            purpose: PickPurpose::Unspecified,
            focus: true,
            accept: |_, _| true,
            resolve: |card| card.host(),
        }
    }
}

/// Called at offer and activation. The granted discount is then frozen
/// through target selection and installation, including payment prompts.
#[derive(Clone, Copy, Debug)]
pub struct StorageInstall {
    pub prompt: crate::ability::Text,
    pub mark_used: bool,
    pub discount: fn(InstallContext<'_>) -> i16,
}

pub struct InstallContext<'a> {
    pub own_turn: bool,
    pub used: bool,
    pub rig: &'a mut dyn Iterator<Item = trace7_catalog::PrintId>,
}

/// An optional set of physical copies selected together. No card changes
/// zones until the entire selection has been checked against the source.
#[derive(Clone, Copy, Debug)]
pub struct StorageBatch {
    pub area: BatchArea,
    pub limit: usize,
    pub prompt: crate::ability::Text,
    pub decline: fn(usize) -> crate::ability::Text,
    pub hint: fn(Option<trace7_catalog::PrintId>) -> Option<crate::ability::Text>,
    pub group: Option<&'static str>,
    pub focus: bool,
    pub resolve: fn(&mut dyn SelectedCards) -> crate::behavior::Result,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchArea {
    Grip,
    Stack,
    Reveal(usize),
}

/// The selected copies have left the origin pile together. A card may
/// shuffle before or after hosting them. A declining choice is an empty set.
pub trait SelectedCards {
    fn host(&mut self) -> crate::behavior::Result;
    fn shuffle(&mut self);
    fn draw(&mut self, count: usize) -> crate::behavior::Result;
    fn is_empty(&self) -> bool;
}

/// Mutations and queries on the single revalidated physical choice. The
/// card supplies both the order of operations and any resulting condition.
pub trait SelectedCard {
    fn print(&self) -> trace7_catalog::PrintId;
    fn host(&mut self) -> crate::behavior::Result;
    fn add_power(&mut self, n: i16) -> crate::behavior::Result;
    fn spend_power(&mut self, n: u8) -> crate::behavior::Result<i16>;
    fn can_install_free(&self) -> bool;
    fn install_free(&mut self) -> crate::behavior::Result;
    fn trash(&mut self) -> crate::behavior::Result;
}

/// A private deck filter. The chosen prints annotate the two completed
/// stages even after their physical copies change zones and handles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sift {
    Trash,
    Recover(trace7_catalog::PrintId),
    Arrange {
        trashed: trace7_catalog::PrintId,
        added: trace7_catalog::PrintId,
    },
}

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
        matches!(self, Self::BuyTrash)
    }
}

/// Time range in which a board selection is legal after a successful run.
#[derive(Clone, Copy, Debug)]
pub enum BoardTiming {
    Any,
    ThisTurn(&'static str),
    Response(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct BoardTarget {
    pub side: trace7_catalog::Side,
    pub filter: fn(BoardCard) -> bool,
    pub action: BoardAction,
    pub timing: BoardTiming,
    pub prompt: &'static str,
    pub unavailable: &'static str,
}

/// The first selection can be limited to defending ice. In either case,
/// its partner must be legal in both ice locations, including host slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IceScope {
    Installed,
    ProtectingAttackedServer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExchangeTerms {
    pub first: IceScope,
    pub viruses: u8,
    pub once_per_turn: bool,
}

/// Only the terms and selected copy are needed to resume an exchange.
/// Localized instructions stay on the printed card.
#[derive(Debug)]
pub struct IceExchange {
    pub terms: ExchangeTerms,
    pub prompt: &'static str,
    pub partner: PartnerPrompt,
    pub hint: Option<&'static str>,
    pub verb: Option<&'static str>,
    pub decline: Option<&'static str>,
}

#[derive(Debug)]
pub enum PartnerPrompt {
    Simple(&'static str),
    ByLocation {
        rezzed: &'static str,
        unrezzed: &'static str,
    },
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
    pub fn name(self) -> &'static str {
        match self {
            Self::Stack => "stack",
            Self::Heap => "heap",
            Self::Grip => "grip",
        }
    }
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
    pub distinct: bool,
    pub hand_bonus: Option<(&'static [&'static str], i16)>,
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
        distinct: false,
        hand_bonus: None,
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
    Caissa,
    Virus,
    Deva,
    NonVirus,
}

impl Program {
    pub fn accepts(self, id: trace7_catalog::PrintId) -> bool {
        let card = id.card();
        card.kind == trace7_catalog::Kind::Program
            && match self {
                Self::Caissa => card.has_subtype("caissa"),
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
    /// Printed choice, independent of its order, presentation and price.
    pub key: crate::modes::Key,
    pub label: crate::ability::Text,
    pub mode: Option<&'static str>,
    pub power: u8,
    pub effect: Option<crate::Effect>,
    pub requires_tag: bool,
}

impl Reward {
    pub(crate) const fn new(
        key: crate::modes::Key,
        label: crate::ability::Text,
        effect: crate::Effect,
    ) -> Self {
        Self {
            key,
            label,
            effect: Some(effect),
            power: 0,
            mode: None,
            requires_tag: false,
        }
    }

    pub(crate) const fn power(
        key: crate::modes::Key,
        mode: &'static str,
        label: crate::ability::Text,
        effect: crate::Effect,
    ) -> Self {
        Self {
            mode: Some(mode),
            power: 1,
            ..Self::new(key, label, effect)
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
            key: crate::modes::Key::Decline,
            mode,
            label: crate::ability::Text::Key("Decline"),
            power: 0,
            effect: None,
            requires_tag: false,
        }
    }

    pub fn available(self, power: i16, tags: u16) -> bool {
        power >= i16::from(self.power) && (!self.requires_tag || tags > 0)
    }
}

pub mod trade;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunBoost {
    Link(i16),
    NextRun(i16),
    Strength(i16),
    /// Prior saves selected the icebreaker before paying the source.
    Bind(crate::Event),
    /// The trigger cost is paid. Choose a current icebreaker.
    Grip,
    TurnStrength(i16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourceSubtype {
    Connection,
    Virtual,
}

impl ResourceSubtype {
    pub fn name(self) -> &'static str {
        match self {
            Self::Connection => "connection",
            Self::Virtual => "virtual",
        }
    }
}

/// What a stack search may find, and where the selected card goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StackChoice {
    Equipment(i16),
    RunProgram,
    Resource(ResourceSubtype),
    Program {
        virus: bool,
        discount: i16,
    },
    TemporaryProgram(i16),
    InstallMatching {
        discount: i16,
        attach: bool,
    },
    PlayMatching,
    /// Inspect the top cards in order, install one, trash those left in place.
    InstallFromTop {
        count: u8,
        discount: i16,
    },
    AnyProgram(i16),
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
            Self::Equipment(_)
                | Self::RunProgram
                | Self::Program { .. }
                | Self::Install
                | Self::InstallCopy(_)
                | Self::TemporaryProgram(_)
                | Self::InstallMatching { .. }
                | Self::InstallFromTop { .. }
                | Self::AnyProgram(_)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GripInstall {
    JustFound(u32),
    RevealedTop {
        uid: u32,
        trash_if_uninstalled: bool,
    },
    ReinstallProgram,
    Copy(trace7_catalog::PrintId),
    Connection,
    SameType(trace7_catalog::Kind),
    Resources,
    Hardware,
    Icebreaker,
    Equipment,
    OptionalEquipment,
    Any,
    ProgramsDuringRun,
    ProgramsOnPower,
    UpTo(u8),
    ProgramsUpTo(u8),
    HardwareOrResourcesUpTo(u8),
    PrintedCostAtMost(i16),
    Programs,
}

impl GripInstall {
    /// Apply the same consequence whether no installation was legal or the
    /// Runner skipped the offered installation.
    pub fn trash_on_skip(self) -> Option<u32> {
        match self {
            Self::RevealedTop {
                uid,
                trash_if_uninstalled: true,
            } => Some(uid),
            _ => None,
        }
    }

    pub fn next_install(self) -> Option<Self> {
        match self {
            Self::UpTo(n) if n > 1 => Some(Self::UpTo(n - 1)),
            Self::ProgramsUpTo(n) if n > 1 => Some(Self::ProgramsUpTo(n - 1)),
            Self::HardwareOrResourcesUpTo(n) if n > 1 => Some(Self::HardwareOrResourcesUpTo(n - 1)),
            _ => None,
        }
    }

    pub fn optional(self) -> bool {
        matches!(
            self,
            Self::JustFound(_)
                | Self::OptionalEquipment
                | Self::RevealedTop { .. }
                | Self::Hardware
                | Self::UpTo(_)
                | Self::ProgramsUpTo(_)
                | Self::HardwareOrResourcesUpTo(_)
                | Self::Icebreaker
                | Self::Connection
                | Self::SameType(_)
                | Self::Copy(_)
        )
    }
}

/// Unrestricted type declarations use the same order for both players.
/// Instructions with a different printed sequence supply their own slice.
pub const CARD_TYPES: &[trace7_catalog::Kind] = {
    use trace7_catalog::Kind::*;
    &[
        Event, Hardware, Program, Resource, Agenda, Asset, Ice, Operation, Upgrade, Identity,
    ]
};

/// A declaration identifies a card kind. Only then can the effect bind
/// actual copies from the grip, HQ or installed rig.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Inspection {
    /// Choose one kind, then reveal the grip to both players.
    Name(GripMatch),
    TrashNamed(trace7_catalog::Kind),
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

impl Inspection {
    /// Presentation order may differ, even when two declarations accept
    /// exactly the same kinds. Persist the selected kind itself.
    pub fn types(self) -> &'static [trace7_catalog::Kind] {
        use trace7_catalog::Kind::*;
        match self {
            Self::Name(GripMatch::Gain(_)) => &[
                Event, Resource, Program, Hardware, Asset, Ice, Operation, Upgrade, Agenda,
                Identity,
            ],
            Self::NameInstalled { .. } => &[Event, Hardware, Program, Resource, Identity],
            Self::Name(_) => CARD_TYPES,
            _ => &[],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GripMatch {
    InspectToTrash,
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
    /// Pay by trashing the source, then approach ice in the same position
    /// on a central server. The physical target survives intervening triggers.
    TrashToReapproach,
    Reapproach,
    RezOrReturn,
}

/// Rules attached to the source of a successful run, resolved before breach.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Instead {
    Execute(RunInstruction),
    PayForTagAccess,
    PlaceHqSample(u8),
    PlaceHq {
        previous: Option<(u32, bool)>,
        card: Option<u32>,
    },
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
    InstallFromStack {
        discount_per_ice: i16,
        tags: u8,
    },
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
    TrashToAvoid(u8),
    Remove(u8),
    Amount(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VirusGrant {
    /// Add one to any installed card after paying the source's trash cost.
    Installed,
    /// Add a counter to a virus program, with the option to decline.
    Program,
    /// Move one from this card to a virus program, with the option to decline.
    Transfer,
    /// Move one to any other in-play card with virus counters.
    Bearing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunnerPile {
    #[serde(alias = "StoreFacedown")]
    StoreGrip(u8),
    Storage(StorageStep),
    RetrieveHosted(u32),
    ReturnHostedHq {
        host: u32,
        count: u8,
    },
    CorpDerez,
    CorpRez,
    ReturnInstalled(u32),
    InstallProgramFree(u32),
    Trade,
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
    MoveCards {
        movement: batch::Movement,
        limit: Option<u8>,
    },
    TakeProgram(u8),
    OrderPrefix {
        count: u8,
        bottom: bool,
    },
    TrashPrefix(u8),
    SwapUnrezzedIce,
    HostOnResource,
    AgendaOrPeek(u8),
    RevealSubtype(ResourceSubtype),
    OfferHeapPair,
    RemoveFromPair([u32; 2]),
    /// Optionally put one of the top N cards on the bottom.
    Look(u8),
    RecoverOne,
    BottomProgram,
    RecycleDifferent(u8),
    RecycleTrash(u16),
    ChallengeIce {
        site: usize,
        bonus: u8,
    },
    ReserveInstall {
        host: u32,
        keep: u8,
    },
    ReserveProgram(u32),
    ReserveRecycle {
        host: u32,
        keep: u8,
    },
    Recycle(u8),
    RunToll(usize),
    TrashBeforeRun(u8),
    TrashGrip(u8),
    TrashOne,
    TrashToWeakenIce(i16),
    DerezIce,
    DerezMany(u8),
    TrashNewIce,
    TrashArchivedCopy,
    TrashCorp(u8),
    TrashPassedIce,
    VirusOnEmpty(i16),
    VirusOnCorp,
    TrashAsCost(u8),
    TrashConnection,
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
    Expose,
    ExposeRoot,
    ExposeIce,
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
    pub tags: u16,
}

#[derive(Debug, Clone, Copy)]
pub enum Destination {
    /// A compulsory trash following a chosen branch can resolve its sole
    /// target in Smart timing. A trash requiring review waits for the player.
    Trash {
        review: bool,
    },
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
    ShuffleIntoStack,
    Stack,
    StackBottom,
    Removed,
}

impl Destination {
    /// Which choices need a player even when a single legal target remains.
    pub fn requires_trash_review(self) -> bool {
        matches!(
            self,
            Self::Trash { review: true }
                | Self::TrashFor(_)
                | Self::TrashForQuoted(_)
                | Self::TrashForCost
                | Self::MatchTrashCost
                | Self::TrashAsCost
                | Self::TrashForStrength(_)
                | Self::AdvancementCredits { trash: true, .. }
                | Self::RevealAndTrash
        )
    }
}

/// The Corp picks an installed Runner card. The Runner chooses the
/// consequence, without returning the target selection to the Corp.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Penalty {
    AccessOrLosePoint,
    TrashOrMeat(u8),
    TagsOrStack(u8),
}

#[derive(Debug)]
pub struct Target {
    pub prompt: &'static str,
    /// Optional second localized phrase joined to the target prompt.
    pub detail: Option<&'static str>,
    pub purpose: PickPurpose,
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
        purpose: PickPurpose::Unspecified,
        destination: Destination::Grip,
        ..Self::trash(|_| true)
    };

    pub const TRASH_PROGRAM: Self = Self {
        prompt: "Trash a program",
        ..Self::trash(|t| t.faceup && t.card.kind == trace7_catalog::Kind::Program)
    };

    pub const fn trash(eligible: fn(Candidate<'_>) -> bool) -> Self {
        Self {
            prompt: "Trash",
            detail: None,
            purpose: PickPurpose::Trash,
            focus: true,
            owner: Some(trace7_catalog::Side::Runner),
            optional: false,
            remote_root: false,
            runner_first: false,
            eligible,
            destination: Destination::Trash { review: true },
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

    pub fn from_id(server: &str) -> Option<Self> {
        match server {
            "hq" => Some(Self::Hq),
            "rd" => Some(Self::Rd),
            "archives" => Some(Self::Archives),
            id => id.strip_prefix("remote")?.parse().ok().map(Self::Remote),
        }
    }
}

impl FollowUp {
    pub fn bind(&self, server: &str, ice: bool, position: usize) -> Result<Effect, &'static str> {
        let site = Site::from_id(server).ok_or("Unknown swap server")?;
        Ok((self.effect)(Slot {
            site,
            ice,
            position,
        }))
    }
}

impl Selection {
    /// Filtering R&D trashes one of the inspected cards and puts all
    /// remaining cards into HQ. A short deck can reduce the inspected count.
    pub const fn kept_after_filter(inspected: usize) -> usize {
        inspected.saturating_sub(1)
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
    PreserveAdvancement {
        counters: i16,
        target: Option<u32>,
    },
    PreventNetForCredits(i16),
    ReplaceNetWithCore(i16),
    SwapRoot(Option<u32>),
    OfferRootSwap,
    OfferExit {
        purpose: bool,
    },
    SwapOnAccess,
    AccessReplacement(u32),
    ReplaceOnApproach,
    ForfeitForRez {
        count: u8,
        per_point: i16,
    },
    DiscountedIce {
        left: u8,
        discount: i16,
    },
    /// Unrezzed interrupts offer a normal rez before the optional prevention.
    InterruptRez,
    ExposureCost(i16),
    ProtectBreak,
    WakeIce(i16),
    EncounterHosted(u32),
    ArchiveOperation,
    PaidTransaction,
    AwardAdvancement {
        total: u8,
        remaining: u8,
    },
    Alliance,
    GrantedPlay,
    ProtectCopies(u8),
    TrashProgramToExit,
    DestroyServer,
    TraceDestroyed(i16),
    ChooseFiringIce,
    RezToFire,
    CopyRunnerScored,
    OfferRun(Option<crate::Central>),
    OptionalFireIce,
    RevealArchivedIce,
    FireIce,
    FireAndTrash(u32),
    ConfirmFire {
        ice: u32,
        /// Original number for the confirmation, never used to address the effect.
        row: u16,
        instruction: crate::ice::Template,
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
    SpendForAgenda,
    ProtectAgenda(i16),
    RevealToProtect,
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
    InstallInOtherRemote(crate::orders::InstallSite),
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
    TrashInstalledRunner,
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
    /// CR 7.4.6a. The Runner decides whether a new root joins this breach.
    IncludeInBreach,
    /// The new root replaced the card the Runner just accessed.
    IncludeReplacement,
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

/// The one-shot choices of an event that initiated a run. A deferred cost
/// stores the physical target, not a menu index or callback.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunInstruction {
    DerezProtector,
    RestoreIce,
    RemoveToRun,
    SourceTag(u8),
    AllModesAtThreat(u8),
    InstallFacedown(u8),
    MatchRigCosts(u8),
    HostOnCorpScore,
    DivideHand,
    ChoosePile,
    ChargeFirstUnrezzed(i16),
    DerezUpTo(i16),
    SecretBid,
    Guess(i16),
    ChooseBypass,
    ActivateInHeap,
    TrashAccess(u32),
    TrashUnlessProtected(u32),
    Protect { target: u32, cost: i16 },
    RemovePrint(u32),
    TrashDefenses,
    TurnRigFacedown,
    TrashMatchingIce(u32),
    OfferPassedIce(u32),
    PayWithRig { target: u32, count: usize },
    TrashPassedIce(u32),
    RecoverInstead,
    RecoverCount(usize),
    PickFromHeap(usize),
}

/// Choices made while a specific effect is pending on the resolution stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Interrupt {
    RemoveToContinue,
    TrashToReduce,
    TrashForTrace,
    PreventThreat,
    ChooseThreat,
}
