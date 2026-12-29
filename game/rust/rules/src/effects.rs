//! Typed instructions and resumable choices. Store the remaining work, not
//! a Rust return address, a function pointer, or the order of a registry.
use super::*;
use crate::installation::InstalledTarget;
use Side::{Corp, Runner};
use cards::payment::Payment;
mod forfeit;
mod grip;
pub mod inspect;
pub(crate) mod order;
mod payment;
mod picks;
pub mod pile;
pub mod prediction;

// The old continuation encoded both removal and a suggested click refund
// in one field. Even Some(0) meant removal. Only the card owns the reward.
fn play_removal<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<cards::Removal>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Legacy(u8),
        Removal(cards::Removal),
    }
    match Option::<Saved>::deserialize(d)? {
        None => Ok(None),
        Some(Saved::Removal(reason)) => Ok(Some(reason)),
        Some(Saved::Legacy(0 | 1)) => Ok(Some(cards::Removal::Cleanup)),
        _ => Err(serde::de::Error::custom("invalid play cleanup")),
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Task {
    OpenFirstTurn,
    /// First-failure reactions resolve while the run is still active.
    OpenRunEnd,
    /// Only the originally viewed copies still in the prefix can be played.
    /// A shuffle rotates every handle, even if the prints happen to match.
    ContinueTop {
        source: Uid,
        count: u8,
        handles: Vec<u64>,
    },
    BeginDiscard,
    ResolveInterface(Box<crate::run::interface::Payment>),
    CloseAccess(Uid),
    /// The access decision has been consumed, but its consequences are
    /// still resolving. A direct access can lose its site on movement.
    EndAccess {
        uid: Uid,
        shared: bool,
        direct_server: Option<String>,
    },
    TrashDestination(Box<crate::state::TrashDestination>),
    /// Older saves reached this step only after a successful trash. A
    /// later move, even by the card itself, cannot erase that fact.
    AfterAccessTrash {
        uid: Uid,
        priced: bool,
    },
    /// Complete an access after the Runner has had an earlier reaction.
    ContinueAccess {
        uid: Uid,
        choice: Option<run::Choice>,
    },
    ReturnHeld(Vec<Piece>),
    AnnounceBoardTarget {
        source: Uid,
        paid: runner::targets::Paid,
        intended: Option<crate::Source>,
    },
    ShuffleHeld(Vec<Piece>),
    ChooseHeldInstall {
        source: Uid,
        discount: i16,
        cards: Vec<Piece>,
    },
    DiscardUninstalled(Vec<Uid>),
    ProtectRig(Box<runner::protect::Batch>),
    EncounterAbility(Uid),
    ResolveBypass {
        ice: Uid,
        #[serde(flatten)]
        encounter: run::EncounterOwner,
        // Positive recorded charges keep their existing representation.
        // A sacrifice or an unrecorded simulation has no receipt to link.
        payment: Option<run::BypassCharge>,
    },
    FinishBypass {
        ice: Uid,
        #[serde(flatten)]
        encounter: run::EncounterOwner,
    },
    ResumeBypasses {
        #[serde(default)]
        encounter: Option<run::EncounterOwner>,
        ice: Uid,
        latent: Vec<Uid>,
    },
    RemoveArchiveCopies(crate::Source),
    RevealIfUnrezzed(crate::Source),
    ResumeBreak(Box<run::ResumeBreak>),
    PaidActivation(Box<run::PaidActivation>),
    ResumeScore {
        agenda: Uid,
        origin: Option<String>,
        first: bool,
        waited: bool,
    },
    /// Cards revealed from the stack but held outside the grip while
    /// trash reactions finish. A draw or shuffle cannot find them.
    ToGripAfterTrash {
        source: Uid,
        credits: i16,
        cards: Vec<Piece>,
    },
    // Previously saved cost prompts have already recorded the announcement.
    RunnerPlayed(Uid),
    Expose(Uid),
    CompleteExposure(Box<runner::ExposureAttempt>),
    ConfirmBreak {
        ice: Uid,
        source: Uid,
        rows: Vec<run::RowId>,
        #[serde(default)]
        resolution: Option<run::BreakResolution>,
    },
    DerezReaction(Uid),
    DerezBatch {
        source: Uid,
        selected: usize,
        remaining: Vec<cards::batches::Target>,
        applied: Vec<cards::batches::Target>,
    },
    AfterRigTrash {
        source: Source,
        targets: Vec<cards::batches::Target>,
    },
    /// Older saves could pause after the additional program had been
    /// trashed, with only the source's own payment still to make.
    PayTrade {
        source: Uid,
        index: usize,
    },
    Prevent(Box<prevention::Pending>),
    ReportPrevention(prevention::Receipt),
    /// Both debits have settled. The reveal waits for the observers of
    /// the actual accounts spent, each with its own payment parent.
    RevealBids {
        result: crate::psi::Resolution,
        event: Option<Event>,
    },
    TraceBids {
        source: Uid,
        bid: cards::trace::Bid,
        /// A grouped interrupt can outlive its representative. Only the
        /// pre-bid frame spans both the waiting observer and its prompt.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reducers: Option<Vec<crate::InstallationId>>,
    },
    Scheduled(crate::triggers::Schedule),
    EndActionPhase(Side),
    /// Suspend the instructions following a run until its end window closes.
    AwaitRun(Uid),
    AfterPlay(Uid),
    FinishPlay {
        owner: Side,
        source: Uid,
        #[serde(default, skip_serializing_if = "crate::is_default")]
        remove_after: Option<cards::Removal>,
    },
    RunnerTriggers(Vec<runner::Trigger>),
    /// All components of one payment share one Runner reaction window.
    /// Keep the individual causes while another cost decision is open.
    CostObservers(CostObservers),
    /// The chosen replacement handles this target or declines it for all
    /// interchangeable copies. Retain the siblings for the live question.
    ArchiveAlternates(Vec<Uid>),
    Triggers {
        event: Event,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subject: Option<Uid>,
        remaining: Vec<crate::triggers::CorpInstruction>,
    },
    BreakExcept {
        source: Uid,
        ice: Uid,
        except: run::RowId,
    },
    PowerTrashAccess {
        source: Uid,
        target: Uid,
        #[serde(default)]
        credits: i16,
    },
    RemoveAccess {
        source: Uid,
        target: Uid,
    },
    AbilityBalance {
        source: Uid,
        cost: i16,
    },
    BoostAfterPayment {
        source: Uid,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        owner: Option<run::BoostOwner>,
        amount: i16,
    },
    BoostAndBreak {
        source: Uid,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        owner: Option<run::BoostOwner>,
        from: Uid,
        ice: Option<Uid>,
        amount: i16,
    },
    RunnerAfter(runner::After),
    InstallFromTrash {
        source: Uid,
        candidates: Vec<Uid>,
        discount: i16,
    },
    PayPrintedSteal(Uid),
    PaidAccessTrash(Uid),
    /// A card ability can pay for a trash even when the trash is prohibited.
    /// Resume the same activation after the entire cost and its reactions.
    PaidAbilityTrash(Uid),
    /// Paying the tool's own trash cost can open a separate reaction window.
    PaidToolTrash {
        target: Uid,
        source: Uid,
        follow: Effect,
    },
    PowerIfInstalled {
        source: Uid,
        amount: i16,
    },
    PaidAccessHost {
        target: Uid,
        source: Uid,
    },
    CompleteSteal(Uid),
    AfterScoreDeclaration {
        agenda: Source,
        cost: Option<cards::Selection>,
    },
    CompleteScore(Source),
    SetRunPosition,
    AdvanceInstalled {
        uid: Uid,
        counters: i16,
    },
    RevealPaid {
        source: Uid,
        paid: i16,
        #[serde(default)]
        quote: Box<crate::corp::RezPrice>,
        #[serde(default)]
        random_trash: bool,
    },
    CompleteRez {
        source: Uid,
        cost: i16,
        #[serde(default)]
        quote: Box<crate::corp::RezPrice>,
    },
    CheckJackOut,
    PayJackOut,
    GainBadPublicity(u8),
    ReportBreak {
        source: Uid,
        broken: std::num::NonZeroUsize,
        printed: usize,
        #[serde(default)]
        resolution: Option<run::BreakResolution>,
    },
    ApproachCorp(Uid),
    CompleteJackOut,
    ForcedStop(crate::prevention::interrupt::Stop),
    NetAfterTags {
        source: Uid,
        remaining: u8,
    },
    ResumeArchive(Uid),
    OrderAfterTrash {
        source: Uid,
        remaining: Vec<Uid>,
        #[serde(default)]
        runner: bool,
    },
    Breach(run::BreachContinuation),
    AccessInHand(Uid),
    MandatoryDraw,
    OpeningDeck(Side),
    OpeningPreset(Box<crate::setup::Preset>),
    OpeningHand(Side),
    EndTurn,
    CheckMission,
    CorpAction,
    Apply {
        owner: Side,
        source: Uid,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subject: Option<Uid>,
        #[serde(skip_serializing_if = "Option::is_none")]
        event: Option<Event>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sibling: Option<crate::InstructionId>,
        effect: Effect,
    },
    AnnouncePlay {
        card: Source,
        from: Location,
        #[serde(default, alias = "archive_refund", deserialize_with = "play_removal")]
        remove_after: Option<cards::Removal>,
        /// Payment facts are owned by this invocation, even during a
        /// nested play or an interruption before announcement.
        payment: Option<Payment>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        discount: Option<Box<runner::discount::EventDiscount>>,
        /// The chosen value of X binds these instructions before any
        /// additional cost can interrupt announcement.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        quoted: Vec<Effect>,
    },
    CorpInstallReactions(crate::corp::install::Placement),
    AfterProgramTrash {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        install: Option<Box<runner::SuspendedInstall>>,
        incoming: Box<Piece>,
        funding: Option<Box<crate::pay::Pending>>,
    },
    PaidRunnerInstall(Box<runner::PaidInstall>),
    /// Offer replacement of the game-rule trash after every play effect,
    /// including any run or optional instruction at its conclusion.
    BeforeEventDiscard(Uid),
    StrengthenIce {
        source: Uid,
        amount: i16,
    },
    /// Keep the firing's causal scope until the instruction and its
    /// interruptions, including a pending attempt to end the run, finish.
    SubroutineResolved {
        run: run::RunOwner,
        ice: Uid,
        #[serde(default, skip_serializing_if = "crate::is_default")]
        blocks_spending: bool,
    },
    AfterIceDamage {
        #[serde(default)]
        owner: run::RunOwner,
        ice: Uid,
        next: run::AfterHit,
    },
    /// Resume after replacement trash, before a discount or payment.
    FundCorpInstall(Box<crate::corp::install::Replacement>),
    /// Older funding pauses can still owe replacement after payment.
    PlacePaidCorpInstall(Box<crate::corp::install::Replacement>),
    /// Damage is recorded, but the grip still contains every physical card
    /// until a replacement has chosen its destination. Never sample twice.
    DamageLosses {
        kind: cards::behavior::Damage,
        actor: Side,
        hit: Option<EventRef>,
        losses: Vec<Uid>,
        removed: Option<Uid>,
    },
    GripPayment {
        losses: Vec<Uid>,
        removed: Option<Uid>,
    },
    /// Tag prevention suspends the original effect. Only some sources
    /// also ask to be notified if at least one tag sticks.
    FinishTags {
        notify: Option<Uid>,
    },
    /// A row may ask a question in the run window between instructions.
    /// Retain the firing copy even if a child effect moves it out of play.
    SubroutineEffect {
        source: Source,
        effect: Effect,
    },
    /// The selected instruction survives its source leaving play. Its cost
    /// and all reactions to that cost resolve before the firing begins.
    FireCaptured {
        #[serde(default)]
        owner: run::RunOwner,
        ice: Uid,
        row: u16,
        instruction: trace7_cards::ice::Template,
    },
    /// The effect can survive a cost or an intervening reward. A later
    /// installation of the same physical copy cannot inherit it.
    InstalledEffect {
        source: Source,
        target: InstalledTarget,
        #[serde(default)]
        owner: run::RunOwner,
        effect: Effect,
    },
}

/// Additional costs can trigger separate spends. Allocating the stealth
/// credit and the balance of one price is a single spend. Ordinary groups
/// keep their original vector representation across a rolling upgrade.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CostObservers {
    Components(Vec<runner::Trigger>),
    OnePrice {
        pending: Vec<runner::Trigger>,
        outside_spent: bool,
    },
}

impl CostObservers {
    pub(crate) fn collect(&mut self, more: Vec<runner::Trigger>) {
        let (Self::Components(pending) | Self::OnePrice { pending, .. }) = self;
        pending.extend(more);
    }

    pub(crate) fn outside_spend(&mut self) -> bool {
        match self {
            Self::Components(_) => true,
            Self::OnePrice { outside_spent, .. } => !std::mem::replace(outside_spent, true),
        }
    }

    fn finish(self, g: &mut Game) -> Result<()> {
        let (Self::Components(pending) | Self::OnePrice { pending, .. }) = self;
        runner::finish_cost_group(g, pending)
    }
}

impl Task {
    pub(crate) fn runner_observers(&self) -> &[runner::Trigger] {
        match self {
            Self::RunnerTriggers(pending)
            | Self::CostObservers(
                CostObservers::Components(pending) | CostObservers::OnePrice { pending, .. },
            ) => pending,
            _ => &[],
        }
    }
}

/// A card can ask several questions and compose more effects before the
/// next decision. Only continuations of the same instruction share this
/// origin. New triggers and delayed tasks supply their own.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Dispatch {
    owner: Side,
    source: Uid,
    event: Option<Event>,
    sibling: Option<crate::InstructionId>,
    callback: Option<(Event, Uid)>,
}

impl Dispatch {
    fn new(
        owner: Side,
        source: Uid,
        event: Option<Event>,
        sibling: Option<crate::InstructionId>,
        effect: Effect,
        subject: Option<Uid>,
    ) -> Self {
        let callback = match effect {
            Effect::Resolve(trigger) => subject.map(|uid| (trigger, uid)),
            _ => None,
        };
        Self {
            owner,
            source,
            event,
            sibling,
            callback,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Prompt {
    pub owner: Side,
    pub source: Uid,
    pub effect: Effect,
    /// Physical subject passed to the card callback that asked this question.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) subject: Option<Uid>,
    /// The event that opened this question. An ordinary activation can
    /// have the very same instruction as a trigger on the same card.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<Event>,
    /// One remaining instruction in this exact reaction window, when any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) sibling: Option<crate::InstructionId>,
    /// Repeated offers in one encounter are backed by distinct breaks
    /// by the physical source, even when a parent plan is suspended.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) prior_breaks: usize,
    /// A paid grip cost is consumed before choosing X, including any
    /// interruptions for funding the chosen amount.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) event_reduction: Option<runner::discount::EarnedReduction>,
    pub resume: Phase,
    priority: Side,
}

impl Prompt {
    /// A committed, free hosting instruction only asks which copy to move.
    /// Smart timing and its private reminder share the same target role.
    /// Optional, paid and destructive picks retain their own consent rules.
    pub(crate) fn mandatory_host_target(effect: Effect) -> Option<crate::ForcedPrompt> {
        use crate::ForcedPrompt;
        use cards::{
            CorpEffect,
            selection::{RunInstruction, RunnerPile},
        };
        Some(match effect {
            Effect::Corp(CorpEffect::Attach(host)) => ForcedPrompt::Attach(host),
            Effect::Corp(CorpEffect::StoreFromHq) => ForcedPrompt::StoreFromHq,
            Effect::RunnerPile(RunnerPile::HostOnResource) => ForcedPrompt::HostOnResource,
            Effect::RunInstruction(RunInstruction::HostOnCorpScore) => {
                ForcedPrompt::HostOnCorpScore
            }
            _ => return None,
        })
    }

    /// A mandatory target can skip review in Smart timing when the owner
    /// already knows it and need not consent to a loss or payment.
    pub(super) fn forced_target_for(g: &Game, source: Uid, effect: Effect) -> bool {
        if effect == Effect::RunnerPile(cards::selection::RunnerPile::Trade) {
            return g.trade(source).is_some_and(|trade| !trade.optional);
        }
        if matches!(
            effect,
            Effect::RunnerPile(
                cards::selection::RunnerPile::InstallProgramFree(_)
                    | cards::selection::RunnerPile::CorpDerez
                    | cards::selection::RunnerPile::ReturnUnrezzed(_)
                    | cards::selection::RunnerPile::TrashPassedIce
                    // Optional storage offers include a decline, so they
                    // cannot be a lone mandatory selection.
                    | cards::selection::RunnerPile::Storage(_)
                    // The private look precedes ordering, even for one card.
                    | cards::selection::RunnerPile::OrderPrefix { .. }
            )
        ) {
            return true;
        }
        if matches!(
            effect,
            Effect::RunnerPile(cards::selection::RunnerPile::TrashAsCost(_))
        ) {
            return !g.selected.is_empty();
        }
        if matches!(
            effect,
            Effect::Predict(cards::selection::Prediction::Expose(_))
        ) {
            return true;
        }
        if matches!(
            effect,
            Effect::OnPass {
                offer: cards::selection::Passing::FollowCopy,
                ..
            }
        ) {
            return true;
        }
        if effect == Effect::Aside(cards::selection::Aside::Pick) && !g.aside_second() {
            return true;
        }
        if matches!(
            effect,
            Effect::DiscardExcessGrip
                | Effect::StackFromGrip(_)
                | Effect::ReplaceBreach(
                    cards::selection::Instead::RestoreAndTrash(_)
                        | cards::selection::Instead::OrderHand
                )
        ) {
            return true;
        }
        if matches!(effect, Effect::RezPayment(_)) {
            return matches!(g.rez_cost(source), Some(cards::rez::Cost::DerezIce { .. }));
        }
        use cards::{CorpEffect, Orders, Selection};
        if let Effect::Corp(CorpEffect::Batch(group)) = effect {
            use cards::orders::Batch::*;
            match group {
                ExchangeHand(_) | ExchangeArchives(_) | ShuffleRig(_) => return true,
                TrashInstalledKind { .. } => return !g.selected.is_empty(),
                _ => {}
            }
        }
        if Self::mandatory_host_target(effect).is_some()
            || matches!(
                effect,
                Effect::Corp(CorpEffect::Orders(Orders::TrashIceForInstall))
            )
        {
            return true;
        }
        if let Effect::SiftRd { step, .. } = effect {
            return !matches!(step, cards::selection::Sift::Trash);
        }
        if let Effect::Forfeit(request) = effect {
            // Choosing a paid ability already consented to a mandatory cost.
            // Review an uncommitted loss until only a group's last pick remains.
            return matches!(request, cards::Forfeit::Committed(_)) || !g.selected.is_empty();
        }
        if let Effect::Corp(CorpEffect::SelectCards(Selection::Installed { .. })) = effect {
            return crate::corp_extra::selection::target(g, source)
                .is_some_and(|target| target.purpose != "trash");
        }
        matches!(
            effect,
            Effect::AdvancePrevious(_)
                | Effect::Corp(CorpEffect::SelectCards(
                    Selection::ChooseTransferDestination
                        | Selection::Transfer {
                            from: Some(_),
                            to: None,
                        }
                        | Selection::SpendAgenda
                        | Selection::BottomAgenda { archives: true }
                        | Selection::PreserveAdvancement { target: None, .. }
                        | Selection::Swap
                        | Selection::SwapIn(_)
                        | Selection::SwapRoot(_)
                        | Selection::SwapScored(_)
                        | Selection::ArchiveOperation
                        | Selection::CopyRunnerScored
                        | Selection::ChooseFiringIce
                        | Selection::RezToFire
                        | Selection::BottomUsedBreaker
                        | Selection::SwapWithRd {
                            chosen: Some(_),
                            ..
                        }
                        | Selection::ReturnInstalled
                        | Selection::BoostIce { .. }
                        | Selection::ExchangeIce(_)
                ))
                | Effect::Inspect(
                    cards::selection::Inspection::PlacePaid(_)
                        | cards::selection::Inspection::AdvanceThenName { .. }
                )
                | Effect::RehostTrojan
                | Effect::ChooseHost(_)
                | Effect::RunnerPile(
                    cards::selection::RunnerPile::RecoverOne
                        | cards::selection::RunnerPile::Recycle(_)
                        | cards::selection::RunnerPile::ReserveRecycle { .. }
                        | cards::selection::RunnerPile::Expose
                        | cards::selection::RunnerPile::ExposeRoot
                        | cards::selection::RunnerPile::PredictExposure { .. }
                        | cards::selection::RunnerPile::DerezIce
                        | cards::selection::RunnerPile::AddPrimarySubtypes
                        | cards::selection::RunnerPile::SwapUnrezzedIce
                )
                | Effect::ToGrip(cards::selection::ToGrip::Installed {
                    optional: false,
                    ..
                })
                | Effect::Corp(
                    CorpEffect::Orders(
                        Orders::Recover(_)
                            // The Corp already chose this search. A sole match in HQ
                            // or Archives is known and must be revealed. A search in
                            // R&D can still be declined even with only one match.
                            | Orders::RevealAgenda(cards::Origin::Hand | cards::Origin::Archives)
                            | Orders::ClearViruses
                            | Orders::ChooseUpgrade
                            | Orders::ReturnResource
                            | Orders::DisableProgram
                            | Orders::PreventBreaking
                            | Orders::KeepHidden
                            | Orders::InstallFrom(_)
                            | Orders::InstallSeveral { .. }
                            | Orders::Place(_)
                            | Orders::PlaceAnywhere(_)
                            | Orders::PlaceIndividually(_)
                            | Orders::MoveAllAdvancements
                            | Orders::PlaceOn { .. }
                            | Orders::Distribute(_)
                            | Orders::AdvanceLocal
                    ) | CorpEffect::SelectCards(
                        Selection::AdvanceRoot
                            | Selection::AdvanceProtectingIce
                            | Selection::ReturnTop
                    ) | CorpEffect::ToHq(
                        cards::orders::Search::Recover | cards::orders::Search::FromArchives
                    ) | CorpEffect::ReturnToGrip(_)
                        | CorpEffect::ShuffleFromHand(_)
                        | CorpEffect::Batch(
                            cards::orders::Batch::RecycleArchives(_)
                                | cards::orders::Batch::RecoverFacedown(_)
                                | cards::orders::Batch::SelectRezzed { .. }
                        )
                        | CorpEffect::AdvanceIce(_)
                        | CorpEffect::DerezScheduledIce(_)
                        | CorpEffect::RepeatScore { optional: false }
                )
        )
    }
}

impl Game {
    /// Both resolution and order controls stop at the run's caller.
    /// Depth includes the task being inspected.
    pub(crate) fn suspended_by_run(&self, depth: usize, task: &Task) -> bool {
        let Some(run) = &self.run else { return false };
        run.waiting_on_access(depth)
            || matches!(
                task,
                Task::FinishPlay { source, .. }
                    | Task::BeforeEventDiscard(source)
                    | Task::AfterPlay(source)
                    | Task::AwaitRun(source)
                    if run.source == Some(*source)
            )
            // An ice instruction can ask directly in the run window.
            || matches!(
                task,
                Task::SubroutineResolved { .. } | Task::SubroutineEffect { .. }
            ) && run.awaiting_subroutine_choice()
    }

    /// A played event or operation stays public through every nested
    /// decision, including the entire run it initiates. It is not yet a
    /// valid target for a search or install from the discard pile.
    pub(crate) fn play_card(&mut self, card: Piece) -> Result<()> {
        self.play_with_costs(card, None, false, Location::Hand)
    }

    pub(crate) fn play_with_costs(
        &mut self,
        card: Piece,
        remove_after: Option<cards::Removal>,
        waive_additional: bool,
        from: Location,
    ) -> Result<()> {
        self.play_with_terms(card, remove_after, waive_additional, from, None, None)
    }

    pub(crate) fn play_with_terms(
        &mut self,
        mut card: Piece,
        remove_after: Option<cards::Removal>,
        waive_additional: bool,
        from: Location,
        discount: Option<runner::discount::EventDiscount>,
        quote: Option<&cards::orders::Quote>,
    ) -> Result<()> {
        let owner = card.id.card().side;
        let rule = definition(card.id).ok_or("Missing play instructions")?;
        let quoted = quote.map_or(&[][..], |q| q.then.as_slice());
        let tags = quote.map_or(0, |q| q.remove_tags);
        if !waive_additional
            && (!self.can_pay_tags(tags)
                || !crate::tags::Tags::can_pay_play_cost(self.runner.tags - tags, rule))
        {
            return Err("Missing tag");
        }
        card.faceup = true;
        let played = Source::from(&card);
        self.player_mut(owner).resolving.push(card);
        self.enter_resolving_play(played);
        if !waive_additional && (tags > 0 || !rule.pay_extra.is_empty()) {
            // The copy has left hand. Keep its play invocation (and spent
            // clicks) on the continuation while the cost and its reactions
            // resolve. A lethal cost never reaches the announcement.
            self.queue.before_announcement(Task::AnnouncePlay {
                card: played,
                from,
                remove_after,
                payment: None,
                discount: discount.map(Box::new),
                quoted: quoted.to_vec(),
            });
            self.effects(owner, played.uid, rule.pay_extra)?;
            if tags > 0 {
                self.pay_tags(owner, tags, None)?;
            }
            return Ok(());
        }
        let payment = (waive_additional && rule.after_payment.is_some()).then_some(Payment::Waived);
        self.announce_play(played, from, remove_after, payment, discount, quoted)?;
        if owner == Corp {
            runner::check_host_costs(self)?;
        }
        Ok(())
    }

    fn announce_play(
        &mut self,
        played: Source,
        from: Location,
        remove_after: Option<cards::Removal>,
        payment: Option<Payment>,
        discount: Option<runner::discount::EventDiscount>,
        quoted: &[Effect],
    ) -> Result<()> {
        let rule = definition(played.print).ok_or("Missing play instructions")?;
        let first = match (rule.after_payment, payment) {
            (Some(bind), Some(paid)) => Some(bind.bind(paid)?),
            (None, None) => None,
            _ => return Err("Missing or unexpected additional payment"),
        };
        let source = played.uid;
        let card = played.print.card();
        let owner = card.side;
        let transaction = owner == Corp && card.has_subtype("transaction");
        if owner == Corp && card.has_subtype("double") {
            self.played_double = Some(self.serial);
        }
        let unblank = card.has_subtype("current") && self.identity_suppressor(Corp).is_some();
        if card.has_subtype("current") {
            self.announce_current(owner, source, remove_after.is_some())?;
        }
        let outside_hand = from != Location::Hand;
        let announcement = self.record_play(played, from);
        if let Some(discount) = discount {
            discount.record(self, announcement);
        }
        if owner == Runner {
            runner::after_first_event(self, source);
        }
        let remove_after = rule.remove_after_play.or(remove_after);
        self.queue.push(Task::FinishPlay {
            owner,
            source,
            remove_after,
        });
        if owner == Runner && remove_after.is_none() && self.has_heap_replacement() {
            self.queue.push(Task::BeforeEventDiscard(source));
        }
        if rule.triggers.iter().any(|t| t.on == Event::PlayEnded) {
            self.queue.push(Task::AfterPlay(source));
        }
        // Push the tail first so income reactions can suspend the play
        // before its remaining instructions, still on the original copy.
        if outside_hand && !rule.played_outside_hand.is_empty() {
            self.effects(owner, source, rule.played_outside_hand)?;
        }
        // Reserve the first play before another operation can suspend it.
        // Its bonus resolves after any nested card and all of its choices.
        if rule
            .triggers
            .iter()
            .any(|t| t.on == Event::FirstPlayOfTitle)
            && !self
                .play_rewards
                .iter()
                .any(|id| id.card().title == played.print.card().title)
        {
            self.play_rewards.push(played.print);
            self.trigger(source, Event::FirstPlayOfTitle)?;
        }
        if owner == Corp
            && self.played_mandate != Some(self.serial)
            && self
                .piece(source)
                .is_some_and(|p| p.id.card().has_subtype("mandate"))
        {
            self.played_mandate = Some(self.serial);
            self.trigger(source, Event::FirstMandate)?;
        }
        self.effects(owner, source, rule.play)?;
        // Variable-price plays have the same timing as printed instructions.
        // Queue both below reactions to the announcement, in this invocation.
        if !quoted.is_empty() {
            self.effects(owner, source, quoted)?;
        }
        if let Some(effect) = first {
            self.effects(owner, source, &[effect])?;
        }
        self.trigger(source, Event::Played)?;
        if owner == Corp {
            self.foreign_corp_card(played.print)?;
        }
        if transaction {
            self.trigger_on(
                self.corp.identity.uid,
                Event::TransactionPlayed,
                Some(source),
            )?;
        }
        if owner == Corp
            && !std::mem::replace(&mut self.operation_played, true)
            && self.matches_trigger(&self.corp.identity, Event::FirstOperation)
        {
            self.trigger(self.corp.identity.uid, Event::FirstOperation)?;
        }
        if owner == Runner {
            runner::played(self, source)?;
        }
        if unblank && let Some(limit) = self.restored_limit() {
            self.effects(Corp, self.corp.identity.uid, &[Effect::KeepRemotes(limit)])?;
        }
        Ok(())
    }

    pub fn effects(&mut self, owner: Side, source: Uid, effects: &[Effect]) -> Result<()> {
        self.enqueue(owner, source, None, effects);
        Ok(())
    }

    pub(crate) fn queue_on_installation(
        &mut self,
        source: Uid,
        target: Uid,
        effect: impl FnOnce(Uid) -> Effect,
    ) -> Result<()> {
        let source = Source::from(self.piece(source).ok_or("Missing effect source")?);
        let installed = self
            .installed()
            .find(|p| p.uid == target)
            .map(InstalledTarget::from)
            .ok_or("Missing installed target")?;
        self.queue.push(Task::InstalledEffect {
            source,
            target: installed,
            owner: run::RunOwner::current(self).unwrap_or_default(),
            effect: effect(target),
        });
        Ok(())
    }

    pub(crate) fn enqueue(
        &mut self,
        owner: Side,
        source: Uid,
        event: Option<Event>,
        effects: &[Effect],
    ) {
        self.enqueue_effects(owner, source, event, effects.iter().copied());
    }

    /// Continue an instruction that has already begun, retaining its cause.
    /// Only a new triggered ability needs a fresh source eligibility check.
    pub(crate) fn enqueue_effects(
        &mut self,
        owner: Side,
        source: Uid,
        event: Option<Event>,
        effects: impl DoubleEndedIterator<Item = Effect>,
    ) {
        let card = self
            .activity
            .as_ref()
            .and_then(|_| self.piece(source))
            .map(Source::from);
        let origin = self.continuation(owner, source).filter(|_| event.is_none());
        let event = event.or_else(|| origin.and_then(|d| d.event));
        let sibling = origin.and_then(|d| d.sibling);
        self.queue.extend_card(
            card.map(|c| self.activation(crate::Cause::Card(c))),
            false,
            None,
            effects.rev().map(|effect| Task::Apply {
                owner,
                source,
                subject: None,
                event,
                sibling,
                effect,
            }),
        );
    }
    /// A charge and a printed placement both check the card after adding
    /// counters. A single placement opens at most one reaction window.
    pub(crate) fn add_power(&mut self, uid: Uid, amount: i16) -> Result<()> {
        if amount < 0 {
            return Err("Invalid power placement");
        }
        let card = self.piece_mut(uid).ok_or("Missing power target")?;
        card.power = card
            .power
            .checked_add(amount)
            .ok_or("Power counter limit")?;
        let (source, remaining) = (Source::from(&*card), card.power);
        let charge = self.record_counter(source, CounterKind::Power, amount, remaining);
        if amount > 0 && self.piece(uid).is_some_and(|p| self.outgrew_host(p)) {
            return self.during_event(charge, |g| g.trash(uid));
        }
        if amount > 0
            && self
                .piece(uid)
                .is_some_and(|p| self.matches_trigger(p, Event::PowerAdded))
        {
            self.during_event(charge, |g| g.trigger(uid, Event::PowerAdded))?;
        }
        Ok(())
    }

    pub fn trigger(&mut self, source: Uid, event: Event) -> Result<()> {
        self.trigger_on(source, event, None)
    }

    /// Capture the physical subject before any sibling ability moves it.
    /// Every instruction in the trigger resolves in declaration order.
    pub(crate) fn trigger_on(
        &mut self,
        source: Uid,
        event: Event,
        subject: Option<Uid>,
    ) -> Result<()> {
        self.trigger_instruction(source, event, subject, None)
    }

    /// Delayed instructions were created by an earlier ability. Blanking
    /// its source cannot cancel that already scheduled part of the effect.
    pub(crate) fn can_trigger_from(&self, source: Uid, event: Event) -> bool {
        event == Event::DelayedTurnEnd
            || !self.suppressed(source)
            || self.run.as_ref().is_some_and(|r| {
                r.source == Some(source)
                    && matches!(
                        crate::runner::Observer::for_event(event, source, r.source),
                        crate::runner::Observer::Run
                    )
            })
    }

    pub(crate) fn trigger_instruction(
        &mut self,
        source: Uid,
        event: Event,
        subject: Option<Uid>,
        sibling: Option<crate::InstructionId>,
    ) -> Result<()> {
        self.schedule_trigger(source, event, subject, sibling, None)
    }

    pub(crate) fn schedule_trigger(
        &mut self,
        source: Uid,
        event: Event,
        subject: Option<Uid>,
        sibling: Option<crate::InstructionId>,
        play: Option<crate::Origin>,
    ) -> Result<()> {
        if !self.can_trigger_from(source, event) {
            return Ok(());
        }
        let id = self
            .piece(source)
            .map(|p| self.ability_print(p))
            .ok_or("Missing trigger source")?;
        let print = subject.and_then(|uid| self.piece(uid)).map(|p| p.id);
        let designation = || self.runner_state.designated_site(source);
        let tasks = cards::effects_with_designation(id, event, subject, print, designation)
            .rev()
            .map(|effect| Task::Apply {
                owner: id.card().side,
                source,
                subject,
                event: Some(event),
                sibling,
                effect,
            });
        if let Some(play) = play {
            self.queue.extend_play(play, tasks);
            return Ok(());
        }
        if matches!(
            event,
            Event::SuccessfulRun
                | Event::OwnRunSuccessful
                | Event::WouldEndRun
                | Event::OwnHqAccessCount
                | Event::AfterAttackedBreach
                | Event::OwnTargetSuccessful
                | Event::OwnRunEnded
                | Event::OwnSubroutineResolved
                | Event::OwnFirstNonAgenda
                | Event::OwnFirstRemoteNonAgenda
        ) && let Some(play) = self.resolving_run_play(source)
        {
            self.queue.extend_play(play, tasks);
            return Ok(());
        }
        let card = self
            .activity
            .as_ref()
            .and_then(|_| self.piece(source))
            .map(Source::from);
        self.queue.extend_card(
            card.map(|source| {
                self.activation(match event {
                    Event::Accessed
                    | Event::AccessedInstalled
                    | Event::AccessedUninstalled
                    | Event::AccessedOutsideArchives
                    | Event::AccessedFromRd => crate::Cause::Access {
                        card: source,
                        public: self.accessed_card() == Some(source.uid)
                            && crate::run::access_visible(self, Side::Corp),
                    },
                    // A run can outlive the card that started it. Its result
                    // links to the original activation, but a later trigger
                    // from the heap has no installed slot or new action.
                    Event::OwnRunSuccessful | Event::OwnTargetSuccessful | Event::OwnRunEnded
                        if self.runner.discard.iter().any(|p| p.uid == source.uid) =>
                    {
                        crate::Cause::PrintOnly(source)
                    }
                    _ => crate::Cause::Card(source),
                })
            }),
            // A card's own play instructions retain their action and receipt.
            // Reactions to them still own separate invocations.
            !matches!(
                event,
                Event::Emptied | Event::Played | Event::FirstPlayOfTitle
            ),
            run::EncounterOwner::reaction(self, event, subject),
            tasks,
        );
        Ok(())
    }
    /// One removal is one reaction, irrespective of the number of tags.
    pub(crate) fn remove_tags_by(&mut self, owner: Side, n: u16) -> Result<()> {
        self.remove_tags_for(owner, n, None)
    }

    pub(crate) fn remove_tags_for(
        &mut self,
        owner: Side,
        n: u16,
        purpose: Option<crate::TagPurpose>,
    ) -> Result<()> {
        self.remove_tags_inner(owner, n, purpose, false)
    }

    pub(crate) fn remove_paid_tag(&mut self) -> Result<()> {
        self.remove_tags_inner(Runner, 1, None, true)
    }

    fn remove_tags_inner(
        &mut self,
        owner: Side,
        n: u16,
        purpose: Option<crate::TagPurpose>,
        paid: bool,
    ) -> Result<()> {
        let removed = n.min(self.runner.tags);
        self.runner.tags -= removed;
        if removed == 0 {
            return Ok(());
        }
        let receipt = self.record_occurrence(Occurrence::Tags {
            by: owner,
            delta: -i32::from(removed),
            purpose,
        });
        if paid {
            self.settle_payment(crate::PaymentReason::RemoveTag, receipt);
        }
        self.during_event(receipt, |g| {
            if !std::mem::replace(&mut g.removed_tag, true) {
                g.trigger(g.corp.identity.uid, Event::FirstTagRemoved)?;
            }
            if owner == Runner {
                g.tag_escaped(Event::RunnerRemovedTag)?;
            }
            Ok(())
        })
    }

    fn tag_protection(&self) -> (bool, bool) {
        let Some(r) = self.run.as_ref().filter(|r| r.phase != run::Window::RunEnd) else {
            return (false, false);
        };
        let first = !r.tag_attempted
            && runner::bonuses(self).any(|m| m == cards::Modifier::PreventFirstTagEachRun);
        let all = r.source.is_some_and(|uid| {
            self.rig.iter().any(|p| {
                p.uid == uid
                    && p.faceup
                    && definition(p.id).is_some_and(|d| {
                        d.modifiers.contains(&cards::Modifier::PreventTagsOnOwnRun)
                    })
            })
        });
        (first, all)
    }

    pub fn cannot_pay_tag(&self) -> bool {
        let (first, all) = self.tag_protection();
        first || all
    }

    pub fn tag(&mut self, n: u16) -> Result<()> {
        self.offer_tags(None, n, None)
    }

    /// Bind delayed reactions to the announcing copy across a prevention
    /// decision. A wholly avoided tag never pays out the source's effect.
    pub(crate) fn tag_from(&mut self, source: Uid, n: u16) -> Result<()> {
        self.offer_tags(Some(source), n, None)
    }

    pub(crate) fn tag_then_net(&mut self, source: Uid, tags: u8, net: u8) -> Result<()> {
        if tags == 0 {
            self.queue.push(Task::NetAfterTags {
                source,
                remaining: net,
            });
            return Ok(());
        }
        self.offer_tags(Some(source), tags.into(), Some(net))
    }

    fn offer_tags(&mut self, notify: Option<Uid>, n: u16, paired_net: Option<u8>) -> Result<()> {
        if n == 0 {
            return Ok(());
        }
        self.runner_state.tag_attempts = self.runner_state.tag_attempts.saturating_add(1);
        let (first, all) = self.tag_protection();
        if first {
            self.run.as_mut().ok_or("Missing run")?.tag_attempted = true;
        }
        let shield = self
            .runner_state
            .tag_shield
            .take()
            .filter(|&(turn, _)| self.serial.saturating_sub(turn) <= 1)
            .map_or(0, |(_, count)| count);
        let remaining = if all {
            0
        } else {
            n.saturating_sub(shield.into())
        };
        let window = runner::TagWindow {
            offered: n,
            remaining,
            first_in_run: first,
            paired_net,
        };
        if remaining > 0 || paired_net.is_some_and(|n| n > 0) {
            self.runner_state.tag_windows.push(window);
            self.queue.push(Task::FinishTags { notify });
            if crate::prevention::interrupt::runner_reacts(self, Event::BeforeTag)? {
                return Ok(());
            }
            self.queue.pop();
            self.runner_state.tag_windows.pop();
        }
        self.finish_tags(notify, window)
    }

    // Avoiding a batch of tags and voluntarily removing one or more tags
    // count toward the same once-per-turn opportunity.
    fn tag_escaped(&mut self, event: Event) -> Result<()> {
        let first = self.runner_state.tag_escape.replace(self.serial) != Some(self.serial);
        let events = [Some(event), first.then_some(Event::FirstTagEscape)];
        if self.active == Corp {
            runner::observe(self, &events)?;
        }
        self.trigger_rezzed_roots(event)?;
        if self.active == Runner {
            runner::observe(self, &events)?;
        }
        Ok(())
    }

    fn resume_tags(&mut self, notify: Option<Uid>) -> Result<()> {
        let window = self
            .runner_state
            .tag_windows
            .pop()
            .ok_or("No pending tags")?;
        self.finish_tags(notify, window)
    }

    fn finish_tags(&mut self, notify: Option<Uid>, window: runner::TagWindow) -> Result<()> {
        // FinishTags restores the original invocation. Schedule damage in
        // that scope, underneath any reactions to taking or avoiding tags.
        if let Some(remaining) = window.paired_net {
            self.queue.push(Task::NetAfterTags {
                source: notify.ok_or("Missing paired damage source")?,
                remaining,
            });
        }
        if window.remaining > 0 {
            self.take_tags(window.remaining, notify)?;
        }
        if window.remaining < window.offered {
            self.tag_escaped(Event::TagAvoided)?;
        }
        Ok(())
    }

    pub(crate) fn unpreventable_tag(&mut self, n: u8) -> Result<()> {
        self.take_tags(n.into(), None)
    }

    fn take_tags(&mut self, n: u16, source: Option<Uid>) -> Result<()> {
        let was_untagged = self.effective_tags() == 0;
        self.runner.tags = self.runner.tags.checked_add(n).ok_or("Tag limit")?;
        if n > 0 {
            let receipt = self.record_occurrence(Occurrence::Tags {
                by: Runner,
                delta: i32::from(n),
                purpose: None,
            });
            let first = !std::mem::replace(&mut self.received_tag, true);
            if let Some(m) = &mut self.mission {
                m.tag(n);
                // The stack unwinds in reverse. Check victory only after
                // all reactions to this tag have finished resolving.
                self.defer_mission();
            }
            self.queue_tag_reactions(receipt, source, was_untagged, first)?;
        }
        if n > 0
            && let Some(run) = &mut self.run
        {
            // A new tag changes the paid responses available before encounter.
            run.approach_pass = None;
            run.passed_tag = false;
            run.passed_removal = false;
        }
        Ok(())
    }

    pub(crate) fn settle(&mut self) -> Result<()> {
        // Entry decisions live on the run, outside the regular prompt.
        // Stop when one opens, before the next reaction can take its place.
        // Older saves may already be resolving a trace above such a decision.
        // Let that trace and its consequences finish before returning to it.
        let pending_entry = self.run.as_ref().and_then(run::Run::entry_question);
        // Earlier choices can leave an arbitrarily deep stack of callers.
        // Bound automatic work between returns to those callers. Only a
        // new minimum depth counts as progress, so pushing and popping the
        // same work cannot keep a runaway reaction alive.
        const MAX_STEPS_WITHOUT_PROGRESS: usize = 1024;
        let mut min_depth = self.queue.len();
        let mut steps = 0;
        loop {
            if self.queue.len() < min_depth {
                min_depth = self.queue.len();
                steps = 0;
            }
            if steps == MAX_STEPS_WITHOUT_PROGRESS {
                return Err("Too many effects in one decision");
            }
            steps += 1;
            // A win freezes the board at the award, before the next checkpoint
            // can destroy the remote from which the last agenda was scored.
            if self.is_finished() {
                return Ok(());
            }
            if self.run.as_ref().is_some_and(run::Run::forced_encounter) {
                self.retire_lost_encounters();
            }
            // An empty remote is destroyed before a triggered effect can
            // offer it as a target. A replacement reserves its server
            // through both discount allocation and source selection.
            let reserved = self
                .replacement
                .as_ref()
                .map(|r| r.server.as_str())
                .or_else(|| self.funding.as_ref()?.installation_site());
            self.servers.retain(|s| {
                !s.root.is_empty()
                    || !s.ice.is_empty()
                    || run::central(&s.id)
                    || reserved == Some(s.id.as_str())
                    || self.queue.iter().any(|task| {
                        matches!(task, Task::FundCorpInstall(plan) | Task::PlacePaidCorpInstall(plan) if plan.server == s.id)
                            || crate::corp_extra::orders::top::reserves(task, &s.id)
                    })
            });
            // A paid action may suspend for target selection before the
            // window resumes. Never retain a queued choice for a lost site.
            if let Some(r) = &mut self.run
                && r.moving.is_some()
                && !self.servers.iter().any(|s| s.id == r.server)
            {
                r.moving = None;
            }
            if self.runner_point_tax.is_some() {
                self.refresh_runner_points()?;
                if self.has_winning_score(Runner) {
                    self.win(Runner, "points");
                }
            }
            if std::mem::take(&mut self.runner_state.recheck_corp_score)
                && self.has_winning_score(Corp)
            {
                self.win(Corp, "points");
            }
            if self.is_finished()
                || self.funding.is_some()
                || self.prevention.is_some()
                || self.prompt.is_some()
                || self.runner_pending.is_some()
                || self
                    .run
                    .as_ref()
                    .and_then(run::Run::entry_question)
                    .is_some_and(|q| Some(q) != pending_entry)
                || matches!(self.phase, Phase::Replace | Phase::RaidPayout)
            {
                return Ok(());
            }
            if self.settle_heap()? {
                return Ok(());
            }
            // A paid extra break may still need a subroutine selection. Keep
            // its parent batch paused until the row has actually been broken.
            if matches!(self.queue.last(), Some(Task::ResumeBreak(_)))
                && self.phase == Phase::Run
                && self
                    .run
                    .as_ref()
                    .is_some_and(|r| r.phase == run::Window::Break)
            {
                return Ok(());
            }
            if !self
                .queue
                .last()
                .is_some_and(|task| self.suspended_by_run(self.queue.len(), task))
                && let Some((task, encounter)) = self.queue.pop_instruction()
            {
                // A reaction can remove or grant rows before the normal
                // return to priority. Reconcile the live layout before a
                // resumed break consults intent or announced row identities.
                if matches!(
                    task,
                    Task::PaidActivation(_)
                        | Task::ResumeBreak(_)
                        | Task::ConfirmBreak { .. }
                        | Task::ReportBreak { .. }
                ) && self
                    .run
                    .as_ref()
                    .is_some_and(|r| r.phase == run::Window::EncounterIce)
                {
                    run::refresh_rows(self)?;
                }
                match task {
                    // The matching trigger list was exhausted or invalidated.
                    Task::Scheduled(_) => (),
                    Task::AnnouncePlay {
                        card,
                        from,
                        remove_after,
                        payment,
                        discount,
                        quoted,
                    } => {
                        self.announce_play(
                            card,
                            from,
                            remove_after,
                            payment,
                            discount.map(|quote| *quote),
                            &quoted,
                        )?;
                    }
                    Task::RunnerPlayed(source) => runner::played(self, source)?,
                    Task::OpenRunEnd => run::open_run_end(self)?,
                    Task::AwaitRun(_) => (),
                    Task::StrengthenIce { source, amount } => {
                        if self
                            .servers
                            .iter()
                            .any(|s| s.ice.iter().any(|p| p.uid == source))
                            && let Some(run) = &mut self.run
                        {
                            run.strengthen(source, amount);
                        }
                    }
                    Task::AfterIceDamage { owner, ice, next } => {
                        if owner.is_live(self) {
                            run::after_damage(self, ice, next)?;
                        }
                    }
                    Task::InstalledEffect {
                        source,
                        target,
                        owner,
                        effect,
                    } => {
                        if self.installed().any(|p| InstalledTarget::from(p) == target)
                            && (!matches!(effect, Effect::OnPass { .. }) || owner.is_live(self))
                        {
                            self.instruction(source.print.card().side, source.uid, effect, None)?;
                        }
                    }
                    Task::SubroutineEffect { source, effect } => {
                        // A delayed self-trash cannot reach into Archives or
                        // trash a new installation of the same physical copy.
                        if effect != Effect::TrashSelf
                            || self
                                .installed()
                                .any(|p| p.uid == source.uid && p.handle == source.handle)
                        {
                            self.instruction(Corp, source.uid, effect, None)?;
                        }
                    }
                    Task::FireCaptured {
                        owner,
                        ice,
                        row,
                        instruction,
                    } => {
                        if owner.is_live(self) {
                            let sub = instruction.borrowed().ok_or("Missing subroutine")?;
                            run::fire_captured(self, ice, row, sub)?;
                        }
                    }
                    Task::SubroutineResolved { run, ice, .. } => {
                        if run::RunOwner::current(self) == Some(run)
                            && let Some(r) = self.run.as_mut()
                        {
                            r.resolved_subroutine = true;
                            // An event can leave play during a nested effect.
                            // Its copy in the heap cannot gain new counters.
                            if let Some(source) = r.source
                                && self
                                    .runner
                                    .resolving
                                    .iter()
                                    .chain(runner::active(self))
                                    .find(|p| p.uid == source)
                                    .is_some_and(|p| {
                                        self.matches_subject(
                                            p,
                                            Event::OwnSubroutineResolved,
                                            Some(ice),
                                        )
                                    })
                            {
                                self.trigger_on(source, Event::OwnSubroutineResolved, Some(ice))?;
                            }
                        }
                    }
                    Task::AfterPlay(source) => self.trigger(source, Event::PlayEnded)?,
                    Task::DamageLosses {
                        kind,
                        actor,
                        hit,
                        losses,
                        removed,
                    } => self.commit_damage_losses(kind, actor, hit, &losses, removed)?,
                    Task::GripPayment { losses, removed } => {
                        self.commit_grip_payment(&losses, removed)?;
                    }
                    Task::BeforeEventDiscard(source) => {
                        if self.can_replace_heap()
                            && self.current(Runner).is_none_or(|p| p.uid != source)
                            && self
                                .runner
                                .resolving
                                .iter()
                                .any(|p| p.uid == source && !p.created)
                        {
                            self.runner_state
                                .heap_targets
                                .push(runner::PendingHeapTarget::new(
                                    source,
                                    Location::Resolving,
                                    None,
                                ));
                        }
                    }
                    Task::Expose(uid) => self.expose(uid)?,
                    Task::CompleteExposure(attempt) => attempt.resolve(self)?,
                    Task::ConfirmBreak {
                        ice,
                        source,
                        rows,
                        resolution,
                    } => crate::run::confirm_break(self, ice, source, rows, resolution)?,
                    Task::AfterRigTrash { source, targets } => {
                        pile::batch::after_rig_trash(self, source, targets)?;
                    }
                    Task::DerezReaction(uid) => runner::derezzed(self, uid, true)?,
                    Task::DerezBatch {
                        source,
                        selected,
                        remaining,
                        applied,
                    } => {
                        crate::corp_extra::batches::derez_next(
                            self, source, selected, remaining, applied,
                        )?;
                    }
                    Task::PayTrade { source, index } => {
                        if self.rig.iter().any(|p| p.uid == source && p.faceup) {
                            runner::resolve_paid(self, source, index)?;
                        }
                    }
                    Task::ToGripAfterTrash {
                        source,
                        credits,
                        cards,
                    } => {
                        self.card_gain(source, Runner, credits)?;
                        for card in cards {
                            self.give_to_hand(card, crate::Location::Deck);
                        }
                    }
                    Task::Prevent(pending) => self.continue_prevention(*pending)?,
                    Task::ReportPrevention(receipt) => {
                        self.record_occurrence(Occurrence::DamagePrevented(receipt));
                    }
                    Task::EndActionPhase(owner) => {
                        if owner == self.active && self.phase == Phase::Response {
                            // The queued continuation retains this play's
                            // invocation across reactions and funding prompts.
                            let remaining = self.player(owner).clicks;
                            self.lose_clicks(owner, remaining)?;
                            self.finish_action_phase()?;
                        }
                    }
                    Task::FinishPlay {
                        owner,
                        source,
                        remove_after,
                    } => {
                        let unblank = self
                            .piece(source)
                            .and_then(|p| definition(p.id))
                            .is_some_and(|d| {
                                d.modifiers
                                    .contains(&cards::Modifier::BlankIdentitiesWhileResolving)
                            });
                        let lockdown = self.lockdown().is_some_and(|p| p.uid == source);
                        if lockdown {
                            self.queue.retain_lockdown(source);
                        }
                        let current =
                            lockdown || self.current(owner).is_some_and(|p| p.uid == source);
                        let player = self.player_mut(owner);
                        let terminal = if !current
                            && let Some(i) = player.resolving.iter().position(|p| p.uid == source)
                        {
                            let mut card = player.resolving.remove(i);
                            let expired = std::mem::take(&mut card.credits);
                            card.credit_spent = 0;
                            card.power = 0;
                            card.empty = Default::default();
                            // Terminal ends the entire action phase after the
                            // operation and all of its choices have resolved.
                            let terminal = card.id.card().has_subtype("terminal");
                            let resolved = crate::Source::from(&card);
                            let removal =
                                remove_after.or(card.created.then_some(cards::Removal::Cleanup));
                            if remove_after.is_some() {
                                player.removed.push(card);
                            } else {
                                self.discard_card(card);
                            }
                            self.record_resolution(resolved, removal, expired);
                            if owner == Corp && remove_after.is_none() {
                                runner::notify_on(self, Event::DiscardedOperation, Some(source))?;
                            }
                            // Replacing the trash destination still counts as
                            // trashing the event. Printed removal and cleanup do
                            // not involve a trash at all.
                            if owner == Runner
                                && matches!(remove_after, None | Some(cards::Removal::ReplaceTrash))
                                && !self.runner_state.event_trashed
                            {
                                self.runner_state.event_trashed = true;
                                runner::notify(self, Event::FirstEventTrashed)?;
                            }
                            terminal
                        } else {
                            // An operation may have moved itself during its effect.
                            self.piece(source)
                                .is_some_and(|p| p.id.card().has_subtype("terminal"))
                        };
                        // Announcement and completion are different windows. Finish the
                        // operation (including discard) before its completion reactions.
                        // A reaction may suspend before a terminal ends the phase.
                        if terminal && owner == self.active && self.phase == Phase::Response {
                            // A grant can itself grant another play. Cancel the
                            // pending choices at every depth, leaving the plays'
                            // cleanup, triggers and unchosen cards intact.
                            self.queue.retain(|task| {
                                !matches!(
                                    task,
                                    Task::ContinueTop { .. }
                                        | Task::Apply {
                                            effect: Effect::Corp(cards::CorpEffect::Orders(
                                                cards::Orders::PlayOperations { .. }
                                            )),
                                            ..
                                        }
                                )
                            });
                            self.queue.push_after_play(Task::EndActionPhase(owner));
                        }
                        if owner == Corp {
                            self.operation_window = true;
                            self.trigger_on(
                                self.corp.identity.uid,
                                Event::OperationOrExpend,
                                Some(source),
                            )?;
                        }
                        if unblank && let Some(limit) = self.restored_limit() {
                            self.effects(
                                Corp,
                                self.corp.identity.uid,
                                &[Effect::KeepRemotes(limit)],
                            )?;
                        }
                    }
                    Task::ResumeBreak(plan) => plan.resume(self)?,
                    Task::PaidActivation(paid) => paid.resume(self)?,
                    Task::ResumeScore {
                        agenda,
                        origin,
                        first,
                        waited,
                    } => {
                        let site =
                            origin.and_then(|id| self.servers.iter().position(|s| s.id == id));
                        runner::notify_on(self, Event::Scored, Some(agenda))?;
                        crate::corp_extra::score_reactions(self, agenda, site, first, waited)?;
                    }
                    Task::RevealIfUnrezzed(target) => self.reveal_if_unrezzed(target),
                    Task::RemoveArchiveCopies(target) => {
                        let faceup = self
                            .corp_targets()
                            .find(|p| crate::Source::from(*p) == target)
                            .map(|p| p.faceup);
                        if let Some(faceup) = faceup {
                            if !faceup {
                                self.reveal_if_unrezzed(target);
                            }
                            let copies: Vec<_> = self
                                .corp
                                .discard
                                .iter()
                                .filter(|p| p.id == target.print)
                                .map(|p| p.uid)
                                .collect();
                            for uid in copies {
                                let p = self.take(uid)?;
                                self.corp.removed.push(p);
                            }
                        }
                    }
                    Task::ResumeBypasses {
                        encounter,
                        ice,
                        latent,
                    } => {
                        if encounter.is_none_or(|e| e.is_current(self)) {
                            run::resume_bypasses(self, ice, &latent)?;
                        }
                    }
                    Task::ResolveBypass {
                        ice,
                        encounter,
                        payment,
                    } => {
                        run::resolve_paid_bypass(self, ice, encounter, payment)?;
                    }
                    Task::FinishBypass { ice, encounter } => {
                        run::finish_bypass(self, ice, encounter)?;
                    }
                    Task::EncounterAbility(ice) => {
                        if !self.encounter_trigger_expired(Event::Encountered, Some(ice), encounter)
                            && self.run.as_ref().is_some_and(|r| !r.encounter_prevented)
                        {
                            self.trigger(ice, Event::Encountered)?;
                        }
                    }
                    Task::InstallFromTrash {
                        source,
                        candidates,
                        discount,
                    } => {
                        runner::install_from_trash(self, source, candidates, discount)?;
                    }
                    Task::ContinueAccess { uid, choice } => {
                        run::continue_access(self, uid, choice)?
                    }
                    Task::CloseAccess(uid) => {
                        if self.accessed_card() == Some(uid) {
                            crate::run::finish_access(self, uid)?;
                        }
                    }
                    Task::EndAccess { .. } => {
                        self.record_occurrence(Occurrence::AccessEnded);
                    }
                    Task::TrashDestination(pending) => pending.resume(self)?,
                    Task::AfterAccessTrash { uid, priced } => {
                        let pending = runner::access_trash(self, uid, priced);
                        runner::queue_observers(self, pending)?;
                    }
                    Task::RemoveAccess { source, target } => {
                        if self.accessed_card() == Some(target) {
                            self.piece_mut(source).ok_or("Missing removal source")?.used =
                                Some(self.serial);
                            // Removal neither steals nor trashes the target. Keep the
                            // inspection open through its access-end reactions.
                            let from = self.location_before_move(target);
                            let card = self.detach(target)?;
                            self.place_removed(card, from, cards::Removal::RemoveTarget);
                            if !crate::runner::access_left(self, target)? {
                                crate::run::finish_access(self, target)?;
                            }
                        }
                    }
                    Task::PowerTrashAccess {
                        source,
                        target,
                        credits,
                    } => {
                        let spent = self.spend_power_for(
                            source,
                            1,
                            Some(crate::CounterPurpose::PayWithStealth { credits }),
                        )?;
                        self.settle_payment(crate::PaymentReason::PowerAndStealth(source), spent);
                        crate::run::trash_after_payment(self, target)?;
                    }
                    // Upgraded to a paid interaction on import unless the
                    // owning run has already ended.
                    Task::BreakExcept { .. } => {}
                    Task::AbilityBalance { source, cost } => {
                        crate::pay::ability_balance(self, source, cost)?
                    }
                    Task::BoostAndBreak {
                        source,
                        from,
                        ice,
                        amount,
                        owner,
                    } => self.combined_boost(source, from, ice, amount, owner)?,
                    Task::BoostAfterPayment {
                        source,
                        amount,
                        owner,
                    } => {
                        self.paid_boost(source, amount, None, owner, false)?;
                    }
                    Task::RunnerAfter(next) => runner::after(self, next)?,
                    Task::RunnerTriggers(pending) => runner::triggers(self, pending)?,
                    Task::CostObservers(group) => group.finish(self)?,
                    Task::ArchiveAlternates(_) => {}
                    Task::Triggers {
                        event,
                        subject,
                        remaining,
                    } => self.resume_triggers(event, subject, remaining, encounter)?,
                    Task::RevealBids { result, event } => crate::psi::reveal(self, result, event)?,
                    Task::TraceBids { source, bid, .. } => crate::trace::offer(self, source, bid)?,
                    Task::AfterScoreDeclaration { agenda, cost } => {
                        self.after_score_declaration(agenda, cost)?
                    }
                    Task::CompleteScore(agenda) => self.complete_score(agenda)?,
                    Task::SetRunPosition => run::set_initial_position(self),
                    Task::AdvanceInstalled { uid, counters } => {
                        if self.installed().any(|p| p.uid == uid) {
                            self.place_advancement(uid, counters)?;
                        }
                    }
                    Task::PayPrintedSteal(uid) => run::pay_printed(self, uid)?,
                    Task::PaidAccessHost { target, source } => {
                        run::leave_access(self, target, Some(source))?;
                    }
                    Task::PaidAccessTrash(uid) => {
                        // The access rule, not the card's triggered ability,
                        // owns the trash once the payment window closes.
                        self.start_rule(crate::Rule::AccessTrash);
                        run::trash_after_payment(self, uid)?;
                    }
                    Task::PaidAbilityTrash(uid) => run::trash_after_payment(self, uid)?,
                    Task::PaidToolTrash {
                        target,
                        source,
                        follow,
                    } => {
                        run::trash_with_tool(self, target, source, follow)?;
                    }
                    Task::PowerIfInstalled { source, amount } => {
                        if self.rig.iter().any(|piece| piece.uid == source) {
                            self.add_power(source, amount)?;
                        }
                    }
                    Task::CompleteSteal(uid) => run::complete_steal(self, uid)?,
                    Task::CompleteRez {
                        source,
                        cost,
                        quote,
                    } => {
                        // The forfeit stands even if its reactions removed
                        // the unrezzed copy before the credit payment.
                        if self.pending_rez_target(source) {
                            crate::pay::corp::Bill::QuotedRez(source, quote).pay(self, cost)?;
                        }
                    }
                    Task::RevealPaid {
                        source,
                        paid,
                        quote,
                        random_trash,
                    } => self.finish_rez_costs(source, paid, quote, random_trash)?,
                    Task::CheckJackOut => run::check_jack_out(self)?,
                    Task::PayJackOut => run::complete_jack_out(self)?,
                    Task::GainBadPublicity(n) => {
                        if n > 0 {
                            self.bad_pub =
                                self.bad_pub.checked_add(n).ok_or("Bad publicity limit")?;
                            self.record_occurrence(Occurrence::BadPublicity(i16::from(n)));
                            runner::notify(self, Event::BadPublicity)?;
                            self.trigger(self.corp.identity.uid, Event::BadPublicity)?;
                            self.first_identity_trigger(Event::FirstBadPublicity, None)?;
                        }
                    }
                    Task::ReportBreak {
                        source,
                        broken,
                        printed,
                        resolution,
                    } => run::report_break(self, source, broken, printed, resolution)?,
                    Task::ApproachCorp(ice) => run::approach_corp(self, ice)?,
                    Task::ForcedStop(stop) => stop.finish(self)?,
                    Task::FinishTags { notify } => self.resume_tags(notify)?,
                    Task::NetAfterTags { source, remaining } => {
                        self.net_after_tags(source, remaining)?
                    }
                    Task::CompleteJackOut => run::finish_jack(self)?,
                    Task::FundCorpInstall(plan) => plan.fund(self)?,
                    Task::PlacePaidCorpInstall(plan) => plan.complete(self)?,
                    Task::CorpInstallReactions(placement) => placement.react(self)?,
                    Task::AfterProgramTrash {
                        incoming,
                        funding,
                        install,
                    } => {
                        if let Some(terms) = install {
                            terms.resume(&mut self.runner_state)?;
                        }
                        let allocated = funding.is_some();
                        self.funding = funding;
                        runner::after_program_trash(self, *incoming)?;
                        if allocated && self.funding.is_some() {
                            return Err("Installation payment did not settle");
                        }
                    }
                    Task::PaidRunnerInstall(paid) => paid.place(self)?,
                    Task::ResumeArchive(uid) => run::archive_host::resume(self, uid)?,
                    Task::OrderAfterTrash {
                        source,
                        remaining,
                        runner,
                    } => order::resume_stack(self, source, &remaining, runner)?,
                    Task::Breach(next) => next.resume(self)?,
                    Task::ContinueTop {
                        source,
                        count,
                        handles,
                    } => crate::corp_extra::orders::top::resume(self, source, count, handles)?,
                    Task::AccessInHand(uid) => run::instructions::access_in_hand(self, uid)?,
                    Task::OpenFirstTurn => self.open_first_turn()?,
                    Task::OpeningDeck(seat) => self.open_stack(seat)?,
                    Task::OpeningPreset(preset) => {
                        let seat = preset.prepare(self)?;
                        self.opening_triggers(seat)?;
                    }
                    Task::OpeningHand(seat) => {
                        self.draw(seat, self.opening_size(seat) - self.kept_opening(seat))?
                    }
                    Task::MandatoryDraw => {
                        self.score_locks
                            .retain(|lock| lock.scope != crate::ScoreScope::ScoreAndRezUntilCorp);
                        self.start_rule(Rule::MandatoryDraw);
                        self.trigger_rezzed_roots(Event::AfterMandatoryDraw)?;
                        self.draw(Corp, 1)?;
                    }
                    Task::CheckMission => self.resolve_mission(),
                    Task::CorpAction => {
                        self.trigger_rezzed_roots(Event::CorpAction)?;
                        if self.matches_trigger(&self.corp.identity, Event::CorpAction) {
                            self.trigger(self.corp.identity.uid, Event::CorpAction)?;
                        }
                    }
                    Task::ChooseHeldInstall {
                        source,
                        discount,
                        cards,
                    } => runner::holding::released(self, source, discount, cards)?,
                    Task::DiscardUninstalled(ids) => {
                        for uid in ids {
                            if self.hosted.iter().any(|p| p.uid == uid && p.host.is_none()) {
                                self.trash(uid)?;
                            }
                        }
                    }
                    Task::AnnounceBoardTarget {
                        source,
                        paid,
                        intended,
                    } => paid.announce(self, source, intended)?,
                    Task::ReturnHeld(cards) => {
                        for card in cards {
                            let source = crate::Source::from(&card);
                            self.returned_card(card, source, Location::Hosted, false, true);
                        }
                    }
                    Task::ShuffleHeld(cards) => {
                        let count = cards.len();
                        // Move in host order, each onto the top. Even though
                        // the stack is shuffled, its input order fixes the
                        // next draw for a seeded deal.
                        for card in cards {
                            let Some(card) = self.deck_entry(card, crate::Location::Hosted) else {
                                continue;
                            };
                            self.record_occurrence(crate::Occurrence::Returned {
                                card: crate::Source::from(&card),
                                from: crate::Location::Hosted,
                                hand: None,
                                public: card.faceup,
                                reported: false,
                            });
                            self.return_for_shuffle(card);
                        }
                        self.shuffle_batch(Runner, crate::ShuffleBatch::Hosted(count));
                    }
                    Task::ResolveInterface(payment) => payment.finish(self)?,
                    Task::BeginDiscard => self.discard_step()?,
                    Task::ProtectRig(batch) => batch.offer(self)?,
                    Task::EndTurn => {
                        self.check_mission(Some(self.active));
                        self.check_puzzle_expiry();
                        self.end_raid_turn()?;
                        if !self.is_finished() && self.phase != Phase::RaidPayout {
                            let next = if self.active == Side::Runner
                                && self.heist.is_none()
                                && self.runner_state.extra_turns > 0
                            {
                                self.runner_state.extra_turns -= 1;
                                Side::Runner
                            } else {
                                self.active.other()
                            };
                            self.begin_turn(next)?;
                        }
                    }
                    // A lone entry reaction can be on the stack when a
                    // sibling ends its encounter, before the callback starts.
                    Task::Apply {
                        event: Some(e),
                        subject,
                        ..
                    } if self.encounter_trigger_expired(e, subject, encounter) => {}
                    // Older saves can already contain the expanded callback
                    // of a lone score or trace observer. Validate its source
                    // before entering it, never midway through a sequence
                    // that may legitimately trash itself as its first step.
                    Task::Apply {
                        owner: Runner,
                        source,
                        event: Some(Event::Scored),
                        effect: Effect::Resolve(Event::Scored),
                        ..
                    }
                    | Task::Apply {
                        owner: Runner,
                        source,
                        event: Some(Event::BeforeTrace),
                        effect: Effect::Resolve(Event::BeforeTrace) | Effect::Gain(1),
                        ..
                    } if !runner::Observer::Active.available(self, source) => {}
                    Task::Apply {
                        subject: Some(target),
                        effect: Effect::AdvanceSubject(count),
                        ..
                    } => {
                        if self.installed().any(|p| p.uid == target) {
                            self.place_advancement(target, count.into())?;
                        }
                    }
                    Task::Apply {
                        source,
                        subject: Some(program),
                        event: Some(Event::DelayedTurnEnd),
                        effect: Effect::Runner(trace7_cards::RunnerEffect::ReturnProgramToStack),
                        ..
                    } => runner::return_program(self, source, Some(program))?,
                    Task::Apply {
                        source,
                        subject: Some(program),
                        effect: Effect::Runner(trace7_cards::RunnerEffect::MoveInstalled),
                        ..
                    } => runner::hosting::offer(self, source, program, true)?,
                    Task::Apply {
                        source,
                        subject: Some(target),
                        effect: Effect::OptionalVirus(count),
                        ..
                    } => {
                        if self.rig.iter().any(|p| p.uid == target) {
                            runner::interrupt(
                                self,
                                runner::Pending::Virus {
                                    source,
                                    target,
                                    count,
                                },
                            )?;
                        }
                    }
                    Task::Apply {
                        owner,
                        source,
                        effect,
                        event,
                        sibling,
                        subject,
                    } => {
                        // A lone reaction can already be on the stack when
                        // another ability closes its timing window.
                        if event.is_some_and(|e| self.access_trigger_expired(e, subject)) {
                            continue;
                        }
                        let dispatch =
                            Dispatch::new(owner, source, event, sibling, effect, subject);
                        self.dispatch(dispatch, |g| g.instruction(owner, source, effect, subject))?;
                    }
                }
                continue;
            }
            if runner::enforce_hosts(self)? {
                continue;
            }
            if runner::enforce_memory(self) {
                return Ok(());
            }
            if self.phase == Phase::Run && run::resume(self)? {
                continue;
            }
            if self.heist.is_some()
                && self.active == Runner
                && self.run.is_none()
                && matches!(self.phase, Phase::Action | Phase::Response)
            {
                self.raid_exit();
            }
            return Ok(());
        }
    }
    fn dispatch(
        &mut self,
        origin: Dispatch,
        run: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<()> {
        let previous = self.queue.dispatch.replace(origin);
        let result = run(self);
        self.queue.dispatch = previous;
        result
    }

    fn continuation(&self, owner: Side, source: Uid) -> Option<Dispatch> {
        self.queue
            .dispatch
            .filter(|d| d.owner == owner && d.source == source)
    }

    pub(crate) fn derez_lock_price(&self, uid: Uid) -> Option<i16> {
        self.piece(uid)
            .filter(|p| p.rezzed)
            .and_then(|p| self.root_rez_cost(p))
    }

    pub fn ask(&mut self, side: Side, owner: Side, source: Uid, effect: Effect) -> Result<()> {
        if self.prompt.is_some() {
            return Err("Decision already pending");
        }
        let origin = self.continuation(owner, source);
        self.prompt = Some(Prompt {
            owner,
            source,
            effect,
            subject: origin
                .and_then(|d| d.callback)
                .and_then(|(trigger, uid)| (effect == Effect::Resolve(trigger)).then_some(uid)),
            event: origin.and_then(|d| d.event),
            sibling: origin.and_then(|d| d.sibling),
            event_reduction: None,
            prior_breaks: if matches!(effect, Effect::OfferExtraBreak(_)) {
                self.breaks_by(source)
            } else {
                0
            },
            resume: self.phase,
            priority: self.side,
        });
        self.side = side;
        self.phase = Phase::Choice;
        Ok(())
    }
    pub(crate) fn reveal_breaker_from_stack(&mut self, source: Uid) -> Result<()> {
        grip::begin(self, source, cards::selection::ToGrip::Breaker)
    }

    pub(crate) fn pay_targets(&self, kind: Kind) -> impl Iterator<Item = &Piece> {
        self.rig
            .iter()
            .filter(move |p| p.faceup && p.id.card().kind == kind)
    }

    fn eligible_previous(&self) -> impl Iterator<Item = &Piece> {
        self.servers
            .iter()
            .flat_map(|s| s.ice.iter().chain(&s.root))
            .chain(&self.rig)
            .filter(|p| p.installed != self.serial)
    }
    pub(crate) fn prompt_options(&self, out: &mut Vec<Action>) {
        let Some(prompt) = self.prompt else {
            return;
        };
        match prompt.effect {
            Effect::FollowUpRun
                if !self
                    .run
                    .as_ref()
                    .is_some_and(|run| run.source == Some(prompt.source) && run.follows(self)) =>
            {
                out.push(Action::Answer(false))
            }
            Effect::TrashForRun { minimum, .. } => {
                let maximum = self.runner.hand.len().min(usize::from(u8::MAX));
                out.extend(
                    (usize::from(minimum)..=maximum)
                        .map(|n| Action::Runner(runner::Choice::Amount(n as i16))),
                );
            }
            Effect::OfferRunSubtype(_) => {
                out.push(Action::Answer(false));
                out.extend(
                    self.secondary_subtypes()
                        .into_iter()
                        .map(runner::subtype_choice),
                );
            }
            Effect::Predict(rule) => prediction::options(self, rule, out),
            Effect::OnPass { ice, offer } => run::at_pass::options(self, ice, offer, out),
            Effect::EncounterOffer => run::alternatives::options(self, prompt.source, out),
            Effect::DiscardExcessGrip | Effect::StackFromGrip(_) => out.extend(
                self.runner
                    .hand
                    .iter()
                    .filter(|p| !self.selected.contains(&p.uid))
                    .map(|p| Action::Select(p.uid)),
            ),
            Effect::RezPayment(cost) => self.rez_payments(prompt.source, cost, out),
            Effect::ToGrip(rule) => grip::options(self, rule, out),
            Effect::TrashProtectingIce(site) => {
                if let Some(server) = self.servers.get(site) {
                    out.extend(server.ice.iter().map(|p| Action::Select(p.uid)));
                }
            }
            Effect::Forfeit(request) => forfeit::options(self, request, out),
            Effect::RunnerPile(rule) => pile::options(self, prompt.source, rule, out),
            Effect::ChooseTags(rule) => {
                use cards::selection::TagOffer::*;
                let limit = match rule {
                    Remove(limit) | Amount(limit) => {
                        i16::from(limit).min(trace7_cards::tag_amount(self.runner.tags))
                    }
                    PayToRemove => self.removable_for_credits(prompt.source),
                    TrashToAvoid(limit) => i16::from(limit).min(trace7_cards::tag_amount(
                        crate::prevention::interrupt::tags(self),
                    )),
                    PayToAvoid(unit) => self.avoidable_for_credits(prompt.source, unit),
                };
                out.extend((0..=limit).map(|n| Action::Runner(runner::Choice::Amount(n))));
            }
            Effect::Inspect(step) => inspect::options(self, step, out),
            Effect::KeepRemotes(_) => out.extend(self.remotes_to_keep().map(|(site, _)| {
                Action::CorpChoice(crate::corp_extra::orders::Choice::KeepRemote(
                    site.id.clone(),
                ))
            })),
            Effect::AdvanceForCredits { limit, .. } => out
                .extend((0..=limit).map(|n| Action::Runner(runner::Choice::Amount(i16::from(n))))),
            Effect::OptionalRandomHqAccess
            | Effect::RequireRez(_)
            | Effect::OfferDerezLock(_)
            | Effect::OfferOrderRd(_) => out.extend([Action::Answer(true), Action::Answer(false)]),
            Effect::ClaimAndTrash => {
                if let Some(p) = self.piece(prompt.source) {
                    out.extend((0..=p.credits).map(|n| Action::Runner(runner::Choice::Amount(n))));
                }
                out.push(Action::Answer(false));
            }
            Effect::ChooseFiringOrder => run::firing_options(self, out),
            Effect::PredictExposure(_) => out.extend(runner::type_choices(pile::PREDICTIONS)),
            Effect::ChooseReplacement => {
                if let Some(r) = &self.run {
                    out.extend(r.breach_choices.iter().copied().map(Action::Select));
                }
            }
            Effect::OfferReplacement(rule) => {
                run::replacement::installed::options(self, prompt.source, rule, out)
            }
            Effect::Interrupt(rule) => {
                crate::prevention::interrupt::options(self, prompt.source, rule, out)
            }
            Effect::RunInstruction(rule) => run::instructions::options(self, rule, out),
            Effect::ReplaceBreach(rule) => run::replacement::options(self, rule, out),
            Effect::OrderRd { count, .. } | Effect::SiftRd { count, .. } => {
                order::options(self, count, out)
            }
            Effect::TrashThenOrderStack(n) | Effect::OrderStack(n) => {
                out.extend(
                    self.runner
                        .deck
                        .iter()
                        .take(usize::from(n))
                        .skip(self.selected.len())
                        .map(|p| Action::Select(p.uid)),
                );
            }
            Effect::Aside(step) => run::aside::options(self, step, out),
            Effect::RehostTrojan => out.extend(self.trojans().map(|p| Action::Select(p.uid))),
            Effect::ChooseHost(_) => out.extend(self.attacked_ice().map(|p| Action::Select(p.uid))),
            Effect::Wager(None) => {
                let no_two = crate::psi::limit(self) < 2;
                out.extend(
                    (0..=crate::pay::ability(self, prompt.source))
                        .filter(|n| !no_two || *n != 2)
                        .map(Action::Bid),
                );
            }
            Effect::OfferResourceSearch(Some(_)) => {
                out.extend([Action::Answer(true), Action::Answer(false)])
            }
            Effect::OfferResourceSearch(None) | Effect::Wager(Some(_)) => {
                out.extend([Action::Answer(false), Action::Answer(true)])
            }
            Effect::Psi(_) => {
                let max = crate::psi::limit(self).min(crate::psi::available(self, self.side));
                out.extend((0..=max).map(Action::Bid));
            }
            Effect::Trace(_) => {
                out.extend((0..=crate::trace::budget(self, self.side)).map(Action::Bid))
            }
            Effect::BottomBeforeDraw(n) | Effect::BottomBeforeSharedDraw(n) => {
                let mut cards = self
                    .runner
                    .deck
                    .iter()
                    .take(usize::from(n) + 1)
                    .collect::<Vec<_>>();
                cards.sort_by_key(|p| p.id.name());
                out.extend(cards.into_iter().map(|p| Action::Select(p.uid)));
            }
            Effect::RezFree => out.extend(self.free_rez_targets().map(Action::Select)),
            Effect::OptionalRezIce | Effect::SelectRezIce(_) => {
                out.extend(self.free_ice_targets().map(Action::Select));
                out.push(Action::Answer(false));
            }
            Effect::RequireRezIce(_) => {
                out.extend(self.free_ice_targets().map(Action::Select));
            }
            Effect::AdvancePrevious(_) => {
                out.extend(self.eligible_previous().map(|p| Action::Select(p.uid)))
            }
            Effect::TrashAsCost(kind) => {
                out.extend(self.pay_targets(kind).map(|p| Action::Select(p.uid)))
            }
            Effect::TrashProgramOrHardware => out.extend(
                self.installed_hardware_or_programs()
                    .map(|p| Action::Select(p.uid)),
            ),
            Effect::Order(_) => self.order_options(out),
            Effect::Deposit(cap) => {
                out.extend((0..=self.player(prompt.owner).credits.min(cap)).map(Action::Deposit))
            }
            Effect::Resolve(event) => self.card_options(prompt.source, event, out),
            Effect::GainOrDraw {
                both_if_tagged: true,
                ..
            } if self.is_tagged() => {
                out.extend([
                    Action::Answer(true),
                    Action::Answer(false),
                    Action::Both(true),
                    Action::Both(false),
                ]);
            }
            Effect::MoveAndTrashIce | Effect::MoveIceOutermost => {
                run::reroute::destinations(self, prompt.source, out)
            }
            Effect::Corp(effect) => corp_extra::options(self, prompt.source, effect, out),
            _ => out.extend([Action::Answer(true), Action::Answer(false)]),
        }
        if out.contains(&Action::Answer(false))
            && let Some(decline) = self.decline_window()
        {
            out.push(decline);
        }
    }

    fn trash_stack(&mut self, by: Side, count: u8) -> Result<()> {
        let start = self.runner.discard.len();
        let count = self.runner.deck.len().min(usize::from(count));
        if count > 0 {
            self.disclose();
        }
        if count > 0 {
            self.runner_state.stack.changed();
        }
        for mut card in self.runner.deck.drain(..count) {
            card.faceup = true;
            self.runner.discard.push(card);
        }
        self.heap_batch(start, crate::Location::Deck, by)
    }

    fn instruction(
        &mut self,
        owner: Side,
        source: Uid,
        effect: Effect,
        subject: Option<Uid>,
    ) -> Result<()> {
        let missing = "Missing effect source";
        match effect {
            Effect::FlipTo(reverse) => {
                let piece = self.piece_mut(source).ok_or(missing)?;
                if !definition(reverse).is_some_and(|d| {
                    d.modifiers
                        .contains(&cards::Modifier::FrontPrint(piece.id.name()))
                }) {
                    return Err("Invalid reverse print");
                }
                piece.id = reverse;
                // The invocation still belongs to the front. Record the new
                // public face before a later effect can move or revert it.
                let card = crate::Source::from(&*piece);
                self.record_occurrence(crate::Occurrence::Flipped(card));
            }
            Effect::InstallReverse(reverse) => runner::install_reverse(self, source, reverse)?,
            Effect::TurnOver { reverse, attach_to } => {
                let host = attach_to.filter(|uid| self.ice_hosts().any(|p| p.uid == *uid));
                let Some(p) = self
                    .rig
                    .iter_mut()
                    .chain(self.servers.iter_mut().flat_map(|s| &mut s.ice))
                    .find(|p| p.uid == source)
                else {
                    return Ok(());
                };
                if let Some(uid) = host {
                    p.host = Some(uid);
                }
                p.id = reverse;
                if p.faceup || p.rezzed {
                    let card = crate::Source::from(&*p);
                    self.record_occurrence(crate::Occurrence::Flipped(card));
                }
            }
            Effect::SetFace(face) => {
                let piece = self.piece_mut(source).ok_or("Missing double-sided card")?;
                piece.face = face;
                if piece.id.card().kind == crate::Kind::Identity && face != 0 {
                    let identity = crate::Source::from(&*piece);
                    self.record_occurrence(crate::Occurrence::IdentityFace { identity, face });
                }
            }
            Effect::Gain(n) => self.card_gain(source, owner, n)?,
            Effect::TakeCredits(maximum) => self.credit_transfer(
                owner,
                source,
                None,
                cards::economy::Transfer::immediate(maximum, 1),
            )?,
            Effect::Refund(n) => {
                self.card_income_for(
                    source,
                    owner,
                    i16::from(n),
                    crate::Pool::Credits,
                    Some(crate::PaymentReason::Refund),
                )?;
            }
            Effect::RepayIncome(n) => {
                if let Some(i) = self
                    .runner_state
                    .action_income
                    .iter()
                    .position(|&uid| uid == source)
                {
                    self.runner_state.action_income.remove(i);
                    self.pay(owner, n.min(self.player(owner).credits))?;
                }
            }
            Effect::GainPrintedCost(uid) => {
                if let Some(cost) = self.piece(uid).and_then(|p| p.id.card().cost) {
                    self.card_gain(source, owner, cost)?;
                }
            }
            Effect::TrashExposedAsset(uid) => {
                // OwnExposure already established success. Hosted assets
                // are eligible even though their faces are not remembered.
                if self.installed().any(|p| {
                    p.uid == uid && matches!(p.id.card().kind, Kind::Asset | Kind::Upgrade)
                }) {
                    self.trash_by(Runner, uid)?;
                }
            }
            Effect::RezOrTrash(cost) => self.ask(Corp, Corp, source, Effect::RezOrTrash(cost))?,
            Effect::KeepRemotes(_) => self.ask(Corp, Corp, source, effect)?,
            Effect::AdvanceForCredits { .. } => self.ask(Runner, owner, source, effect)?,
            Effect::GainFor(side, n) => self.card_gain(source, side, n)?,
            Effect::GainCombinedScore(side) => self.card_gain(
                source,
                side,
                self.corp.points.saturating_add(self.runner.points).max(0),
            )?,
            Effect::BlockAdvancementNextTurn => {
                self.advancement_blocked = self.serial.checked_add(1)
            }
            Effect::DrawFor(side, n) => self.draw(side, n.into())?,
            Effect::NetPerGrip => {
                self.damage_from(source, self.runner.hand.len(), cards::behavior::Damage::Net)?
            }
            Effect::RandomGripToBottomIfAble(count) => {
                if self.runner.hand.len() >= usize::from(count) {
                    self.return_random_grip(count)?;
                }
            }
            Effect::Breach { server, skip_root } => run::breach_server(self, server, skip_root)?,
            Effect::AdditionalBreach(server) => run::additional_breach(self, server.id())?,
            Effect::ScoreInstalled => {
                if self
                    .piece(source)
                    .is_some_and(|p| self.may_score_installed(p))
                {
                    self.award(source, Side::Corp)?;
                }
            }
            Effect::MarkUsed => {
                self.piece_mut(source).ok_or("Missing source")?.used = Some(self.serial);
            }
            Effect::GainPerTag => self.card_gain(
                source,
                owner,
                i16::try_from(self.effective_tags()).map_err(|_| "Credit limit")?,
            )?,
            Effect::RecoverSelf => {
                if self.player(owner).discard.iter().any(|p| p.uid == source)
                    && (owner == Corp || !self.heap_locked())
                {
                    let mut p = self.take(source)?;
                    if owner == Corp {
                        self.reveal_by_corp(p.id);
                    }
                    self.rotate(&mut p);
                    p.faceup = false;
                    self.player_mut(owner).hand.push(p);
                }
            }
            Effect::GainClicks(n) => self.gain_clicks(owner, n)?,
            Effect::Draw(n) => self.draw(owner, n.into())?,
            Effect::DrawPerAccess => {
                let n = self.run.as_ref().map_or(0, |run| run.actual_accesses);
                self.draw(owner, n)?;
            }
            Effect::LookTop {
                pile,
                count,
                public_count,
                revealed,
            } => {
                self.inspect_prefix(owner, pile, count.into(), public_count, revealed);
            }
            Effect::DrawBottom => {
                if owner == Corp || self.runner_draw_limit() > 0 {
                    let deck = self.edit_deck(owner);
                    if !deck.is_empty() {
                        deck.rotate_right(1);
                    }
                }
                self.draw(owner, 1)?;
            }
            Effect::DrawTogether(n) => self.draw_together(n.into())?,
            Effect::OfferRunSubtype(ice) => {
                if self.run.as_ref().is_some_and(|r| r.ice == Some(ice)) {
                    self.ask(owner, owner, source, Effect::OfferRunSubtype(ice))?;
                }
            }
            Effect::OfferBothDraw(first) => {
                let side = if first.is_none() {
                    self.active
                } else {
                    self.active.other()
                };
                self.ask(side, owner, source, Effect::OfferBothDraw(first))?;
            }
            Effect::ExtraCentralAccess(n) => {
                self.central_extra_access = self.central_extra_access.saturating_add(u16::from(n));
            }
            Effect::RevealStackSplit { count, trash, per } => {
                let count = self.runner.deck.len().min(usize::from(count));
                let start = self.runner.discard.len();
                let mut cards = Vec::with_capacity(count);
                self.reveal_top_cards(Runner, Runner, count, true);
                if count > 0 {
                    self.runner_state.stack.changed();
                }
                for mut p in self.runner.deck.drain(..count) {
                    if p.id.card().kind == trash {
                        p.faceup = true;
                        self.runner.discard.push(p);
                    } else {
                        cards.push(p);
                    }
                }
                let credits = per * (self.runner.discard.len() - start) as i16;
                self.queue.push(Task::ToGripAfterTrash {
                    source,
                    credits,
                    cards,
                });
                self.heap_batch(start, crate::Location::Deck, Runner)?;
            }
            Effect::TrashStack { by, count } => self.trash_stack(by, count)?,
            Effect::TrashStackAndInstall { count, discount } => {
                let candidates = self
                    .runner
                    .deck
                    .iter()
                    .take(usize::from(count))
                    .map(|p| p.uid)
                    .collect();
                self.queue.push(Task::InstallFromTrash {
                    source,
                    candidates,
                    discount,
                });
                self.trash_stack(Runner, count)?;
            }
            Effect::GainAgendaValue { agenda, side } => {
                if let Some(points) = self.piece(agenda).and_then(|p| p.score_points(side)) {
                    self.card_gain(source, owner, points.max(0))?;
                }
            }
            Effect::TrashRandomHq { by, count } => self.trash_random_hq(by, count)?,
            Effect::TrashFromRd(count) => {
                for _ in 0..count {
                    let Some(uid) = self.corp.deck.first().map(|p| p.uid) else {
                        break;
                    };
                    self.trash_installed(Some(owner), uid)?;
                }
            }
            Effect::PreventDrawByTrashingRd => self.prevent_draw_by_trashing_rd(source)?,
            Effect::TrashTop | Effect::TrashTopRd => {
                let side = if effect == Effect::TrashTopRd {
                    Corp
                } else {
                    owner
                };
                if let Some(uid) = self.player(side).deck.first().map(|p| p.uid) {
                    self.trash_installed((owner == Corp).then_some(Corp), uid)?;
                }
            }
            Effect::Countdown => {
                // A preceding draw or other reaction can remove the
                // installation before its automatic countdown resolves.
                let Some(current) = self.installed().find(|p| p.uid == source).map(|p| p.power)
                else {
                    return Ok(());
                };
                let payment = if current > 0 {
                    self.spend_power_for(source, 1, None)?
                } else {
                    None
                };
                if current <= 1 {
                    self.during_event(payment, |g| g.trigger(source, Event::Emptied))?;
                }
            }
            Effect::OnPass { ice, offer } => run::at_pass::begin(self, owner, source, ice, offer)?,
            Effect::Predict(rule) => prediction::begin(self, source, rule)?,
            Effect::OfferRevealDraw { target, price } => {
                if self.corp.hand.iter().any(|p| p.uid == target)
                    && crate::pay::ability(self, source) >= price
                {
                    self.ask(Runner, Runner, source, effect)?;
                }
            }
            Effect::RevealInGrip(target) => {
                if let Some(p) = self.runner.hand.iter().find(|p| p.uid == target) {
                    self.reveal_one(Runner, p.id, Some(crate::Location::Hand));
                }
            }
            Effect::RevealInHq(target) => {
                if let Some(p) = self.corp.hand.iter().find(|p| p.uid == target) {
                    self.reveal_group(Corp, vec![p.id], Some(crate::Location::Hand), true);
                }
            }
            Effect::SetTraceBase(value) => crate::trace::set_base(self, value)?,
            Effect::ShuffleDeck(side) => self.shuffle(side),
            Effect::ShuffleHandBack => self.shuffle_hand_back(owner),
            Effect::RemoveFromTop(n, reason) => {
                let deck = self.edit_deck(owner);
                let limit = deck.len().min(usize::from(n));
                let cards = deck.drain(..limit).collect::<Vec<_>>();
                if !cards.is_empty() {
                    self.disclose();
                }
                for card in cards {
                    self.place_removed(card, crate::Location::Deck, reason);
                }
            }
            Effect::ShuffleHandAndDiscard => {
                if owner != Runner || !self.heap_locked() {
                    let player = self.player_mut(owner);
                    for p in &mut player.discard {
                        p.faceup = false;
                    }
                    player.hand.append(&mut player.discard);
                }
                self.shuffle_hand_back(owner);
            }
            Effect::ToGrip(cards::selection::ToGrip::Breaker) => {
                runner::search_stack(self, runner::After::RevealBreaker(source))?
            }
            Effect::ToGrip(rule) => grip::begin(self, source, rule)?,
            Effect::TrashProtectingIce(site) => {
                if self.servers.get(site).is_some_and(|s| !s.ice.is_empty()) {
                    self.ask(Corp, owner, source, effect)?;
                }
            }
            Effect::HostOpening {
                count,
                shuffle_back,
            } => {
                let ids: Vec<_> = self
                    .runner
                    .deck
                    .iter()
                    .take(usize::from(count))
                    .map(|p| p.uid)
                    .collect();
                for uid in ids {
                    self.host_hidden(source, uid)?;
                }
                pile::begin(
                    self,
                    source,
                    cards::selection::RunnerPile::ShuffleHeld(shuffle_back),
                )?;
            }
            Effect::Forfeit(request) => forfeit::resolve(self, owner, source, request, None)?,
            Effect::RunnerPile(rule) => pile::begin(self, source, rule)?,
            Effect::ChooseTags(rule) => {
                let available = match rule {
                    cards::selection::TagOffer::Amount(_) => self.runner.tags > 0,
                    cards::selection::TagOffer::TrashToAvoid(_) => {
                        crate::prevention::interrupt::tags(self) > 0
                            && self.piece(source).is_some_and(|p| {
                                self.active_condition(p) && !self.paid_source_disabled(p)
                            })
                    }
                    cards::selection::TagOffer::PayToAvoid(unit) => {
                        self.avoidable_for_credits(source, unit) > 0
                    }
                    _ => true,
                };
                if available {
                    self.ask(Runner, owner, source, effect)?;
                }
            }
            Effect::TagThenNet { tags, net } => self.tag_then_net(source, tags, net)?,
            Effect::Interrupt(rule) => crate::prevention::interrupt::offer(self, source, rule)?,
            Effect::RunInstruction(rule) => run::instructions::start(self, source, rule)?,
            Effect::ReplaceBreach(cards::selection::Instead::PayForTagAccess) => {
                if self
                    .run
                    .as_ref()
                    .is_some_and(|r| r.active.history.no_access)
                {
                    run::finish(self)?;
                } else {
                    self.ask(Runner, Runner, source, effect)?;
                }
            }
            Effect::OfferReplacement(_) | Effect::ChooseReplacement | Effect::ReplaceBreach(_) => {
                return Err("Missing breach replacement");
            }
            Effect::RevealAndTrashNamed(print) => inspect::trash_named(self, print)?,
            Effect::WaiveNextSteal(id) => {
                let card = crate::Source::from(self.piece(source).ok_or("Missing naming source")?);
                if let Some(run) = &mut self.run
                    && run.free_steals.iter().all(|&(named, _)| named != id)
                {
                    run.free_steals.push((id, card));
                }
            }
            Effect::StrengthenBreakers(n) => {
                if let Some(run) = &mut self.run {
                    for p in self
                        .rig
                        .iter()
                        .filter(|p| p.faceup && p.id.card().has_subtype("icebreaker"))
                    {
                        run.active.history.strengthen_event(p.uid, n)?;
                    }
                }
            }
            Effect::TrashInstalledIce(uid) => {
                if self
                    .servers
                    .iter()
                    .any(|s| s.ice.iter().any(|p| p.uid == uid))
                {
                    self.trash_by(owner, uid)?;
                }
            }
            Effect::TrashBrokenIce(uid) => {
                if self.run.as_ref().is_some_and(|r| r.ice == Some(uid))
                    && self.corp_targets().any(|p| p.uid == uid)
                {
                    self.trash_encountered_ice()?;
                }
            }
            Effect::PreventDamageUntilRunnerTurn => self.runner_state.prevent_damage = true,
            Effect::DerezNewIce => {
                let run = self.run.as_ref().ok_or("Missing run")?;
                let group = self
                    .corp_targets()
                    .filter(|p| p.rezzed && run.rezzed_ice.contains(&p.uid))
                    .map(|p| p.uid)
                    .collect();
                pile::derez(self, group)?;
            }
            // Previous saves already chose the copy and retained no X.
            // This is never a request to pay or select a second time.
            Effect::TrashChosen(uid) => {
                if self.corp_targets().any(|p| p.uid == uid) {
                    self.trash_by(owner, uid)?;
                }
            }
            Effect::RetrieveStored => {
                let cards: Vec<_> = self
                    .stored_cards(source)
                    .filter(|p| !p.faceup)
                    .map(|p| (p.uid, p.id.card().side))
                    .collect();
                for (uid, side) in cards {
                    self.collect_hidden(source, uid, side)?;
                }
            }
            Effect::HostRandomHq => {
                if !self.corp.hand.is_empty() {
                    let index = self.random(self.corp.hand.len());
                    let card = self.corp.hand.remove(index);
                    self.host_card(card, source, true)?;
                }
            }
            Effect::ReturnHeldHq(count) => pile::begin(
                self,
                source,
                cards::selection::RunnerPile::ReturnHostedHq {
                    host: source,
                    count,
                },
            )?,
            Effect::OptionalRandomHqAccess => self.ask(Runner, owner, source, effect)?,
            Effect::RequireRez(uid) => {
                if let Some(p) = self
                    .piece(uid)
                    .filter(|p| !p.faceup && self.installed().any(|t| t.uid == uid))
                {
                    if self.additional_rez_cost(uid) {
                        self.ask(Corp, owner, source, effect)?;
                    } else if let Some(n) = self.discounted_rez_cost(p, 0) {
                        self.require_rez_price(uid, n)?;
                    }
                }
            }
            Effect::OfferDerezLock(uid) => {
                if let Some(cost) = self.derez_lock_price(uid)
                    && cost <= crate::pay::ability(self, source)
                {
                    self.ask(Runner, owner, source, effect)?;
                }
            }
            Effect::RemoveFromRig => {
                if self.rig.iter().any(|p| p.uid == source) {
                    self.remove_from_game(source)?;
                }
            }
            Effect::DerezAndLock(uid) => {
                if self.installed().any(|p| p.uid == uid) {
                    self.runner_state.no_rez.push(uid);
                    if self.piece(uid).is_some_and(|p| p.rezzed) {
                        self.derez_by(owner, uid)?;
                    }
                }
            }
            Effect::DerezTarget(uid) => {
                if self.can_derez(uid) {
                    self.derez_by(owner, uid)?;
                }
            }
            Effect::Inspect(step) => inspect::begin(self, source, step)?,
            Effect::OfferOrderRd(_) => self.ask(Corp, owner, source, effect)?,
            Effect::RevealRd(count) => {
                if count > 0 && !self.corp.deck.is_empty() {
                    self.reveal_top_cards(Corp, Corp, count.into(), true);
                }
            }
            Effect::PredictExposure(_) => self.ask(Runner, owner, source, effect)?,
            Effect::OrderRd { side, count } => order::begin(self, source, side, count, true)?,
            Effect::SiftRd { count, step } => order::sift(self, source, count, step)?,
            Effect::TrashThenOrderStack(n) => order::inspect_stack(self, source, n)?,
            Effect::OrderStack(n) if owner == Runner => {
                let count = n.min(self.runner.deck.len() as u16);
                if count > 0 {
                    self.ask(Runner, Runner, source, Effect::OrderStack(count))?;
                }
            }
            Effect::OrderStack(_) => return Err("Missing inspected copies"),
            Effect::RevealAndTrashByCost(limit) => inspect::trash_up_to_cost(self, limit)?,
            Effect::EncounterCopy => run::encounter_copy(self, source)?,
            Effect::FirePrinted(row) => run::fire_printed(self, source, row)?,
            Effect::RevealMatchingStack(n) => {
                let deck = self.edit_deck(Runner);
                if !deck.is_empty() {
                    deck.rotate_left(1);
                }
                let cards = &deck[..deck.len().min(n as usize)];

                let count = cards
                    .iter()
                    .map(|p| {
                        cards
                            .iter()
                            .filter(|q| q.id.card().kind == p.id.card().kind)
                            .count()
                    })
                    .max()
                    .unwrap_or(0);
                self.reveal_top_cards(Runner, Runner, n.into(), true);
                if let Some(run) = &mut self.run {
                    run.matching_stack = count as u8;
                }
            }
            Effect::Aside(step) => run::aside::advance(self, source, step)?,
            Effect::RevealHq => self.reveal_hq(),
            Effect::ContinueApproach => run::continue_approach(self)?,
            Effect::RevealRandomHq => {
                if !self.corp.hand.is_empty() {
                    let index = self.random(self.corp.hand.len());
                    self.reveal_by_corp(self.corp.hand[index].id);
                }
            }
            Effect::TurnStrength(target, amount) => {
                if self.installed().any(|p| p.uid == target) {
                    if amount > 0 {
                        self.note_boost(target);
                    }
                    self.runner_state.turn_strength.push((target, amount));
                }
            }
            Effect::ExtraAccessPerBrokenIce => {
                if let Some(attack) = self.active_run() {
                    let breach = self.run.as_ref().ok_or("Missing run")?.breach_server();
                    let site = self.server(breach).ok_or("Missing breached server")?;
                    let n = site
                        .ice
                        .iter()
                        .filter(|p| attack.fully_broke(p.uid))
                        .count();
                    run::extra_access(self, n)?;
                }
            }
            Effect::CollectHostedAgenda => self.collect_held_agenda(source)?,
            Effect::OfferAgendaHost { target } => {
                if self.can_host_accessed_agenda(source, target) {
                    self.ask(Runner, Runner, source, effect)?;
                }
            }
            Effect::OfferArchiveHost { target } | Effect::OfferArchiveRemoval { target, .. } => {
                if self.before_archives_access(target).any(|uid| uid == source) {
                    self.ask(Runner, Runner, source, effect)?;
                }
            }
            Effect::TrashIfNoPower => {
                if self.rig.iter().any(|p| p.uid == source && p.power == 0) {
                    self.trash_by(Runner, source)?;
                }
            }
            Effect::RevealAndOfferBottom => {
                if !self.runner.deck.is_empty() {
                    self.reveal_top_cards(Runner, Runner, 1, true);
                    self.ask(Runner, Runner, source, effect)?;
                }
            }
            Effect::OfferBottomStack => {
                if !self.runner.deck.is_empty() {
                    self.look_at_top(Runner, Runner, 1, false);
                    self.ask(Runner, Runner, source, effect)?;
                }
            }
            Effect::InspectStackForTrash(n) => {
                let count = usize::from(n).min(self.runner.deck.len());
                self.look_at_top(Runner, Runner, count, true);
                pile::begin(
                    self,
                    source,
                    cards::selection::RunnerPile::TrashPrefix(count as u8),
                )?;
            }
            Effect::OrderPerCopy => {
                let id = self.piece(source).ok_or("Missing order source")?.id;
                let count = self
                    .rig
                    .iter()
                    .filter(|p| p.faceup && p.id == id)
                    .count()
                    .min(self.runner.deck.len());
                self.look_at_top(Runner, Runner, count, true);
                pile::begin(
                    self,
                    source,
                    cards::selection::RunnerPile::OrderPrefix {
                        count: count as u8,
                        bottom: false,
                    },
                )?;
            }
            Effect::RevealPrograms(n) => {
                let count = n.min(self.runner.deck.len().min(u8::MAX as usize) as u8);
                self.reveal_top_cards(Runner, Runner, count.into(), true);
                pile::begin(
                    self,
                    source,
                    cards::selection::RunnerPile::TakeProgram(count),
                )?;
            }
            Effect::DrawThenBottom(n) => {
                if self.runner_draw_limit() > 0 {
                    self.runner_state.bottom_after_draw = Some(source);
                    self.draw(Runner, n as usize)?;
                }
            }
            Effect::ChooseFiringOrder => return Err("Missing firing order prompt"),
            Effect::ClaimAndTrash => self.ask(Runner, Runner, source, effect)?,
            Effect::InstallRevealedTop(top) => {
                if runner::can_install_revealed_top(self, top) {
                    self.ask(Runner, Runner, source, effect)?;
                }
            }
            Effect::OfferTopToGrip(top) => {
                if self.runner.deck.first().is_some_and(|p| p.uid == top) {
                    self.ask(Runner, Runner, source, effect)?;
                }
            }
            Effect::RehostTrojan => self.ask(Runner, owner, source, effect)?,
            Effect::CancelEncounterAbility => {
                self.run
                    .as_mut()
                    .ok_or("Missing encounter")?
                    .encounter_prevented = true;
            }
            Effect::InstallStackFacedown(count) => {
                for _ in 0..count {
                    let Some(p) = self.runner.deck.first() else {
                        break;
                    };
                    self.install_facedown(p.uid)?;
                }
            }
            Effect::PreventEncounter(power) => {
                if self.run.as_ref().is_some_and(|r| !r.encounter_prevented)
                    && self
                        .piece(source)
                        .is_some_and(|p| power.plan(p.power).is_ok())
                {
                    self.ask(Runner, owner, source, effect)?;
                }
            }
            Effect::ClickToBypass | Effect::FollowUpRun | Effect::ChooseHost(_) => {
                return Err("No run choice pending");
            }
            Effect::DrawPerPower => {
                let n = self.piece(source).ok_or(missing)?.power;
                if n > 0 {
                    self.draw(owner, n as usize)?;
                }
            }
            Effect::ReturnInstalled(uid) => {
                if self.rig.iter().any(|p| p.uid == uid) {
                    self.return_to_hand(uid)?;
                }
            }
            Effect::TrashHand => self.trash_hand(owner)?,
            Effect::LoseClick => self.lose_clicks(owner, 1)?,
            Effect::Load(n) => self.add_hosted_credits(source, n)?,
            Effect::Store(n) => self.store_credits(source, n)?,
            Effect::Deposit(_) => self.ask(owner, owner, source, effect)?,
            Effect::Interest { minimum, amount } => {
                if self.piece(source).is_some_and(|p| p.credits >= minimum) {
                    self.add_hosted_credits(source, amount)?;
                }
            }
            Effect::Take(_) | Effect::TakeAll => {
                let p = self.piece_mut(source).ok_or(missing)?;
                let taken = if let Effect::Take(n) = effect {
                    n.min(p.credits)
                } else {
                    p.credits
                };
                let empty = p.credits == taken;
                let payout = self.collect_credits(owner, source, taken)?;
                // The last installment trashes the source even when
                // another instruction already removed all its credits.
                if empty {
                    self.during_event(payout, |g| g.trigger(source, Event::Emptied))?;
                }
            }
            Effect::ExtraAccessForHost { cost, .. } => {
                if self.can_spend_host(source, cost) {
                    self.ask(Runner, Runner, source, effect)?;
                }
            }
            Effect::CompanionUpkeep => self.ask(Runner, Runner, source, effect)?,
            Effect::TrashSelf => self.trash_by(owner, source)?,
            Effect::BottomBeforeDraw(_)
            | Effect::BottomBeforeSharedDraw(_)
            | Effect::OptionalDraw(_)
            | Effect::OptionalPower(_)
            | Effect::OptionalPurgeCredits
            | Effect::OptionalVirus(_) => self.ask(owner, owner, source, effect)?,
            Effect::RezFree => {
                if self.free_rez_targets().next().is_some() {
                    self.ask(Corp, owner, source, effect)?;
                }
            }
            Effect::OptionalRezIce | Effect::SelectRezIce(_) | Effect::RequireRezIce(_) => {
                if self.free_ice_targets().next().is_some() {
                    self.ask(Corp, owner, source, effect)?;
                }
            }
            Effect::AdvancePrevious(_) => {
                if self.eligible_previous().next().is_some() {
                    self.ask(owner, owner, source, effect)?;
                }
            }
            Effect::TrashAsCost(kind) => {
                if self.pay_targets(kind).next().is_none() {
                    return Err("Missing additional cost");
                }
                self.ask(Runner, owner, source, effect)?;
            }
            Effect::TrashProgramOrHardware => {
                if self.installed_hardware_or_programs().next().is_some() {
                    self.ask(Corp, owner, source, effect)?;
                }
            }
            Effect::Damage(kind, n) => self.damage_from(source, n.into(), kind)?,
            Effect::UnpreventableDamage(kind, n) => {
                self.unpreventable_damage(source, n.into(), kind)?
            }
            Effect::EncounterOffer => run::alternatives::ask(self, source)?,
            Effect::GrantIceRow { ice, strength } => {
                if self.active_run().is_some()
                    && self
                        .servers
                        .iter()
                        .flat_map(|s| &s.ice)
                        .any(|p| p.uid == ice)
                {
                    run::grant_from(self, source, ice, 1)?;
                    self.strengthen_ice_for_run(ice, strength, true);
                }
            }
            Effect::DamageCost(kind, n) => self.damage_cost(n.into(), kind)?,
            Effect::CyberneticDamage(kind, n) => {
                if !self.rig.iter().any(|p| {
                    p.faceup
                        && definition(p.id).is_some_and(|d| {
                            d.modifiers.contains(&cards::Modifier::ProtectCybernetics)
                        })
                }) {
                    self.damage_from(source, n.into(), kind)?;
                }
            }
            Effect::GainOrDraw { chooser, .. } => self.ask(chooser, owner, source, effect)?,
            Effect::Tag(n) => self.tag(n)?,
            Effect::UnpreventableTag(n) => self.unpreventable_tag(n)?,
            Effect::ShieldNextTags(n) => {
                let current = self
                    .runner_state
                    .tag_shield
                    .filter(|&(turn, _)| turn == self.serial)
                    .map_or(0, |(_, count)| count);
                self.runner_state.tag_shield = Some((self.serial, current.saturating_add(n)));
            }
            Effect::AvoidTags(n) => {
                let window =
                    crate::prevention::interrupt::tag_window_mut(self).ok_or("No incoming tags")?;
                // A previously earned interrupt still resolves if another
                // ability has already prevented some or all incoming tags.
                window.remaining = window.remaining.saturating_sub(n);
            }
            Effect::FinishTags => {
                // Older queued effects used the Runner identity for no callback.
                self.resume_tags((source != self.runner.identity.uid).then_some(source))?;
            }
            Effect::SacrificeSource => self.trash_as_cost(source)?,
            Effect::TrashSourceAsCost => match owner {
                Corp => self.trash_corp_cost(source)?,
                Runner => self.trash_for_ability(source)?,
            },
            Effect::DelayUntilTurnEnd => self.delay_effect(source, None)?,
            Effect::Trace(bid) => crate::trace::begin(self, source, bid)?,
            Effect::EncounterIce(uid) => crate::run::encounter_ice(self, uid)?,
            Effect::OfferResourceSearch(_) => self.ask(Runner, Runner, source, effect)?,
            Effect::Wager(bid) => self.ask(
                if bid.is_some() { Corp } else { Runner },
                Runner,
                source,
                effect,
            )?,
            Effect::Psi(bid) => crate::psi::offer(self, source, bid)?,
            Effect::RezPayment(_) => return Err("No pending rez"),
            Effect::TrashHosted => self.trash_hosted(source)?,
            Effect::DiscardExcessGrip => {
                if self.runner.hand.len() > self.hand_limit(Runner) {
                    self.ask(Runner, owner, source, effect)?;
                }
            }
            Effect::StackFromGrip(n) => {
                if n > 0 && !self.runner.hand.is_empty() {
                    self.ask(Runner, owner, source, effect)?;
                }
            }
            Effect::PreventRunnerDraw => self.runner_state.draw_blocked = true,
            Effect::PreventRuns => self.runner_state.runs_blocked = true,
            Effect::ExtraRunnerTurn => {
                self.runner_state.extra_turns = self
                    .runner_state
                    .extra_turns
                    .checked_add(1)
                    .ok_or("Too many extra turns")?;
            }
            Effect::DisablePrograms => {
                if let Some(run) = &mut self.run {
                    run.disabled_programs = true;
                }
            }
            Effect::PreventBreach => {
                if let Some(run) = &mut self.run {
                    run.prevent_breach = true;
                    run.active.history.no_access = true;
                }
            }
            Effect::RedirectOutside(site) => run::reroute::outside(self, site)?,
            Effect::OnceJackedOut => {
                if self
                    .run
                    .as_ref()
                    .is_some_and(|r| r.phase == run::Window::RunEnd)
                {
                    self.trigger(source, Event::AfterJackOut)?;
                }
            }
            Effect::TrashForRun {
                target,
                minimum,
                per_access,
            } => {
                if self.runner.hand.len() < usize::from(minimum) {
                    let count = self.runner.hand.len() as u8;
                    pile::run_after_trash(self, source, target, count, per_access)?;
                } else {
                    self.ask(Runner, Runner, source, effect)?;
                }
            }
            Effect::OfferExtraBreak(price) => {
                if self.extra_break(source, price).is_some() {
                    self.ask(Runner, Runner, source, effect)?;
                }
            }
            Effect::ApproachIce {
                target,
                offer_jack_out,
            } => {
                if run::reroute::repeat(self, target)? && offer_jack_out {
                    self.effects(owner, source, &[Effect::OfferJackOut { named: true }])?;
                }
            }
            Effect::OfferJackOut { named } => {
                if self.run.as_ref().is_some_and(|r| {
                    r.phase != run::Window::RunEnd
                        && r.can_afford_exit(self)
                        && (named || !r.no_jack_out)
                }) {
                    self.ask(Runner, owner, source, effect)?;
                }
            }
            Effect::InstallIce(origin) => run::install_ice(self, source, origin)?,
            Effect::MoveAndTrashIce | Effect::MoveIceOutermost => {
                run::reroute::offer_move(self, source, effect)?
            }
            Effect::DerezSelf => self.derez(source)?,
            Effect::GripRunCost(n) => {
                let run = self.run.as_mut().ok_or("Missing run")?;
                let (_, cost) = run.grip_fee.get_or_insert((source, 0));
                *cost = cost.checked_add(n).ok_or("Grip cost limit")?;
            }
            Effect::BreakerTax(n) => {
                if let Some(r) = &mut self.run {
                    r.breaker_tax = r.breaker_tax.saturating_add(n);
                }
            }
            Effect::ReduceGripUntilNextTurn(n) => {
                let penalty = &mut self.runner_state.next_turn_hand_penalty;
                *penalty = penalty
                    .checked_add(i16::from(n))
                    .ok_or("Grip penalty limit")?;
            }
            Effect::ReduceGripLimit(n) => {
                self.runner_state.hand_penalty = self
                    .runner_state
                    .hand_penalty
                    .checked_add(i16::from(n))
                    .ok_or("Grip penalty limit")?;
            }
            Effect::LoseClicks(side, n) => {
                self.lose_clicks(side, n)?;
            }
            Effect::BadPublicity(n) => {
                if n > 0 {
                    self.queue.push(Task::GainBadPublicity(n));
                    self.trigger_rezzed_roots(Event::BeforeBadPublicity)?;
                }
            }
            Effect::RemoveTags(count) => self.remove_tags_by(owner, count.into())?,
            Effect::RemoveAllTags => self.remove_tags_by(owner, self.runner.tags)?,
            Effect::LoseAllCredits => {
                self.lose_credits(owner, self.player(owner).credits);
            }
            Effect::TraceForPrevention | Effect::PreventBadPublicity => {
                let mut trace = false;
                if let Some(n) = self.queue.iter_mut().rev().find_map(|task| match task {
                    Task::GainBadPublicity(n) => Some(n),
                    _ => None,
                }) {
                    if effect == Effect::PreventBadPublicity {
                        *n = 0;
                    } else {
                        trace = *n > 0;
                    }
                }
                if trace {
                    crate::trace::begin(self, source, trace7_cards::trace::Bid::ABILITY)?;
                }
            }
            Effect::RemoveBadPublicity(n) => {
                let n = n.min(self.bad_pub);
                self.bad_pub -= n;
                if n > 0 {
                    self.record_occurrence(Occurrence::BadPublicity(-i16::from(n)));
                }
            }
            Effect::RecycleSelfFromArchives => {
                let origin = self.queue.origin();
                if let Some(Task::TrashDestination(pending)) = self.queue.last_mut() {
                    pending.redirect(source, origin)?;
                } else if self.corp.discard.iter().any(|p| p.uid == source) {
                    // A saved post-movement choice already entered Archives.
                    let piece = self.take(source)?;
                    self.return_for_shuffle(piece);
                    self.shuffle_batch(Corp, crate::ShuffleBatch::Discard(1));
                }
            }
            Effect::GainTogether {
                credits,
                cards,
                publicity,
            } => {
                // The stack preserves the credit receipt as the parent of
                // its reactions. Finish this instruction above them, even
                // if a before-draw or prevention prompt suspends resolution.
                self.card_gain(source, owner, credits)?;
                if cards > 0 {
                    self.draw(owner, usize::from(cards))?;
                }
                if publicity > 0 {
                    self.instruction(owner, source, Effect::BadPublicity(publicity), None)?;
                }
            }
            Effect::RevealRdTop | Effect::RevealRdTopToHq => {
                if let Some(card) = self.corp.deck.first() {
                    let top = card.id;
                    let reveal = self.reveal_from_rd(top);
                    for side in [Corp, Runner] {
                        self.observed
                            .inspected_rd(side, &[(Corp, top)], self.corp.deck.len());
                    }
                    if matches!(effect, Effect::RevealRdTopToHq) {
                        self.disclose();
                        let card = self.corp.deck.remove(0);
                        self.give_revealed_to_hand(card, Location::Deck, reveal);
                    }
                }
            }
            Effect::StartRun(spec) => {
                runner::choose_run(self, source, spec)?;
            }
            Effect::SearchIcebreaker => {
                runner::search_stack(self, runner::After::SearchBreaker(source))?
            }
            Effect::PayPerAdvancedIce(_)
            | Effect::EndUnlessPay { .. }
            | Effect::PayIfAbleOrEndRun(_)
            | Effect::LockAccess
            | Effect::AccessOnlySource
            | Effect::SkipAccessSource
            | Effect::StrengthenAttackedServer(_)
            | Effect::IcePick(_)
            | Effect::IceTrash(_)
            | Effect::SpendOr { .. }
            | Effect::PreventJackOut
            | Effect::PreventInstall
            | Effect::PreventRunSpending
            | Effect::LimitRunAccess(_)
            | Effect::ReduceBreach(_)
            | Effect::AtRunSuccess
            | Effect::OnNextEncounter { .. }
            | Effect::RunAssetTrashTax(_)
            | Effect::LoseClicksOrEnd(_)
            | Effect::PreventJackUntilEncounter
            | Effect::Bypass
            | Effect::ZeroEncounterStrength
            | Effect::BypassEncounter
            | Effect::PreventNextBreak
            | Effect::PayOr { .. }
            | Effect::EndUnlessTagged(_)
            | Effect::TakeTagOrEnd(_)
            | Effect::EndForCreditsAndTrash { .. } => run::effect(self, source, effect)?,
            Effect::AddVirus(n) => {
                // An out-of-play source may lend its instruction but cannot
                // receive counters (for example, ice fired from Archives).
                if self.installed().any(|p| p.uid == source) {
                    self.change_virus(source, i16::from(n))?;
                }
            }
            Effect::AddVirusToTarget { target, count } => {
                if self.rig.iter().any(|p| p.uid == target && p.faceup) {
                    self.change_virus(target, i16::from(count))?;
                }
            }
            Effect::AddAdvancement(n) => self.place_advancement(source, i16::from(n))?,
            Effect::ClearPower => {
                // A reset preserves a visible zero without charging a cost.
                let piece = self.piece_mut(source).ok_or("Missing power target")?;
                let removed = std::mem::take(&mut piece.power);
                piece.empty.power = true;
                if removed > 0 {
                    let card = Source::from(&*piece);
                    self.record_counter(card, CounterKind::Power, -removed, 0);
                }
            }
            Effect::AdvanceSubject(_) => return Err("Missing advancement subject"),
            Effect::ReturnFromScore { side, uid } => {
                if self.score_owner(uid) == Some(side) {
                    let piece = self.take_scored(side, uid)?;
                    let before = Source::from(&piece);
                    self.returned_card(piece, before, crate::Location::Scored, true, true);
                }
            }
            Effect::Runner(e) => runner::effect(self, source, e)?,
            Effect::Order(_) => return Err("Missing trigger order"),
            Effect::Resolve(event) => self.resolve_card_on(owner, source, event, subject, None)?,
            Effect::Corp(e) => corp_extra::apply(self, source, None, e)?,
        }
        Ok(())
    }

    pub(crate) fn respond(&mut self, a: Action) -> Result<()> {
        if a == Action::Answer(false) {
            self.remember_break_decline();
        }
        let a = match a {
            Action::CorpChoice(corp_extra::orders::Choice::SkipWindow { .. }) => {
                if self.decline_window().as_ref() != Some(&a) {
                    return Err("No matching reactions");
                }
                let Some(Task::Triggers { remaining, .. }) = self.queue.last_mut() else {
                    return Err("Missing reaction window");
                };
                remaining.clear();
                Action::Answer(false)
            }
            Action::Runner(runner::Choice::SkipEncounterCopies(source)) => {
                if self.joint_encounter_decline() != Some(source) {
                    return Err("No matching encounter copies");
                }
                self.queue.pop();
                Action::Answer(false)
            }
            action => action,
        };
        let p = self.prompt.take().ok_or("No decision")?;
        let dispatch = Dispatch::new(p.owner, p.source, p.event, p.sibling, p.effect, p.subject);
        self.dispatch(dispatch, |g| g.respond_to(p, a))
    }

    fn respond_to(&mut self, prompt: Prompt, a: Action) -> Result<()> {
        let Prompt {
            owner,
            source,
            effect,
            subject,
            resume,
            priority,
            event,
            event_reduction,
            ..
        } = prompt;
        let respondent = self.side;
        self.phase = resume;
        self.side = priority;
        // Count an accepted optional activation before the instruction can
        // remove its source or end the encounter. The same rule applies to
        // card callbacks, run instructions and prevention.
        // Grouped reductions resolve the actual hardware copy from the
        // same offer for both a yes answer and an explicit selection.
        if owner == Runner
            && respondent == Runner
            && a == Action::Answer(true)
            && !matches!(
                effect,
                Effect::Interrupt(cards::selection::Interrupt::TrashToReduce)
            )
        {
            self.used_hardware(source)?;
        }
        match (effect, a) {
            (
                Effect::AdvanceForCredits { target, reward, .. },
                Action::Runner(runner::Choice::Amount(n)),
            ) => {
                self.runner_state.no_access.push(target);
                self.place_advancement(target, n)?;
                self.card_gain(source, Runner, n * reward)?;
            }
            (
                Effect::KeepRemotes(limit),
                Action::CorpChoice(crate::corp_extra::orders::Choice::KeepRemote(name)),
            ) => self.keep_remote(&name, limit)?,
            (Effect::RezOrTrash(cost), Action::Answer(true)) => self.begin_rez(source, cost)?,
            (Effect::RezOrTrash(_), Action::Answer(false)) => {
                self.trash_installed(Some(Corp), source)?
            }
            (
                Effect::TrashForRun {
                    target,
                    minimum,
                    per_access,
                },
                Action::Runner(runner::Choice::Amount(n)),
            ) => {
                let count = u8::try_from(n).map_err(|_| "Invalid grip count")?;
                if count < minimum || usize::from(count) > self.runner.hand.len() {
                    return Err("Not enough cards in grip");
                }
                pile::run_after_trash(self, source, target, count, per_access)?;
            }
            (Effect::OfferExtraBreak(_), Action::Answer(false)) => {}
            (Effect::OfferExtraBreak(price), Action::Answer(true)) => {
                self.extra_break(source, price)
                    .ok_or("Break offer expired")?;
                crate::pay::ability_pay(self, source, price)?;
                run::select(self, source, trace7_cards::ice::BreakLimit::Fixed(1))?;
            }
            (Effect::OfferJackOut { .. }, Action::Answer(true)) => run::jack_out(self)?,
            (
                Effect::MoveAndTrashIce | Effect::MoveIceOutermost,
                Action::CorpChoice(corp_extra::orders::Choice::MoveTo(site)),
            ) => {
                run::reroute::move_ice(self, source, &site, effect == Effect::MoveAndTrashIce)?;
            }
            (Effect::EncounterOffer, Action::Encounter(run::Choice::Alternative(choice))) => {
                run::alternatives::apply(self, source, choice)?;
            }
            (Effect::DiscardExcessGrip, Action::Select(uid)) => {
                self.selected.push(uid);
                if self.selected.len()
                    < self
                        .runner
                        .hand
                        .len()
                        .saturating_sub(self.hand_limit(Runner))
                {
                    self.ask(Runner, owner, source, effect)?;
                } else {
                    self.discard_selected(Runner)?;
                }
            }
            (Effect::StackFromGrip(count), Action::Select(uid)) => {
                self.selected.push(uid);
                if self.selected.len() < usize::from(count).min(self.runner.hand.len()) {
                    self.ask(Runner, owner, source, effect)?;
                } else {
                    for uid in std::mem::take(&mut self.selected).into_iter().rev() {
                        self.place_hand_on_deck(uid)?;
                    }
                }
            }
            (Effect::RehostTrojan, Action::Select(uid)) => {
                self.spend_power(source, 1)?;
                self.ask(Runner, Runner, source, Effect::ChooseHost(uid))?;
            }
            (Effect::ChooseHost(trojan), Action::Select(uid)) => {
                self.rehost_on_ice(trojan, uid)?;
            }
            (Effect::OfferRunSubtype(_), Action::Answer(false)) => (),
            (Effect::OfferRunSubtype(ice), Action::Runner(runner::Choice::Subtype(name))) => {
                let name = name.as_ref();
                if !self.secondary_subtypes().contains(&name) {
                    return Err("Invalid subtype");
                }
                let serial = self.serial;
                self.piece_mut(source).ok_or("Missing subtype source")?.used = Some(serial);
                let run = self.run.as_mut().ok_or("Missing encounter")?;
                if !run
                    .run_types
                    .iter()
                    .any(|(uid, ty)| *uid == ice && ty == name)
                {
                    run.run_types.push((ice, name.to_owned()));
                }
            }
            (Effect::OfferBothDraw(None), Action::Answer(yes)) => {
                self.ask(
                    self.active.other(),
                    owner,
                    source,
                    Effect::OfferBothDraw(Some(yes)),
                )?;
            }
            (Effect::OfferBothDraw(Some(first)), Action::Answer(second)) => match (first, second) {
                (true, true) => self.draw_together(1)?,
                (true, false) => self.draw(self.active, 1)?,
                (false, true) => self.draw(self.active.other(), 1)?,
                (false, false) => (),
            },
            (Effect::PreventEncounter(power), Action::Answer(yes)) => {
                if yes {
                    let ice = self
                        .run
                        .as_ref()
                        .and_then(|run| run.ice)
                        .and_then(|uid| self.piece(uid))
                        .map(crate::Source::from)
                        .ok_or("Missing encounter ice")?;
                    let shield = self.piece(source).ok_or("Missing prevention source")?;
                    let plan = power.plan(shield.power)?;
                    let card = crate::Source::from(shield);
                    self.run
                        .as_mut()
                        .ok_or("Missing encounter")?
                        .encounter_prevented = true;
                    self.record_occurrence(crate::Occurrence::EncounterAbilityPrevented {
                        card,
                        ice,
                    });
                    self.pay_prevention(source, &plan, Action::Answer(yes))?;
                }
            }
            (Effect::OfferAgendaHost { target }, Action::Answer(yes)) => {
                if yes {
                    self.host_accessed_agenda(source, target)?;
                }
            }
            (
                Effect::OfferArchiveHost { target } | Effect::OfferArchiveRemoval { target, .. },
                Action::Answer(yes),
            ) => {
                if yes {
                    self.replace_archive(source, target)?;
                }
            }
            (Effect::OfferBottomStack | Effect::RevealAndOfferBottom, Action::Answer(yes)) => {
                if yes && !self.runner.deck.is_empty() {
                    self.edit_deck(crate::Side::Runner).rotate_left(1);
                    self.ordered_placement(Runner, Runner, true, None);
                }
            }
            (Effect::ClaimAndTrash, Action::Runner(runner::Choice::Amount(n)))
                if self
                    .piece(source)
                    .is_some_and(|p| (0..=p.credits).contains(&n)) =>
            {
                self.effects(owner, source, &[Effect::Take(n), Effect::TrashSelf])?;
            }
            (Effect::ClaimAndTrash, Action::Answer(false)) => {}
            (Effect::ChooseFiringOrder, Action::Encounter(run::Choice::Sub(i))) => {
                run::rank_subroutine(self, i)?
            }
            (Effect::InstallRevealedTop(uid), Action::Answer(yes)) => {
                if yes {
                    runner::install_revealed_top(self, uid)?;
                }
            }
            (Effect::OfferTopToGrip(top), Action::Answer(true)) => {
                pile::reveal_to_grip(self, top)?;
            }
            (Effect::OfferTopToGrip(_), Action::Answer(false)) => (),
            (Effect::ClickToBypass, Action::Answer(yes)) => self.answer_bypass(yes)?,
            (Effect::FollowUpRun, Action::Answer(yes)) => {
                if yes {
                    self.follow_up_run(source)?
                }
            }
            (Effect::RezPayment(cost), payment) => self.settle_rez(source, cost, payment)?,
            (Effect::ToGrip(rule), action) => grip::resolve(self, source, rule, action)?,
            (Effect::TrashProtectingIce(site), Action::Select(uid))
                if self
                    .servers
                    .get(site)
                    .is_some_and(|s| s.ice.iter().any(|p| p.uid == uid)) =>
            {
                self.trash_by(Corp, uid)?
            }
            (Effect::Forfeit(request), action) => {
                forfeit::resolve(self, owner, source, request, Some(action))?
            }
            (Effect::RunnerPile(rule), action) => pile::resolve(self, source, rule, action)?,
            (
                Effect::ChooseTags(cards::selection::TagOffer::TrashToAvoid(limit)),
                Action::Runner(runner::Choice::Amount(n)),
            ) => {
                let remaining = crate::prevention::interrupt::tag_window(self)
                    .ok_or("Missing pending tags")?
                    .remaining;
                if !(0..=i16::from(limit).min(trace7_cards::tag_amount(remaining))).contains(&n) {
                    return Err("Invalid tag count");
                }
                if n > 0 {
                    self.effects(
                        Runner,
                        source,
                        &[Effect::TrashSourceAsCost, Effect::AvoidTags(n as u16)],
                    )?;
                }
            }
            (
                Effect::ChooseTags(cards::selection::TagOffer::PayToAvoid(unit)),
                Action::Runner(runner::Choice::Amount(n)),
            ) => {
                if n < 0 || n > self.avoidable_for_credits(source, unit) {
                    return Err("Invalid tag count");
                }
                if n > 0 {
                    self.effects(Runner, source, &[Effect::AvoidTags(n as u16)])?;
                    crate::pay::ability_pay(self, source, n * unit)?;
                }
            }
            (Effect::ChooseTags(rule), Action::Runner(runner::Choice::Amount(n))) => {
                if rule == cards::selection::TagOffer::PayToRemove {
                    if n < 0 || n as u16 > self.runner.tags {
                        return Err("Invalid tag count");
                    }
                    crate::pay::ability_pay(self, source, n)?;
                }
                self.remove_tags_by(Runner, n.try_into().map_err(|_| "Invalid tag count")?)?;
            }
            (Effect::Inspect(step), action) => inspect::resume(self, source, step, action)?,
            (Effect::OptionalRandomHqAccess, Action::Answer(yes)) => {
                if yes && !self.corp.hand.is_empty() {
                    run::access_random_hq(self)?;
                }
            }
            (Effect::RequireRez(uid), Action::Answer(yes)) => {
                if yes && let Some(n) = self.piece(uid).and_then(|p| self.discounted_rez_cost(p, 0))
                {
                    self.begin_rez(uid, n)?;
                }
            }
            (Effect::OfferDerezLock(uid), Action::Answer(yes)) => {
                if yes {
                    let cost = self.derez_lock_price(uid).ok_or("No rezzed card")?;
                    // Credits and trash are one nested cost. Both are
                    // committed before any cost-paid reaction resolves.
                    self.queue_on_installation(source, uid, Effect::DerezAndLock)?;
                    let _ = self.begin_cost_group();
                    crate::pay::ability_pay(self, source, cost)?;
                    self.trash_as_cost(source)?;
                }
            }
            (Effect::OfferOrderRd(count), Action::Answer(yes)) => {
                if yes {
                    order::begin(self, source, Corp, count, false)?;
                }
            }
            (Effect::PredictExposure(reward), Action::Runner(runner::Choice::Type(kind)))
                if pile::PREDICTIONS.contains(&kind) =>
            {
                self.record_reminder(crate::Occurrence::PredictedType(kind));
                pile::begin(
                    self,
                    source,
                    cards::selection::RunnerPile::PredictExposure { kind, reward },
                )?;
            }
            (Effect::OfferRevealDraw { target, price }, Action::Answer(yes)) => {
                if yes && self.corp.hand.iter().any(|p| p.uid == target) {
                    self.effects(Runner, source, &[Effect::RevealInHq(target)])?;
                    crate::pay::ability_pay(self, source, price)?;
                }
            }
            (Effect::Predict(rule), action) => prediction::answer(self, source, rule, action)?,
            (Effect::OnPass { ice, offer }, action) => {
                run::at_pass::answer(self, source, ice, offer, action)?
            }
            (Effect::ChooseReplacement, Action::Select(uid)) => {
                run::replacement::installed::select(self, uid)?
            }
            (Effect::OfferReplacement(rule), action) => {
                run::replacement::installed::answer(self, source, rule, action)?
            }
            (Effect::Interrupt(rule), action) => {
                crate::prevention::interrupt::apply(self, source, rule, action)?
            }
            (Effect::RunInstruction(rule), action) => {
                run::instructions::apply(self, source, rule, action)?
            }
            (Effect::ReplaceBreach(rule), action) => {
                run::replacement::resume(self, source, rule, action)?
            }
            (Effect::SiftRd { count, step }, Action::Select(uid)) => {
                order::sift_select(self, source, count, step, uid)?
            }
            (Effect::OrderRd { side, count }, Action::Select(uid)) => {
                order::select(self, source, side, count, uid)?
            }
            (Effect::TrashThenOrderStack(n), Action::Select(uid)) => {
                order::trash_stack(self, source, n, uid)?
            }
            (Effect::OrderStack(n), Action::Select(uid)) => {
                order::order_stack(self, source, owner, n, uid)?
            }
            (Effect::Aside(step), action) => run::aside::respond(self, source, step, action)?,
            (Effect::OfferResourceSearch(None), Action::Answer(virtual_card)) => {
                use cards::selection::ResourceSubtype::*;
                let subtype = if virtual_card { Virtual } else { Connection };
                self.ask(
                    Runner,
                    Runner,
                    source,
                    Effect::OfferResourceSearch(Some(subtype)),
                )?;
            }
            (Effect::OfferResourceSearch(Some(subtype)), Action::Answer(search)) => {
                let reveal =
                    Effect::RunnerPile(cards::selection::RunnerPile::RevealSubtype(subtype));
                self.effects(Runner, source, &[reveal])?;
                if search {
                    let search = cards::selection::StackChoice::Resource(subtype);
                    self.effects(
                        Runner,
                        source,
                        &[Effect::Runner(cards::RunnerEffect::SearchStack(search))],
                    )?;
                }
            }
            (Effect::Wager(None), Action::Bid(n)) => {
                self.ask(Corp, Runner, source, Effect::Wager(Some(n)))?;
            }
            (Effect::Wager(Some(n)), Action::Answer(odd)) => {
                let won = self.reveal_wager(n, crate::WagerGuess::Parity { odd });
                // Only the amount is sealed. As with an exact guess, settle
                // the mandatory bill after reveal. A funding choice can pause
                // the queue, so the prize cannot pay for its own wager.
                if won {
                    let prize = n.checked_mul(2).ok_or("Credit limit")?;
                    self.effects(Runner, source, &[Effect::Gain(prize)])?;
                }
                crate::pay::ability_balance(self, source, n)?;
            }
            (Effect::Psi(bid), Action::Bid(n)) => {
                crate::psi::commit(self, source, bid, respondent, n, event)?
            }
            (Effect::Trace(bid), Action::Bid(n)) => {
                crate::trace::commit(self, source, bid, respondent, n)?
            }
            (Effect::ExtraAccessForHost { cost, count }, Action::Answer(true)) => {
                self.spend_host(source, cost, count)?;
            }
            (Effect::CompanionUpkeep, Action::Answer(yes)) => {
                if yes {
                    self.tag(1)?;
                } else {
                    self.trash_by(owner, source)?;
                }
            }
            (
                draw @ (Effect::BottomBeforeDraw(count) | Effect::BottomBeforeSharedDraw(count)),
                Action::Select(uid),
            ) => {
                let mut card = self.take(uid)?;
                self.rotate(&mut card);
                self.edit_deck(crate::Side::Runner).push(card);
                self.record_interruption(
                    source,
                    crate::Occurrence::DeckOrder {
                        side: Runner,
                        actor: Runner,
                        bottom: true,
                        public: None,
                    },
                );
                if matches!(draw, Effect::BottomBeforeSharedDraw(_)) {
                    self.shared_draw_into_hand(count.into())?;
                } else {
                    self.draw_into_hand(Runner, count.into())?;
                }
            }
            (Effect::OptionalDraw(n), Action::Answer(true)) => self.draw(owner, n.into())?,
            (Effect::OptionalPower(n), Action::Answer(true)) => self.add_power(source, n)?,
            (Effect::OptionalPurgeCredits, Action::Answer(true)) => {
                self.card_gain(source, owner, self.runner_state.purged_counters)?;
                self.trash_by(owner, source)?;
            }
            (Effect::OptionalVirus(n), Action::Answer(true)) => {
                self.instruction(owner, source, Effect::AddVirus(n), None)?
            }
            (Effect::OptionalRezIce, Action::Select(uid)) => self.rez_free(uid)?,
            (Effect::RezFree, Action::Select(uid)) if self.free_rez_targets().any(|u| u == uid) => {
                self.rez_free(uid)?
            }
            (Effect::SelectRezIce(limit) | Effect::RequireRezIce(limit), action) => {
                self.select_rez_ice(owner, source, limit, effect, action)?;
            }
            (Effect::AdvancePrevious(n), Action::Select(uid)) => {
                self.place_advancement(uid, i16::from(n))?
            }
            (Effect::TrashProgramOrHardware, Action::Select(uid)) => self.trash_by(Corp, uid)?,
            (Effect::TrashAsCost(_), Action::Select(uid)) => self.trash_as_cost(uid)?,
            (Effect::GainOrDraw { credits, cards, .. }, Action::Both(gain_first)) => {
                let mut pair = [Effect::Gain(credits), Effect::Draw(cards)];
                if !gain_first {
                    pair.reverse();
                }
                self.effects(owner, source, &pair)?;
            }
            (Effect::GainOrDraw { credits, cards, .. }, Action::Answer(gain)) => {
                if gain {
                    self.card_gain(source, owner, credits)?;
                } else {
                    self.draw(owner, cards.into())?;
                }
            }
            (Effect::Deposit(cap), Action::Deposit(n))
                if owner == respondent && (0..=cap).contains(&n) =>
            {
                self.deposit_from_pool(owner, source, n)?;
            }
            (Effect::Order(event), action) if owner == respondent => {
                self.select_trigger(event, action)?
            }
            (Effect::Order(_), _) => return Err("Invalid trigger order"),
            (Effect::Resolve(event), action) => {
                self.resolve_card_on(owner, source, event, subject, Some((respondent, action)))?
            }
            (
                Effect::Corp(cards::CorpEffect::Orders(cards::Orders::ChooseAmount)),
                Action::CorpChoice(corp_extra::orders::Choice::Amount(n)),
            ) => corp_extra::orders::commit_amount(self, source, n, event_reduction)?,
            (Effect::Corp(e), choice) => corp_extra::apply(self, source, Some(choice), e)?,
            (_, Action::Answer(false)) => {}
            _ => return Err("Invalid effect choice"),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
