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
    /// Value this installation for its later income, even if a trade,
    /// several successful activations or another card are needed first.
    DelayedIncome,
    /// Repeated runs increase the depth of this card's access.
    GrowingAccess,
    /// Cash in virus counters for credits, trashing the program.
    SellCounters,
}

/// Effects whose strategic purpose cannot be read from an isolated menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScoringTool {
    /// An additional click becomes available, but the basic advance action locks.
    LockAdvance,
    /// Pay a scored counter to find a card in R&D.
    Search,
    /// Name a print, then recover one or more copies from Archives.
    RecoverCopies,
}

#[derive(Clone, Copy, Debug)]
pub enum Hint {
    /// The agenda's activated ability shuffles itself out of the Runner's score area.
    ShuffleFromRunnerScore,
    /// Sell spare programs while retaining the only answer to a visible layer.
    SellPrograms,
    /// A legal installation can bring back the program paid as a cost.
    ReinstallProgram,
    /// Optional removal for a burst of clicks at the start of a turn.
    RemoveForClicks(u8),
    /// Quantity evaluated after paying the play cost.
    DrawBy(crate::behavior::Count),
    /// An operation grants one action per unit of the public count.
    ClicksBy(crate::behavior::Count),
    /// Starting power calculated after the program occupies its memory.
    InstallPowerBy(crate::behavior::Count),
    /// The optional pass trigger gives the printed clicks and the hosted
    /// card returns after this many previous run-click gains this turn.
    PassClicks {
        gain: u8,
        keep_through: u8,
    },
    /// A successful play adds this card to the Corp score area.
    PlayPoints(i16),
    /// The same local sacrifice the controller may offer to stop an attack.
    TrashToStop(crate::selection::SitePayment),
    Scoring(ScoringTool),
    /// The benefit per occupied remote with at least one protecting ice.
    ProtectedRemoteIncome,
    ProtectedRemoteAdvancement,
    /// A staged asset can convert a click and itself into new installs
    /// and another operation, so recovering it can undo an entire raid.
    RemoteDevelopment,
    /// Successful runs move this program one layer inward toward promotion.
    MoveInwardOnSuccess,
    /// Spend a power counter to clear a tag at the start of a turn.
    ClearTagAtStart,
    /// Must rez during the Corp action phase to collect the next payout.
    ActionPhaseRez,
    /// An optional amount of bad publicity buys credits on score.
    PublicityIncome,
    /// Denying this asset or upgrade has a high value on access.
    TrashPriority,
    /// This active asset threatens the Runner even on another server.
    GlobalThreat,
    /// This card has no continuing value once its access has resolved.
    AccessOnly,
    /// The card helps the Corp's economy or provides a utility action.
    UtilityAsset,
    /// Extra Corp clicks unless the Runner trashes a random card.
    ClicksUnlessGripTrash(u8),
    /// A Runner strategy that benefits from trashing Corp cards.
    TrashPayoff,
    Setup(Setup),
    /// The policy may plan a refill using the event or operation's effects.
    Refill,
    /// The card offers this optional choice. Exact costs come from the
    /// current legal action, never from a fixed price in the policy.
    Optional(Optional),
    /// Pays at the end of the turn or trashes itself without a success.
    IncomeAfterSuccessfulRun,
    /// Reimburses each click spent during a run only after the run ends.
    ReimburseClicksOnSuccess,
    DeferredIncome,
    /// A turn-start callback pays only in a server with no protecting ice.
    UnprotectedStart {
        credits: i16,
        draw: u8,
    },
    /// Pays once at the next turn start and returns to HQ.
    ReturnWithCredits(i16),
    /// Instructions offered by the optional turn-start refill.
    StartRefill(&'static [crate::Effect]),
    /// The exact unconditional instructions queued by a turn-start callback.
    MandatoryTurnStart(&'static [crate::Effect]),
    /// Each copy pays out independently, even with another copy installed.
    IndependentIncome,
    FlexibleIncome,
    ExtraAccess,
    ExtraDraw,
    RunFunding,
    /// Reveal the top card to grip, then run any server with temporary
    /// credits equal to its printed cost. Server choice follows the reveal.
    StackFundedRun,
    /// Remove this installed tool on encounter to reduce ice strength.
    RemoveToWeaken(i16),
    /// Using this tool to break a subroutine forfeits access this run.
    BreakPreventsAccess,
    /// Forfeit this scored agenda to remove that many remaining Runner
    /// clicks, provided the full amount is available.
    ForfeitToDenyClicks(u8),
    TrashPoints(i16),
    /// Meat damage to a tagged Runner when a successful run ends.
    TaggedAfterSuccess(u16),
    /// Compare this operation by its net return after the offered play cost.
    NetIncome,
    /// The played operation pays one credit per item in this count.
    IncomeCount(crate::behavior::Count),
    /// Credits per installed card with at least one placed advancement.
    AdvancedIncome(i16),
    DenyStealForTurn,

    DrainGripOnScore,
    SearchRezzedCopy,
    ReturnToClearTags,
    PayForRevealedPrograms,
    /// On success, install one matching stack target, discounted per R&D card accessed.
    InstallAfterRdAccess,
    IncomeWithHandPenalty,
}

#[derive(Clone, Copy, Debug)]
pub enum Optional {
    PayToAvoidTag,
    TagForAccess,
    TagToKeepBadPublicity,
    PayToBypass,
}
