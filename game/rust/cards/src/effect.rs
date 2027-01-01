//! Primitive instructions and serializable work remaining at a choice.
use crate::{ApproachOffer, Event, Orders, Run, Selection, behavior};
use serde::{Deserialize, Serialize};
use trace7_catalog::Side;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Effect {
    HostOpening {
        count: u8,
        shuffle_back: u8,
    },
    Breach {
        server: crate::Central,
        skip_root: bool,
    },
    /// Resolve another central's accesses while the attacked run is still live.
    AdditionalBreach(crate::Central),
    ScoreInstalled,
    Forfeit(crate::Forfeit),
    MarkUsed,
    SetTraceBase(i16),
    Interrupt(crate::selection::Interrupt),
    TagThenNet {
        tags: u8,
        net: u8,
    },
    OfferRevealDraw {
        target: u32,
        price: i16,
    },
    RevealInGrip(u32),
    RevealInHq(u32),
    Predict(crate::selection::Prediction),
    RandomGripToBottomIfAble(u8),
    SetFace(u8),
    /// Change the active side in place, preserving the copy and counters.
    FlipTo(trace7_catalog::PrintId),
    InstallReverse(trace7_catalog::PrintId),
    /// Change the physical card's visible print while preserving counters.
    TurnOver {
        reverse: trace7_catalog::PrintId,
        attach_to: Option<u32>,
    },
    /// A printed rez payment, with the pre-exchange price locked in.
    RezPayment(i16),
    TrashHosted,
    /// Choose from the grip in the order the cards should be drawn.
    StackFromGrip(u8),
    DiscardExcessGrip,
    ReplaceBreach(crate::selection::Instead),
    RunInstruction(crate::selection::RunInstruction),
    OrderRd {
        side: Side,
        count: u8,
    },
    SiftRd {
        count: u8,
        step: crate::selection::Sift,
    },
    OfferOrderRd(u8),
    TrashThenOrderStack(u16),
    OrderStack(u16),
    RevealAndTrashByCost(i32),
    EncounterCopy,
    FirePrinted(u16),
    /// Cycle the top card, reveal the next cards and remember the largest group by type.
    RevealMatchingStack(u8),
    RevealRd(u8),
    PredictExposure(i16),
    Inspect(crate::selection::Inspection),
    RevealAndTrashNamed(trace7_catalog::PrintId),
    WaiveNextSteal(trace7_catalog::PrintId),
    /// Start or resume the contest declared by the originating ability or row.
    Trace(crate::trace::Bid),
    EncounterIce(u32),
    /// The first secret commitment stays sealed until the second bid.
    Psi(Option<i16>),
    /// The bid remains sealed until the opposing player names its parity.
    Wager(Option<i16>),
    OfferResourceSearch(Option<crate::selection::ResourceSubtype>),
    LoseClicks(Side, u8),
    /// Resume the card's own handler by the event that triggered it.
    Resolve(Event),
    /// Return a public scored copy to its printed owner's hand.
    ReturnFromScore {
        side: Side,
        uid: u32,
    },
    /// Choose the next source of a simultaneous event.
    Order(Event),
    /// Includes quantities derived from advancement, tag or power counters.
    Damage(behavior::Damage, u16),
    UnpreventableDamage(behavior::Damage, u16),
    /// Suffered as a cost, outside the prevention window.
    DamageCost(behavior::Damage, u8),
    /// Installation damage subject to protection from cybernetics.
    CyberneticDamage(behavior::Damage, u8),
    /// The Runner selects one of the top n+1 cards before drawing n.
    BottomBeforeDraw(u16),
    Gain(i16),
    RepayIncome(i16),
    GainFor(Side, i16),
    GainCombinedScore(Side),
    BlockAdvancementNextTurn,
    DrawFor(Side, u8),
    TrashFromRd(u16),
    TrashRandomHq {
        by: Side,
        count: u16,
    },
    RevealStackSplit {
        count: u8,
        trash: trace7_catalog::Kind,
        per: i16,
    },
    NetPerGrip,
    DerezSelf,
    RequireRez(u32),
    HostRandomHq,
    /// Return all the host's facedown contents to their owner's hand.
    RetrieveStored,
    ReturnHeldHq(u8),
    OptionalRandomHqAccess,
    OfferDerezLock(u32),
    RemoveFromRig,
    DerezAndLock(u32),
    DerezTarget(u32),
    TrashChosen(u32),
    TrashExposedAsset(u32),
    GainPrintedCost(u32),
    RezOrTrash(i16),
    KeepRemotes(u8),
    AdvanceForCredits {
        target: u32,
        limit: u8,
        reward: i16,
    },
    DerezNewIce,
    TrashProtectingIce(usize),
    PreventDamageUntilRunnerTurn,
    TrashBrokenIce(u32),
    TrashInstalledIce(u32),
    StrengthenBreakers(i16),
    GainPerTag,
    GainClicks(u8),
    RecoverSelf,
    Draw(u8),
    DrawBottom,
    LookTop {
        pile: Side,
        /// Report only the number inspected to players outside the audience.
        #[serde(default)]
        public_count: bool,
        count: u8,
        #[serde(default)]
        revealed: bool,
    },
    DrawPerAccess,
    LoseClick,
    Load(i16),
    Deposit(i16),
    Interest {
        minimum: i16,
        amount: i16,
    },
    CompanionUpkeep,
    Take(i16),
    TakeAll,
    TrashSelf,
    OptionalDraw(u8),
    OptionalRezIce,
    RezFree,
    /// Select up to this many distinct copies, then rez the entire group.
    SelectRezIce(u16),
    RequireRezIce(u16),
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
    Tag(u16),
    UnpreventableTag(u8),
    ShieldNextTags(u8),
    AvoidTags(u16),
    FinishTags,
    TrashSourceAsCost,
    /// A nested payment still due in an older suspended instruction.
    /// Unlike a printed [trash], this does not use a trash ability.
    SacrificeSource,
    DelayUntilTurnEnd,
    BadPublicity(u8),
    PreventBadPublicity,
    TraceForPrevention,
    RemoveBadPublicity(u8),
    RemoveTags(u8),
    /// A tag paid to enter cannot be prevented. A tag taken as an effect can be.
    EndUnlessTagged(u8),
    TakeTagOrEnd(u8),
    PayIfAbleOrEndRun(i16),
    LockAccess,
    AccessOnlySource,
    SkipAccessSource,
    StrengthenAttackedServer(i16),
    IcePick(crate::ice::Pick),
    IceTrash(crate::ice::Trash),
    SpendOr {
        clicks: u8,
        penalty: crate::ice::Penalty,
    },
    PreventJackOut,
    PreventInstall,
    PreventJackUntilEncounter,
    PreventBreach,
    RedirectOutside(crate::ice::Outside),
    /// The ice must still defend the attacked server when this resolves.
    ApproachIce {
        target: u32,
        offer_jack_out: bool,
    },
    OfferJackOut {
        named: bool,
    },
    OfferExtraBreak(i16),
    TrashForRun {
        target: crate::Target,
        minimum: u8,
        per_access: u8,
    },
    OnceJackedOut,
    MoveAndTrashIce,
    MoveIceOutermost,
    InstallIce(crate::ice::InstallFrom),
    PreventNextBreak,
    PreventRuns,
    ExtraRunnerTurn,
    DisablePrograms,
    /// Additional grip cost per broken subroutine and per voluntary jack out.
    GripRunCost(u8),
    BreakerTax(i16),
    Bypass,
    BypassEncounter,
    ReduceGripUntilNextTurn(u8),
    ZeroEncounterStrength,
    PreventRunnerDraw,
    ReduceGripLimit(u8),
    PreventRunSpending,
    LimitRunAccess(u8),
    ReduceBreach(u8),
    /// Register this instance of an effect, even if the source later leaves play.
    AtRunSuccess,
    EncounterOffer,
    /// Give this copy the source's extra row and strength for this run.
    GrantIceRow {
        ice: u32,
        strength: i16,
    },
    OnPass {
        ice: u32,
        offer: crate::selection::Passing,
    },
    OnNextEncounter {
        strength: i16,
    },
    RunAssetTrashTax(i16),
    LoseClicksOrEnd(u8),
    PayOr {
        credits: i16,
        penalty: crate::ice::Penalty,
    },
    StartRun(Run),
    SearchIcebreaker,
    ToGrip(crate::selection::ToGrip),
    RunnerPile(crate::selection::RunnerPile),
    ChooseTags(crate::selection::TagOffer),
    RevealHq,
    RevealRandomHq,
    ContinueApproach,
    TurnStrength(u32, i16),
    ExtraAccessPerBrokenIce,
    /// An optional breach ability paid by trashing a loaded host.
    ExtraAccessForHost {
        cost: i16,
        count: u8,
    },
    OfferTopToGrip(u32),
    OfferArchiveHost {
        target: u32,
    },
    OfferArchiveRemoval {
        target: u32,
        limit: u8,
    },
    OfferAgendaHost {
        target: u32,
    },
    CollectHostedAgenda,
    InstallRevealedTop(u32),
    OfferBottomStack,
    TrashIfNoPower,
    RevealAndOfferBottom,
    ChooseReplacement,
    OfferReplacement(crate::AlternativeBreach),
    OrderPerCopy,
    InspectStackForTrash(u8),
    DrawThenBottom(u8),
    RevealPrograms(u8),
    ClickToBypass,
    PreventEncounter(crate::prevention::DepletePower),
    CancelEncounterAbility,
    InstallStackFacedown(u8),
    FollowUpRun,
    /// Earlier positions still owe the power counter at the first pick.
    RehostTrojan,
    MoveTrojan,
    AssignCentralAccess(u8),
    TrashAsCost(trace7_catalog::Kind),
    ChooseHost(u32),
    Aside(crate::selection::Aside),
    DrawPerPower,
    ReturnInstalled(u32),
    ShuffleDeck(Side),
    ShuffleHandAndDiscard,
    RemoveFromTop(u8, crate::Removal),
    AddVirus(u8),
    AddVirusToTarget {
        target: u32,
        count: u8,
    },
    AddAdvancement(u8),
    ClearPower,
    AdvanceSubject(u8),
    OptionalVirus(u8),
    OptionalPower(i16),
    OptionalPurgeCredits,
    ClaimAndTrash,
    ChooseFiringOrder,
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
    PreventDrawByTrashingRd,
    GainAgendaValue {
        agenda: u32,
        side: Side,
    },
    /// Remove one power counter, then resolve the Emptied ability on the last one.
    Countdown,
    /// The instruction names the player doing the trashing, which can
    /// differ from both the owner of the source and the active player.
    TrashStack {
        by: Side,
        count: u8,
    },
    /// Offer an installation from this batch only, after its trash triggers.
    TrashStackAndInstall {
        count: u8,
        discount: i16,
    },
    DrawTogether(u8),
    OfferBothDraw(Option<bool>),
    OfferRunSubtype(u32),
    RevealRdTop,
    RevealRdTopToHq,
    RecycleSelfFromArchives,
    /// One instruction. Its credit reactions wait for all components,
    /// including any replacement or prevention choices, to resolve.
    #[serde(alias = "GainAndDraw")]
    GainTogether {
        credits: i16,
        cards: u16,
        #[serde(default)]
        publicity: u8,
    },
    BottomBeforeSharedDraw(u16),
    ExtraCentralAccess(u8),
    /// Use current totals at resolution, after any intervening triggers.
    LoseAllCredits,
    RemoveAllTags,
    /// Credit the card's own bank without folding it into a play, install or rez.
    Store(i16),
    /// A separate, announced gain following the source's own activation.
    Refund(u8),
    /// Take up to this many credits from the opponent's pool. Evaluate
    /// the available balance when the transfer resolves.
    TakeCredits(i16),
}

impl Effect {
    pub(crate) const fn gain_and_draw(credits: i16, cards: u16) -> Self {
        Self::GainTogether {
            credits,
            cards,
            publicity: 0,
        }
    }

    pub(crate) const fn gain_and_take_publicity(credits: i16, publicity: u8) -> Self {
        Self::GainTogether {
            credits,
            cards: 0,
            publicity,
        }
    }

    /// Fixed credit component, independent of co-occurring effects.
    pub const fn credit_gain(&self) -> Option<i16> {
        match *self {
            Self::Gain(n) | Self::GainTogether { credits: n, .. } => Some(n),
            _ => None,
        }
    }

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

impl Dividend {
    pub fn pick_purpose(self) -> Option<crate::selection::PickPurpose> {
        match self {
            Self::InstallFromArchives => Some(crate::selection::PickPurpose::Install),
            Self::Advance(_) => Some(crate::selection::PickPurpose::Advance),
            Self::FindOperation | Self::FindCard => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CorpEffect {
    Attach(crate::condition::Host),
    AttachAfterRez(u32),
    TrashHost(trace7_catalog::Side),
    Build(crate::orders::Build),
    ChooseFace,
    ReplaceHeapTrash,
    RevealFace,
    ShuffleArchives,
    ConcealArchives,
    PlayCurrent,
    SearchRezzed(u32),
    FetchRezzed(trace7_catalog::PrintId),
    CounterOnScored(u32),
    NameType,
    TemporaryRez,
    LeaseAttackedIce(u8),
    RezAttackedIce(u8),
    DerezScheduledIce(u8),
    BuildRemote {
        previous: Option<crate::orders::InstallSite>,
        left: u8,
    },
    PayOrTrashForEncounter {
        ice: u32,
        price: i16,
    },
    TrashForEncounter(u32),
    EncounterPassed(u32),
    InstallIceAnywhere,
    InspectRd(u8),
    RevealInHand,
    #[serde(alias = "ExchangeStorage")]
    StoreFromHq,
    Partition(Option<u8>),
    RunnerTrash(trace7_catalog::Kind),
    NextActions(i16),
    ShuffleRevealedFor {
        credits: i16,
        draw: u8,
    },
    ReturnToRd(u8),
    TrashRdRange {
        offset: u8,
        count: u8,
    },
    IcePosition,
    ShuffleInstalledForSteal(u8),
    UninstallToStack(u32),
    BottomStaged,
    DiscountedSubtypeRez,
    GrantHqSelection,
    ChooseHqAccess,
    InstallAtSubject(crate::orders::InstallSite),
    OfferExposure {
        target: u32,
        price: i16,
        prevent: bool,
    },

    PayToBottomGrip {
        draw: u8,
    },

    ChooseServer {
        focus: bool,
    },
    ChooseRunToDeny,
    DenyRunWithRez {
        selected: Option<u32>,
    },
    TrashApproachedIce,
    RedirectEncounter,
    RedirectArchives,

    MoveAdvancement(Option<u32>),
    DerezOtherIceForCredits(i16),
    /// Swap arbitrary pairs in succession until the Corp declines.
    SwapIce(Option<u32>),
    AlternateTrash {
        side: Side,
        reward: i16,
        draw: u8,
    },

    Orders(Orders),
    SelectCards(Selection),
    DerezToLockIceAbilities,
    OptionalDerez,
    OptionalTagForCredits {
        minimum: u8,
        credits: i16,
        tags: u8,
    },
    EndRun,
    PreventSuccess,
    PreventSteal,
    LoseRunnerCredits(i16),
    OptionalTrashTrojan,
    SpendDividend(Dividend),
    ResolveDividend(Dividend),
    ConfirmFreeInstall,
    FreeInstall,
    Purge,
    AdvanceIce(u8),
    ChangePower(i16),
    OptionalTrashResource,
    TrashResourceOrLose(i16),
    OptionalRecover,
    ToHq(crate::orders::Search),
    TrashFromHand,
    Batch(crate::orders::Batch),
    ShuffleFromHand(u8),
    ShuffleOneFromHq,
    ShuffleUpToFromHand(Option<u8>),
    ReturnToGrip(u8),
    OptionalAgendaCounter,
    /// A payment before play, or a grouped instruction during resolution.
    /// Additional cost paid before the operation starts resolving.
    ForfeitCost,
    /// The additional cost binds X on the queued instruction before
    /// forfeiture reactions can change either value.
    RemovePublicityForCredits(i16),
    AdvanceTimes {
        target: Option<u32>,
        count: i16,
    },
    RepeatScore {
        optional: bool,
    },
    TrashPrograms(u16),
    TrashResources {
        count: u8,
        optional: bool,
        #[serde(default)]
        unpreventable: bool,
    },
    /// The Runner chooses the installed cards, then the Corp receives
    /// bad publicity if a card was actually trashed.
    TrashRig {
        count: u16,
        publicity: u8,
    },
    DiscardAny,
    Recycle(u8),
    RecycleIfChosen(u8),
    /// Return cards from Archives to the bottom of R&D in chosen order.
    BottomFromArchives {
        count: u8,
        optional: bool,
    },
    TopFromArchives,
    OptionalSearchNonAgenda,
    RevealNonAgenda,
    OptionalAdvance {
        minimum: i16,
    },
    OptionalPaidAdvance(i16),
    MatchAdvancementOnOtherIce,
    /// Load the initial power balance as part of rez. A subsequent gain,
    /// even one triggered by that rez, is a separate ChangePower.
    LoadPower(i16),
    /// Carry the reveal through the destination prompt. Like FreeInstall,
    /// the source of the prompt is the selected physical copy.
    FreeRevealedInstall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Response {
    Exchange,
    DigitalOrLink { link: i16, gain: i16 },
    Recycle,
    RemoveTags(u8),
    Sabotage(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunnerEffect {
    ChallengeServer(u8),
    HostIdentity(trace7_catalog::PrintId),
    ReserveTop {
        count: u8,
        discount: i16,
        keep: u8,
    },
    ReserveToProgram(i16),
    ReturnReserved,
    TradeRig,
    BlockOuterIce,
    ReplenishRecurring,
    BoardTarget,
    ChooseBreachServer,
    RewardEmptyPool(i16),
    TrashIfEmpty,
    Reward,
    RunBoost(crate::selection::RunBoost),
    StrengthenByGrip(u32),
    RemoveFromHeapForCredits(i16),
    SpendPowerIfAny,
    PayInstalledVirusesForDraw {
        cost: u8,
        requested: u8,
    },
    DrawForBadPublicity(u8),
    TrashInstalled,
    Boost(i16),
    EncounterBonus(i16),
    TransferViruses(i16),
    PlaceVirus(crate::selection::VirusGrant),
    CheckHost,
    DesignateServer(crate::selection::Designation),
    RunAt {
        target: crate::selection::Site,
        spec: Run,
    },
    StoreRunCreditsFromPower,
    ClearRunCredits,
    ChooseServerForIceTrash,
    OptionalRunTarget,
    RunSelected(crate::Run),
    DeclareClass([crate::Class; 3]),
    ReturnSelfToGrip,
    AddEncounterSubtype(crate::Class),
    PaintIce,
    MoveHost,
    MoveInstalled,
    InstallOtherProgramFree(crate::selection::Program),
    AdjustPower,
    Response(Response),
    TopFromHeap,
    Charge {
        optional: bool,
    },
    InstallEquipment {
        discount: i16,
        charge: bool,
    },
    DiscountInstall {
        review_target: bool,
        cards: crate::selection::GripInstall,
        amount: i16,
    },
    SearchProgram,
    SelectForStorage,
    InstallHostedProgram,
    InstallHeld,
    TakeHeld,
    InstallOnSource,
    ReturnFromSource,
    TrashHostedPrograms,
    OfferHeldInstall(i16),
    HostStack {
        count: u8,
    },
    OfferHeapProgram,
    SearchTemporaryProgram,
    ReturnRunProgram,
    #[serde(alias = "ReturnAtTurnEnd")]
    ReturnProgramToStack,
    OfferGripUntilRunEnd,
    TrashTemporaryPrograms,
    TrashUsedProgram,
    HostGripCopy,
    RestoreHeldCopies,
    ReplaceFromStack {
        discount: i16,
    },
    SearchStack(crate::selection::StackChoice),
    FreeGripInstall(i16),
    StackInstalled(crate::selection::Program),
    SearchToGrip(crate::selection::Program),
    HostFromPile,
    SetAsideInstall(u8),
    InstallProgramFromHeap,
    InstallFromHeapFree,
    OfferHeapInstall,
    OfferReinstall,
    MarkIce,
    LimitIceRezzes(u8),
    BuyPower,
    ShuffleCopy,
    ExtraAccessForPower(u8),
    ExtraAccessPerVirus,
    ExtraMultiAccess,
    ChooseModes,
    TrashNextAccess,
    ExtraAccess(u8),
    TrashOnAccess(u32),
    Power(i16),
    ReturnForDiscount,
    OptionalRun(crate::Target),
    ReturnCorpCard,
    TrashHosted,
    BonusBreach(crate::Central),
    IdentifyMark,
    OptionalRunMark,
    OptionalTrashReward(crate::economy::TrashReward),
    InstallHardwareOrResource,
    OptionalAccessCredits,
    GainForLink {
        minimum: i16,
        amount: i16,
    },
    OptionalInstall,
    SwapIce,
    SwapPassedIce,
    /// Trash the source as a cost and gain the indicated credits per
    /// virus counter that was hosted immediately before payment.
    CashInVirus(i16),
    ConvertVirus(i16),
    ExposeApproached,
    RevealAccess,
    RequireTrash,
    BottomAccess,
    OfferJackOut,
    ApproachBypass(bool),
    JackOut,
    DerezHostAt(u8),
    /// Commit the source's quoted access bonus at this point in its
    /// successful-run instruction, before the breach can be replaced.
    GrantRunAccess,
}
