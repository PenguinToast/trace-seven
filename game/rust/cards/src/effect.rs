//! Primitive instructions and serializable work remaining at a choice.
use crate::{ApproachOffer, Event, Orders, Run, Selection, behavior};
use serde::{Deserialize, Serialize};
use trace7_catalog::Side;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Effect {
    SetFace(u8),
    /// A printed rez payment, with the pre-exchange price locked in.
    RezPayment(i16),
    TrashHosted,
    /// Choose from the grip in the order the cards should be drawn.
    StackFromGrip(u8),
    /// Start or resume the contest declared by the originating ability or row.
    Trace(crate::trace::Bid),
    LoseClicks(Side, u8),
    /// Resume the card's own handler by the event that triggered it.
    Resolve(Event),
    /// Choose the next source of a simultaneous event.
    Order(Event),
    Damage(behavior::Damage, u8),
    /// Suffered as a cost, outside the prevention window.
    DamageCost(behavior::Damage, u8),
    /// Installation damage subject to protection from cybernetics.
    CyberneticDamage(behavior::Damage, u8),
    /// The Runner selects one of the top n+1 cards before drawing n.
    BottomBeforeDraw(u16),
    Gain(i16),
    GainPerTag,
    GainClicks(u8),
    Draw(u8),
    LoseClick,
    Load(i16),
    CompanionUpkeep,
    Take(i16),
    TakeAll,
    TrashSelf,
    OptionalDraw(u8),
    OptionalRezIce,
    RezFree,
    /// Select up to this many distinct copies, then rez the entire group.
    SelectRezIce(u8),
    AdvancePrevious(u8),
    TrashProgramOrHardware,
    GainOrDraw {
        chooser: Side,
        credits: i16,
        cards: u8,
        both_if_tagged: bool,
    },
    PayPerAdvancedIce(i16),
    EndUnlessPay {
        credits: i16,
        clicks: u8,
    },
    Tag(u8),
    UnpreventableTag(u8),
    BadPublicity(u8),
    RemoveBadPublicity(u8),
    RemoveTags(u8),
    EndUnlessTagged(u8),
    PayIfAbleOrEndRun(i16),
    LockAccess,
    AccessOnlySource,
    IcePick(crate::ice::Pick),
    SpendOr {
        clicks: u8,
        penalty: crate::ice::Penalty,
    },
    PreventJackOut,
    PreventJackUntilEncounter,
    PreventNextBreak,
    Bypass,
    PreventRunnerDraw,
    ReduceGripLimit(u8),
    PreventRunSpending,
    LimitRunAccess(u8),
    PayOr {
        credits: i16,
        penalty: crate::ice::Penalty,
    },
    StartRun(Run),
    SearchIcebreaker,
    ToGrip(crate::selection::ToGrip),
    RunnerPile(crate::selection::RunnerPile),
    RevealToFundRun,
    OfferTopToGrip(u32),
    ClickToBypass,
    PreventEncounter(u8),
    FollowUpRun,
    RehostTrojan,
    TrashAsCost(trace7_catalog::Kind),
    ChooseHost(u32),
    Aside(crate::selection::Aside),
    DrawPerPower,
    ReturnInstalled(u32),
    ShuffleHandAndDiscard,
    AddVirus(u8),
    AddVirusToTarget {
        target: u32,
        count: u8,
    },
    AddAdvancement(u8),
    OptionalVirus(u8),
    Runner(RunnerEffect),
    Corp(CorpEffect),
    EndForCreditsAndTrash {
        credits: i16,
        cards: u8,
    },
    ShuffleHandBack,
    TrashHand,
    TrashTop,
    /// The Corp trashes the top card of R&D, even for a Runner trigger.
    TrashTopRd,
    GainAgendaValue {
        agenda: u32,
        side: Side,
    },
    /// Remove one power counter, then resolve the Emptied ability on the last one.
    Countdown,
    TrashStack(u8),
    /// Offer an installation from this batch only, after its trash triggers.
    TrashStackAndInstall {
        count: u8,
        discount: i16,
    },
    DrawTogether(u8),
    RevealRdTop,
    BottomBeforeSharedDraw(u16),
    ExtraCentralAccess(u8),
}

impl Effect {
    /// Keep the serialized instructions stable while sharing the same
    /// payment terms between registration, previews and resolution.
    pub fn approach_offer(self) -> Option<ApproachOffer> {
        match self {
            Self::PayPerAdvancedIce(rate) => Some(ApproachOffer::AdvancedIce(rate)),
            Self::EndUnlessPay { credits, clicks } => {
                Some(ApproachOffer::Runner { credits, clicks })
            }
            Self::EndForCreditsAndTrash { credits, cards } => {
                Some(ApproachOffer::Corp { credits, cards })
            }
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dividend {
    InstallFromArchives,
    Advance(u8),
    FindOperation,
    FindCard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CorpEffect {
    Orders(Orders),
    SelectCards(Selection),
    DerezToLockBioroids,
    OptionalDerez,
    OptionalTagForCredits {
        minimum: u8,
        credits: i16,
        tags: u8,
    },
    EndRun,
    PreventSuccess,
    LoseRunnerCredits(i16),
    OptionalTrashTrojan,
    SpendDividend(Dividend),
    ResolveDividend(Dividend),
    ConfirmFreeInstall,
    FreeInstall,
    Purge,
    AdvanceIce(u8),
    ChangePower(i16),
    ClearPower,
    OptionalTrashResource,
    OptionalRecover,
    ToHq(crate::orders::Search),
    TrashFromHand,
    ShuffleFromHand(u8),
    ShuffleUpToFromHand(Option<u8>),
    RedrawFromHand,
    ReturnToGrip(u8),
    OptionalAgendaCounter,
    /// A payment before play, or a grouped instruction during resolution.
    Forfeit {
        count: u8,
        repeat_on_full: bool,
    },
    RepeatScore {
        optional: bool,
    },
    TrashResources {
        count: u8,
        optional: bool,
    },
    /// The Runner chooses the installed cards, then the Corp receives
    /// bad publicity if a card was actually trashed.
    TrashRig {
        count: u16,
        publicity: u8,
    },
    DiscardAny,
    Recycle(u8),
    /// Return cards from Archives to the bottom of R&D in chosen order.
    BottomFromArchives(u8),
    OptionalSearchNonAgenda,
    RevealNonAgenda,
    OptionalAdvance {
        minimum: i16,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Response {
    Forfeit,
    Exchange,
    DigitalOrLink { link: i16, gain: i16 },
    DrawSabotage { draw: u8, sabotage: u8 },
    PowerSabotage(u8),
    Recycle,
    RemoveTags(u8),
    Sabotage(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunnerEffect {
    TrashInstalled,
    Boost(i16),
    TransferViruses(i16),
    CheckHost,
    DesignateServer,
    AdjustPower,
    Response(Response),
    TopFromHeap,
    Charge {
        optional: bool,
    },
    InstallThenCharge(i16),
    DiscountInstall {
        review_target: bool,
        cards: crate::selection::GripInstall,
        amount: i16,
    },
    SearchProgram,
    SetAsideInstall(u8),
    InstallProgramFromHeap,
    OfferHeapInstall,
    MarkIce,
    LimitIceRezzes(u8),
    BuyPower,
    ClearPower,
    ShuffleCopy,
    ExtraAccessForPower(u8),
    ExtraAccessPerVirus,
    ExtraMultiAccess,
    ChooseModes,
    Power(i16),
    ReturnForDiscount,
    OptionalRun(crate::Target),
    ReturnCorpCard,
    IdentifyMark,
    OptionalRunMark,
    OptionalTrashGain(i16),
    OptionalTrashDraw(u8),
    InstallHardwareOrResource,
    TakeAndTrashAt {
        minimum: i16,
        draw: u8,
    },
    OptionalAccessCredits,
    GainForLink {
        minimum: i16,
        amount: i16,
    },
    OptionalInstall,
    SwapIce,
    /// Trash the source as a cost and gain the indicated credits per
    /// virus counter that was hosted immediately before payment.
    CashInVirus(i16),
    ConvertVirus(i16),
    ExposeApproached,
    JackOut,
    DerezHostAt(u8),
}
