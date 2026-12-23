//! Public card facts used by an opponent. No access to either deck or to
//! the mutable game, and no policy weights in the card definitions.
#[derive(Clone, Copy, Debug)]
pub enum Setup {
    /// Either a refill or a payout at the opponent's discretion.
    CreditsOrCards,
    /// A successful run lets the search double as an installation.
    BreakerSearch,
    /// Invest a click for a stream of credits on later turns.
    LoadIncome,
    /// Repeated runs increase the depth of this card's access.
    GrowingAccess,
    /// Cash in virus counters for credits, trashing the program.
    SellCounters,
}

/// Effects whose strategic purpose cannot be read from an isolated menu.
/// These carry printed quantities. Their values and timing live in the policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScoringTool {
    /// An additional click becomes available, but the basic advance action locks.
    LockAdvance { clicks: u8 },
    /// Pay a scored counter to find a card in R&D.
    Search,
    /// Name a print, then recover one or more copies from Archives.
    RecoverCopies,
    /// Order an HQ selection on top of R&D after drawing.
    ArrangeTop(u8),
    /// Place up to this many counters for no additional credits.
    AdvanceUpTo(u8),
}

#[derive(Clone, Copy, Debug)]
pub enum Hint {
    /// Sell spare programs while retaining the only answer to a visible layer.
    SellPrograms,
    /// A legal installation can bring back the program paid as a cost.
    ReinstallProgram,
    /// Before encounter, forecast the end-the-run rows granted per tag.
    StopPerTagAtThreat(u8),
    /// A run initiated by an event changes this rezzed ice before approach.
    RunEventFace(&'static str),
    /// On rez, fire a stop before any encounter unless this subtype is present.
    StopOnRezUnless(&'static str),
    /// On encounter this ice gains one copy of its granted row per card in grip.
    RowsPerGrip,
    /// Optional removal for a burst of clicks at the start of a turn.
    RemoveForClicks(u8),
    /// Quantity evaluated after paying the play cost.
    DrawBy(crate::behavior::Count),
    /// The optional pass trigger gives the printed clicks and the hosted
    /// card returns after this many previous run-click gains this turn.
    PassClicks {
        gain: u8,
        keep_through: u8,
    },
    /// Optional reward for revealing an agenda installed from outside HQ.
    OutsideHqBonus {
        counters: u8,
        credits: i16,
    },
    /// A successful play adds this card to the Corp score area.
    PlayPoints(i16),
    /// The Runner may pay this price to avoid the identity's core damage.
    PayOnSteal {
        price: crate::behavior::Price,
        core: u8,
    },
    /// An available rez of this subtype can be spent to stop an attack.
    TrashToStop(&'static str),
    /// Number of advancement counters required for the strength bonus.
    StrengthThreshold(u8),
    /// The first successful run allows inspecting the top of R&D.
    FirstSuccessLook,
    /// Cash out the current and flip it when this turn's first successful
    /// central run brings the balance to the stated amount.
    FirstCentralPayout {
        amount: i16,
        reverse: &'static str,
    },
    /// Install the reverse only after closing a successful run. The reverse
    /// owns the initial balance and the restrictions on spending it.
    InstallOnSuccess(&'static str),
    Scoring(ScoringTool),
    /// The benefit per occupied remote with at least one protecting ice.
    ProtectedRemoteIncome,
    ProtectedRemoteAdvancement,
    /// A staged asset can convert a click and itself into new installs
    /// and another operation, so recovering it can undo an entire raid.
    RemoteDevelopment,
    /// Successful runs move this program one layer inward toward promotion.
    MoveInwardOnSuccess,
    /// Spend this amount to offer tags at access time.
    AccessTags {
        cost: u8,
        tags: u8,
    },
    /// A paid damage trigger deals net damage during a run.
    NetAmbush,
    /// Power counters can prevent net damage during the run.
    PreventRunNet,
    /// Spend a power counter to clear a tag at the start of a turn.
    ClearTagAtStart,
    /// Both players receive this optional additional payout.
    SharedIncome(u8),
    /// At the start of the Corp turn if the Runner had no successful run.
    AdvanceIfNoSuccess(u8),
    /// Repeating an action this many times refunds one click.
    RepeatClick(u8),
    /// This optional draw resolves before the mandatory Corp draw.
    OptionalStartDraw(u8),
    /// An optional inspection keeps a subset of the looked-at cards
    /// before the mandatory draw.
    OptionalStartFilter {
        look: u8,
        keep: u8,
    },
    /// Must rez during the Corp action phase to collect the next payout.
    ActionPhaseRez,
    /// An optional amount of bad publicity buys credits on score.
    PublicityIncome,
    /// The alternate break rate applies on the turn this tool enters play.
    AlternateOnInstall,
    /// Let the ice fire if the Runner can absorb the loss and still
    /// retain at least the required number of pool credits.
    PassWithLoss {
        loss: i16,
        reserve: i16,
    },
    /// Denying this asset or upgrade has a high value on access.
    TrashPriority,
    /// This active asset threatens the Runner even on another server.
    GlobalThreat,
    /// Alternative penalties on access, described by semantic mode IDs.
    CoreOrPoint {
        core: &'static str,
        point: &'static str,
    },
    /// This card has no continuing value once its access has resolved.
    AccessOnly,
    /// The card helps the Corp's economy or provides a utility action.
    UtilityAsset,
    /// Extra Corp clicks unless the Runner trashes a random card.
    ClicksUnlessGripTrash(u8),
    /// A Runner strategy that benefits from trashing Corp cards.
    TrashPayoff,
    Setup(Setup),
    /// Alternative modes on one play. The policy chooses using the
    /// observed grip and tags, without inspecting the resolver.
    ClearOrDraw {
        tags: u8,
        cards: u8,
    },
    Refill {
        credits: i16,
        draw: u8,
        lose_click: bool,
    },
    RunIncome {
        after: u8,
        per_ice: u8,
    },
    /// Credits and tags contingent on how much the Corp actually loses.
    SuccessTransfer {
        maximum: u8,
        multiplier: u8,
        tags: u8,
    },
    EconomyAction {
        mode: Option<&'static str>,
        payout: Payout,
    },
    /// The card offers this optional choice. Exact costs come from the
    /// current legal action, never from a fixed price in the policy.
    Optional(Optional),
    /// A successful HQ run pays even with no agendas available. A
    /// chargeable reward stops increasing at its printed power cap.
    HqReward {
        power_cap: Option<u8>,
    },
    /// Passive benefits for the Runner from triggers or a conditional
    /// trade. No guaranteed immediate payout on installation.
    RigPayoff {
        draw: bool,
        credits: bool,
    },
    /// Pays at the end of the turn or trashes itself without a success.
    IncomeAfterSuccessfulRun,
    /// Reimburses each click spent during a run only after the run ends.
    ReimburseClicksOnSuccess,
    DeferredIncome,
    /// Each copy pays out independently, even with another copy installed.
    IndependentIncome,
    FlexibleIncome,
    ExtraAccess,
    ExtraDraw,
    /// After choosing a draw count, a card of this value or less may
    /// immediately leave HQ and enter the Corp's score area.
    DrawForAgenda(u8),
    RunFunding,
    /// Scripted operations expose printed costs and quantities. Simple
    /// Tag/Damage instructions are already available from the definition.
    TagUnlessPay(i16),
    /// Multiply the number of tags at resolution by the printed amount.
    MeatPerTag(u8),
    /// Remove this installed tool on encounter to reduce ice strength.
    RemoveToWeaken(i16),
    /// Tags granted on score and cleared when that turn ends.
    TemporaryScoreTags(u8),
    /// Forfeit this scored agenda to remove that many remaining Runner
    /// clicks, provided the full amount is available.
    ForfeitToDenyClicks(u8),
    /// Number of other agendas required to repeat a score effect.
    ReplayScore(u8),
    /// Each trashed rezzed ice of this subtype enables one placement.
    AdvanceFromIce {
        subtype: &'static str,
        max: u8,
    },
    /// Recycle agendas from Archives for advancement counters.
    AdvanceFromArchives(u8),
    DrainTaggedCredits,
    TraceMarginTags,
    TaggedDamage {
        damage: u8,
        spend: u8,
    },
    DamagePerTag {
        cap: u8,
        mode: &'static str,
    },
    DamagePerPointScored,
    /// Optional damage the Corp can deal before the Runner's next click.
    StartDamagePerAdvancement(u8),
    /// A fixed encounter hit once the ice has at least one advancement.
    AdvancedEncounterDamage(u8),
    /// Access damage while this card is rezzed, if the Corp can pay.
    RezzedAccessDamage {
        amount: u8,
        credits: i16,
    },
    /// A paid damage offer the Runner can prevent by losing remaining clicks.
    AccessOrClicks {
        credits: i16,
    },
    /// Printed ambush damage and the price the Corp must pay for it.
    AccessDamage {
        cost: u8,
        base: u8,
        per_advance: u8,
        installed_only: bool,
    },
    TrashPoints(i16),
    /// Score damage with at least one tag, otherwise give one tag.
    ScoreDamageIfTagged(u8),
    /// Meat damage to a tagged Runner when a successful run ends.
    TaggedAfterSuccess(u16),
    /// Mandatory draws if the agenda does not end the game.
    ScoreDraw(u8),
    /// Guaranteed credit gain for a basic advance before any thresholds.
    AdvanceIncome(u8),
    /// A later paid ability can cash in every advancement on this asset.
    CashOutPerAdvance(u8),
    /// Compare this operation by its net return after the offered play cost.
    NetIncome,
    IncomePerRunnerCard,
    /// Count distinct titles in the Corp score area, never scored copies.
    IncomePerScoredTitle,
    /// Conditional start-of-turn payouts defined by callback triggers.
    StartTake(u8),
    StartIncomeIfLargerHq(u8),
    /// Guaranteed credits in a callback whose other effects are conditional.
    StartIncome(u8),
    /// Public Corp points scored before an accessed agenda can be stolen.
    ScoreOnAgendaAccess(u8),
    /// The Runner may take tags in place of a negative point card.
    TagsOrPoint(u8),
    DenyStealForTurn,

    /// Reduce the lump sum by the visible size of the Runner's grip.
    DeductGrip,
    /// Score into a free install and rez from HQ or Archives.
    FreeRootsOnScore(u16),
    /// Optionally install and rez ice from the top of R&D, trashing the rest.
    FreeIceFromTop(u8),
    DrainGripOnScore,
    ScoreBankThreshold(i16),
    BonusIfTagged,
    SearchRezzedCopy,
    ReturnToClearTags,
    PayForRevealedPrograms,
    OnStealTagOrDamage(u8),
    SelfDamageAtCentralPower(u8),
    IncomeWithHandPenalty(u8),
    FillGripWithIncome {
        copies: u8,
        credits: u8,
    },
    ResetBank(u8),
    TraceDamagePerStolenPoint,
    /// Net damage after the Runner steals, before optional prevention.
    OnStealDamage {
        base: u8,
        per_corp_copy: bool,
    },
    /// Once per turn, an active source can spend power to add damage.
    FirstAgendaDamage {
        base: u16,
        max_power: i16,
    },
}

#[derive(Clone, Copy, Debug)]
pub enum Optional {
    PayToAvoidTag,
    TagForAccess,
    TagToKeepBadPublicity,
    MillToDraw(u8),
    PayToBypass,
}

#[derive(Clone, Copy, Debug)]
pub enum Payout {
    FromCounters(u8),
    TakeAllPlus(u8),
    Fixed(u8),
}

impl Hint {
    pub const fn credits(credits: i16) -> Self {
        Self::Refill {
            credits,
            draw: 0,
            lose_click: false,
        }
    }

    pub const fn collect(n: u8) -> Self {
        Self::EconomyAction {
            mode: None,
            payout: Payout::FromCounters(n),
        }
    }
}
