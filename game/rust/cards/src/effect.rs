//! Primitive instructions and serializable work remaining at a choice.
use crate::{ApproachOffer, CampaignEffect, Event, Orders, Run, behavior};
use serde::{Deserialize, Serialize};
use trace7_catalog::Side;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Effect {
    /// Resume the card's own handler by the event that triggered it.
    Resolve(Event),
    /// Choose the next source of a simultaneous event.
    Order(Event),
    Damage(behavior::Damage, u8),
    /// The Runner selects one of the top n+1 cards before drawing n.
    BottomBeforeDraw(u16),
    Gain(i16),
    Draw(u8),
    LoseClick,
    Load(i16),
    CompanionUpkeep,
    Take(i16),
    TakeAll,
    TrashSelf,
    OptionalDraw(u8),
    OptionalRezIce,
    AdvancePrevious(u8),
    TrashProgramOrHardware,
    GainOrDraw {
        chooser: Side,
        credits: i16,
        cards: u8,
        both_if_tagged: bool,
    },
    EndActionPhase,
    EndUnlessPay {
        credits: i16,
        clicks: u8,
    },
    Tag(u8),
    BadPublicity(u8),
    EndUnlessTagged(u8),
    StartRun(Run),
    SearchIcebreaker,
    WeakenIce(i16),
    AddVirus(u8),
    OptionalVirus(u8),
    Runner(RunnerEffect),
    Corp(CorpEffect),
    EndForCreditsAndTrash {
        credits: i16,
        cards: u8,
    },
}

impl Effect {
    /// Keep the serialized instructions stable while sharing the same
    /// payment terms between registration, previews and resolution.
    pub fn approach_offer(self) -> Option<ApproachOffer> {
        match self {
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
    Campaign(CampaignEffect),
    DerezToLockBioroids,
    OptionalDerez,
    OptionalTagForCredits { minimum: u8, credits: i16, tags: u8 },
    RemoveTagAndEndRun,
    LoseRunnerCredits(i16),
    OptionalTrashTrojan,
    SpendDividend(Dividend),
    ResolveDividend(Dividend),
    ConfirmFreeInstall,
    FreeInstall,
    Purge,
    GainClicks(u8),
    AdvanceIce(u8),
    ChangePower(i16),
    OptionalTrashResource,
    OptionalRecover,
    TrashFromHand,
    ShuffleFromHand(u8),
    DiscardAny,
    Recycle(u8),
    OptionalSearchNonAgenda,
    RevealNonAgenda,
    OptionalAdvance { minimum: i16 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Response {
    Core(u8),
    Exchange,
    DigitalOrLink { link: i16, gain: i16 },
    DrawSabotage { draw: u8, sabotage: u8 },
    PowerSabotage(u8),
    Recycle,
    RemoveTags(u8),
    Rewards(u8),
    Sabotage(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunnerEffect {
    Response(Response),
    TopFromHeap,
    RefreshCredits(i16),
    Charge {
        optional: bool,
    },
    InstallThenCharge(i16),
    SearchProgram,
    ExtraAccessForPower,
    ExtraMultiAccess,
    ChoosePerIce,
    Power(i16),
    BreakAny(u8),
    TrashEncounteredIce {
        maximum: i16,
    },
    ReturnForDiscount,
    OptionalRun,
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
    GainForUnusedMemory {
        minimum: i16,
        amount: i16,
    },
    OptionalInstall,
    SwapIce,
    BreakHost(u8),
    /// Trash the source as a cost and gain the indicated credits per
    /// virus counter that was hosted immediately before payment.
    CashInVirus(i16),
    DerezHostAt(u8),
}
