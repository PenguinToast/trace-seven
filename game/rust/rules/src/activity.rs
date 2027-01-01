//! Ordered facts for one committed decision, including its automatic effects.
//! This is separate from trigger dispatch. A trigger may be declined or
//! prevented, whereas a journal entry describes something that happened.
use crate::{Game, Piece, PrintId, Side, Uid};
use serde::{Deserialize, Serialize};

pub use trace7_cards::behavior::Damage as DamageType;
mod knowledge;
mod location;
pub use location::Location;
#[cfg(test)]
mod resources;
mod settlement;
pub(crate) use settlement::OpenDebit;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScoreExit {
    Forfeit,
    Exchange,
    Move,
}
pub(crate) use crate::resolution::Scope;

/// The physical copy and its *then-current* handle. Neither an internal UID
/// nor this private print ID is safe to forward to a client.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub uid: Uid,
    pub print: PrintId,
    pub handle: u64,
}

/// The visible position of each copy before exchanging the ice. A hosted
/// piece takes the host of its destination, regardless of the old server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IcePosition {
    pub card: Source,
    pub server: String,
    pub host: Option<Source>,
}

impl From<&Piece> for Source {
    fn from(piece: &Piece) -> Self {
        Self {
            uid: piece.uid,
            print: piece.id,
            handle: piece.handle,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rule {
    Action,
    /// A basic installation can pause for hosts, memory and payment.
    /// These selections continue the original paid click.
    Install,
    Turn,
    MandatoryDraw,
    Mulligan,
    Access,
    Run,
    Discard,
    Setup,
    AccessTrash,
    /// The selected resource and its additional HQ cost belong to the
    /// basic action even when paying it spans several decisions.
    TrashResource {
        target: Source,
        hq: u16,
    },
    JackOut,
    /// The quoted basic action can be paid with multiple credit sources.
    RemoveTag {
        price: i16,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cause {
    Rule(Rule),
    /// A triggered or activated ability, independent of the print type.
    Card(Source),
    /// A public physical copy owns the instruction without activating
    /// another ability, as with a spent run source replacing a breach.
    CardOnly(Source),
    /// Freeze the same audience as the access itself. A later reveal (or
    /// return to R&D) cannot change who saw the instruction. Naming a print
    /// does not announce an activation or a physical card.
    Access {
        card: Source,
        public: bool,
    },
    Play(Source),
    Subroutine(Source),
    /// Identify a printed instruction without exposing a copy or an
    /// activation. Applies before a play cost is paid and to instructions
    /// retained after the source has left play.
    PrintOnly(Source),
    /// Expend announces a print from HQ. The cause remains public after
    /// trashing it, but the hand handle never belongs to that announcement.
    Expend(Source),
}

impl Cause {
    /// Even an authorized viewer may only cite the title in an attribution.
    pub fn print_only(self) -> bool {
        matches!(self, Self::PrintOnly(_) | Self::Expend(_))
    }

    pub fn source(self) -> Option<Source> {
        match self {
            Self::Rule(_) => None,
            Self::Card(card)
            | Self::CardOnly(card)
            | Self::Access { card, .. }
            | Self::Play(card)
            | Self::Subroutine(card)
            | Self::PrintOnly(card)
            | Self::Expend(card) => Some(card),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    /// Unique on the current line of play, including across saved prompts.
    pub invocation: u64,
    pub cause: Cause,
    /// The invocation began on a public installed or encountered copy.
    /// A later score, trash or move must not change the handle it can cite.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub public_slot: bool,
    /// Public identity side at resolution. A hidden pregame choice never
    /// participates in attribution, even when that choice is known to us.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub face: u8,
}

/// Capture the physical source when scheduling an instruction, before
/// activation costs or another reaction can move the copy.
pub(crate) struct Activation {
    pub(crate) cause: Cause,
    pub(crate) public_slot: bool,
}

impl JournalEntry {
    fn attribute_identity(&mut self, corp: &Piece, runner: &Piece) {
        if let Cause::Card(card) | Cause::CardOnly(card) = self.origin.cause
            && card.print.card().kind == crate::Kind::Identity
        {
            let identity = if card.print.card().side == Side::Corp {
                corp
            } else {
                runner
            };
            if card == Source::from(identity) {
                self.origin.face = identity.face;
            }
        }
    }
}

impl Game {
    pub(crate) fn activation(&self, cause: Cause) -> Activation {
        // A private effect can name a print to its owner without announcing
        // an ability on a hand slot. Preserve explicit plays, expend costs
        // and accesses, each of which has its own disclosure rules.
        let cause = match cause {
            Cause::Card(card)
                if self
                    .player(card.print.card().side)
                    .hand
                    .iter()
                    .any(|p| p.uid == card.uid && p.handle == card.handle) =>
            {
                Cause::PrintOnly(card)
            }
            _ => cause,
        };
        let public_slot = match cause {
            Cause::Card(card) | Cause::Subroutine(card) => self
                .installed()
                .chain(self.run.as_ref().and_then(|r| r.temporary_ice()))
                .any(|piece| {
                    piece.uid == card.uid
                        && piece.handle == card.handle
                        && (piece.faceup || piece.rezzed)
                }),
            _ => false,
        };
        Activation { cause, public_slot }
    }
}

/// Private per-game identifier. Its high bits distinguish committed revisions
/// even when a rewind reuses an earlier position and its unfinished effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EventId(u64);

impl EventId {
    /// Construct a known identifier when reconstructing journal fixtures.
    pub const fn from_raw(id: u64) -> Self {
        Self(id)
    }
}

/// A cause that can outlive the current batch of journal entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventRef {
    pub id: EventId,
    pub origin: Origin,
}

impl EventRef {
    pub(crate) fn receipts(self) -> impl Iterator<Item = Receipt> {
        [
            Receipt::Event(self.id),
            Receipt::Invocation(self.origin.invocation),
        ]
        .into_iter()
    }
}

/// Keys retained by a viewer when an instruction spans multiple decisions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Receipt {
    Event(EventId),
    Invocation(u64),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub id: EventId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<EventId>,
    pub origin: Origin,
    pub fact: Occurrence,
}

impl JournalEntry {
    /// The source, copy and triggering event must all agree. An agenda's
    /// excess-placement ability resolves separately from its initial balance.
    pub fn initializes_balance_on(&self, parent: &Self) -> bool {
        let Occurrence::Counter {
            card,
            kind,
            delta,
            purpose,
            ..
        } = self.fact
        else {
            return false;
        };
        let loaded = purpose == Some(CounterPurpose::Load);
        if self.parent != Some(parent.id)
            || delta <= 0
            || (kind == CounterKind::Credits && !loaded)
            || matches!(kind, CounterKind::Advancement | CounterKind::Virus)
        {
            return false;
        }
        match parent.fact {
            Occurrence::Scored { card: owner, .. }
            | Occurrence::AddedToScore { card: owner, .. } => {
                kind == CounterKind::Agenda && owner == card && loaded
            }
            Occurrence::Clicks { spent: true, .. } => {
                kind == CounterKind::Credits
                    && self.origin == parent.origin
                    && parent.origin.cause == Cause::Card(card)
            }
            Occurrence::RunStarted { .. } => {
                kind == CounterKind::Credits
                    && ((parent.origin.cause == Cause::Play(card) && self.origin == parent.origin)
                        || self.origin.cause == Cause::Card(card))
            }
            Occurrence::Installed { card: owner, .. } | Occurrence::Played { card: owner, .. } => {
                owner == card
            }
            Occurrence::Rezzed { card: owner, .. } => {
                owner == card && (kind != CounterKind::Power || loaded)
            }
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TagPurpose {
    EndRun,
    Rez,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CounterPurpose {
    /// An advance action. Its parent is the chosen account's debit.
    Advance,
    /// An initial balance and a later placement can share a parent.
    Load,
    /// Compound cost of a power counter and possibly zero stealth credits.
    PayWithStealth { credits: i16 },
    /// A draw can be prevented after the last counter has been spent.
    /// Keep each physical debit separate from the authorized total.
    Draw {
        requested: u8,
        cost: u8,
        remaining: u8,
    },
    /// Allowance bought at the current breach, even if fewer cards remain.
    Access {
        count: u8,
        server: trace7_cards::Central,
    },
    /// A reserve left play while its copy was still facedown. The movement
    /// itself can reveal the print without exposing the former bank handle.
    PrivateBalance,
    /// A public reserve left play. This is a balance change, never a payment.
    RetiredBalance,
    /// An effect placed advancements from the exact slot identified by
    /// the journal origin. Its slot is public. Only an installed source
    /// can have a private title. This does not announce an ability.
    Placement { public: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CounterKind {
    Advancement,
    Agenda,
    Credits,
    Power,
    Virus,
    BadPublicity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ForcedPrompt {
    Install {
        source: PrintId,
        expended: bool,
    },
    Target {
        source: PrintId,
        advancement: i16,
    },
    ExchangeHand,
    DisableProgram,
    Advance(u8),
    RecoverToHq,
    ReturnToHq,
    ReturnToGrip,
    ReturnCardToGrip,
    Trade(PrintId),
    TrashIce,
    RunnerInstall,
    BoardTarget(PrintId),
    OrderHand,
    ShuffleIntoStack,
    RecycleArchives(u8),
    TrashInstalled(u8),
    OrderRd(u8),
    ReturnToStack,
    ChooseIce,
    OtherRoot,
    IcePick(trace7_cards::ice::Pick),
    Attach(trace7_cards::condition::Host),
    HostOnResource,
    AdvanceLocal(PrintId),
    PlaceAnywhere {
        source: PrintId,
        count: u8,
    },
    Batch {
        source: PrintId,
        batch: trace7_cards::orders::Batch,
    },
    RunBoost(trace7_cards::selection::RunBoost),
    RecycleAside(u8),
    SwapScored(Option<PrintId>),
    Storage(PrintId, trace7_cards::selection::StorageStep),
    ProgramSearch(PrintId),
    ChooseUpgrade,
    Swap {
        source: PrintId,
        incoming: bool,
    },
    HostOnCorpScore,
    StoreFromHq,
}

/// The source pile and size are disclosed only for an explicit batch.
/// A zero-card batch announces the shuffle without naming a pile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShuffleBatch {
    Hand(usize),
    Discard(usize),
    Hosted(usize),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Occurrence {
    Mulligan(Side),
    NamedType(trace7_catalog::Kind),
    /// A public prediction is announced before the target is selected.
    PredictedType(crate::Kind),
    /// Number of additional resolutions, fixed after the first benefit.
    PlayRepeats(usize),
    NamedCard {
        side: Side,
        print: PrintId,
    },
    Draw {
        side: Side,
        /// Hand handles as dealt, before any draw replacement or trigger.
        cards: Vec<Source>,
    },
    /// Only the actor can read these. The opposing seat may learn a count
    /// when that is part of the instruction.
    Look {
        side: Side,
        deck: Side,
        ids: Vec<PrintId>,
        public_count: bool,
        /// The acting seat was explicitly shown this prefix. Does not
        /// entitle anyone else to see the prints.
        #[serde(default, skip_serializing_if = "crate::is_default")]
        revealed: bool,
    },
    /// A copy identified during this breach was installed before HQ
    /// visibility expired. The title survives, but no hand handle does.
    KnownHqInstall(PrintId),
    /// A selection from an inspected R&D prefix discloses the position
    /// before any install replacements, draws, or shuffles.
    RdInstallDepth(usize),
    RdTrashDepth(usize),
    /// A private look at a hand, in order, prior to resolving a selection.
    /// No card handle or deck-prefix knowledge is granted.
    InspectHand {
        side: Side,
        owner: Side,
        ids: Vec<PrintId>,
    },
    /// A public declaration of a card type before an ice effect resolves.
    TypeChosen(crate::Kind),
    /// A public declaration on the encountered ice lasts until that encounter ends.
    EncounterSubtype {
        ice: Source,
        subtype: String,
    },
    /// These restrictions have no payment event of their own. Record each
    /// declaration at resolution, including what was public at that moment.
    IceMarked {
        source: Source,
        target: Source,
        server: String,
        /// One-based ordinal on the host, or in the protection row.
        position: usize,
        /// The host's root ordinal at announcement. Never infer it from
        /// the board after intervening moves or reveals.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        host: Option<usize>,
        public: bool,
    },
    BreaksPrevented {
        target: Source,
        public: bool,
    },
    PrintedBreakLimit {
        count: u8,
    },
    PrintedBreaksProtected,
    IceStrengthThisRun {
        ice: Source,
        amount: i16,
        extra_row: bool,
    },
    /// Public cards moved off the deck, either one at a time for
    /// installation or in one batch for a subsequent access decision.
    SetAside {
        side: Side,
        ids: Vec<PrintId>,
        batch: bool,
    },
    /// The revealing side is not necessarily the owner of the cards.
    Reveal {
        side: Side,
        ids: Vec<PrintId>,
        from: Option<Location>,
        by_source: bool,
    },
    Credits(Transaction),
    /// The parent is the initiating debit, not another payment made by
    /// a reaction to spending. Keep each physical charging copy and its
    /// face at the instant of the quote, before any such reaction.
    RunToll {
        sources: Vec<(Source, u8)>,
    },
    /// Public surcharges on the parent steal debit. The accessed agenda
    /// and its visibility belong only to that debit, including when the
    /// agenda itself also has a printed price.
    StealFees {
        printed: bool,
        sources: Vec<Source>,
    },
    /// A private refusal grants no public information about the selected server.
    RunRefused {
        server: String,
        credits: i16,
        clicks: u8,
        unaffordable: bool,
        sources: Vec<(Source, u8)>,
    },
    /// Public price for a steal or trash. The sampled hand cards stay private.
    GripCost {
        count: u8,
        sources: Vec<Source>,
    },
    NextClicks {
        side: Side,
        amount: i16,
    },
    Tags {
        by: Side,
        delta: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        purpose: Option<TagPurpose>,
    },
    BadPublicity(i16),
    DamagePrevented(crate::prevention::Receipt),
    /// Only a public stop source may be identified to either seat.
    RunEndPrevented {
        card: Source,
        against: Option<PrintId>,
    },
    Damage {
        kind: DamageType,
        amount: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        formula: Option<crate::cards::behavior::DamageFormula>,
        lethal: bool,
        /// A source that left play to pay its cost has no installed slot.
        installed_source: bool,
        /// Public losses in sampled order. Only the Runner knows the old grip handles.
        lost: Vec<Source>,
    },
    Trash {
        card: Source,
        from: Location,
        /// A game rule can remove a card without either player trashing it.
        /// Ownership is always available on the printed card.
        by: Option<Side>,
        /// Visibility on arrival, before any subsequent Archives reveal.
        faceup: bool,
        #[serde(default, skip_serializing_if = "crate::is_default")]
        prevented_draw: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        payment: Option<crate::terms::CardPayment>,
        /// The trash moved this installation straight into its owner's deck.
        /// The subsequent shuffle has no public discard-pile origin.
        #[serde(default, skip_serializing_if = "crate::is_default")]
        into_deck: bool,
    },
    /// The authorized opening supplies this title, never a choice label.
    PuzzleTitle {
        title: String,
        community: bool,
    },
    Turn {
        side: Side,
        turn: u32,
    },
    HandLimit(i16),
    Discard {
        side: Side,
        count: usize,
    },
    RunStarted {
        server: String,
        /// Temporary credits granted at initiation, before card effects.
        bad_publicity: u8,
    },
    /// Freeze both positions before a forced encounter can resume or
    /// pass reactions change the ice protecting either server.
    Redirected {
        from: String,
        from_ice_ahead: usize,
        server: String,
        ice_ahead: usize,
        outside: bool,
    },
    Bypassed {
        ice: Source,
        public: bool,
        #[serde(default, skip_serializing_if = "crate::is_default")]
        payment: Option<crate::run::BypassCharge>,
    },
    Encountered {
        ice: Source,
        /// Ordinary movement through a server is distinct from a card
        /// forcing an encounter, even within a run created by a card.
        forced: bool,
    },
    SuccessfulRun(String),
    BreachReplaced {
        server: String,
        target: Option<trace7_cards::Central>,
        power: u8,
    },
    /// The unused run-only balance clears when the run-end window opens,
    /// after any first-failure interruptions. Its parent owns the receipt.
    RunCreditsExpired(i16),
    RunEnded {
        successful: bool,
        // A breach that did not count as a success can still end normally.
        // A vanished server is recorded as a rule stop, even though it
        // does not trigger unsuccessful-run abilities.
        stopped: Option<(String, crate::run::RunStop)>,
        #[serde(default, skip_serializing_if = "crate::is_default")]
        ice_ahead: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        via: Option<Source>,
    },
    /// Capture the audience and breach step before an access reaction can
    /// move this copy, reveal it, or replace the current access altogether.
    Accessed {
        card: Source,
        /// Captured before movement, independent of the accessed server.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        origin: Option<crate::observation::AccessOrigin>,
        #[serde(default, skip_serializing_if = "crate::is_default")]
        bottom: bool,
        /// An instruction selected this card directly, outside a breach.
        #[serde(default, skip_serializing_if = "crate::is_default")]
        direct: bool,
        from: String,
        index: usize,
        total: Option<usize>,
        public: bool,
    },
    /// Legacy checkpoints used one entry for the whole Archives tail.
    /// New breaches record each physical access and group only for display.
    RemainingArchives {
        cards: Vec<Source>,
        index: usize,
    },
    AccessEnded,
    StealDeclined {
        id: PrintId,
        restrictions: Vec<crate::run::Restriction>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        unpaid: Vec<crate::run::UnpaidStealCost>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<Location>,
    },
    ForcedChoice {
        side: Side,
        id: PrintId,
        prompt: ForcedPrompt,
    },
    ExtraAccess(usize),
    StandaloneBreach(trace7_cards::Central),
    RunSuccessSuppressed(String),
    /// Earlier journals referenced the most recent public batch in state.
    ArchivesRevealed,
    /// Both prints and the new attachment are public at this instant.
    HostedFaceup {
        card: Source,
        host: Source,
    },
    /// Publish the attachment on a visible host. Only the owner may
    /// associate the new card back with its previous handle in hand.
    HostedFacedown {
        card: Source,
        host: Source,
        hand: Option<Source>,
    },
    /// A faceup program changing hosts is still the same installation.
    /// Even the Corp transcript describes unrezzed ice by site alone.
    Rehosted {
        card: Source,
        host: Source,
        hidden_server: Option<String>,
    },
    RootMoved {
        card: Source,
        server: String,
        /// Older frames did not distinguish a public move from a swap.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        public: Option<bool>,
    },
    IceMoved {
        card: Source,
        server: String,
        outermost: bool,
        public: bool,
    },
    Counter {
        card: Source,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        purpose: Option<CounterPurpose>,
        kind: CounterKind,
        delta: i16,
        remaining: i16,
    },
    Scored {
        card: Source,
        from: Location,
        side: Side,
        points: i16,
    },
    /// A direct addition, distinct from scoring or stealing an agenda.
    AddedToScore {
        card: Source,
        side: Side,
        points: i16,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<Location>,
    },
    Removed {
        card: Source,
        from: Location,
        public: bool,
        reason: crate::cards::Removal,
    },
    ScoreLeft {
        card: Source,
        reason: ScoreExit,
        side: Side,
        points: i16,
    },
    Rezzed {
        card: Source,
        paid: i16,
    },
    /// Compare committed X with the ice after all costs have resolved.
    /// The payment is the parent counter debit unless X was zero or the
    /// activation predates separate counter receipts.
    PowerCheck {
        target: Source,
        spent: i16,
        met: bool,
    },
    Derezzed {
        card: Source,
        by: Side,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lock: Option<Source>,
    },
    Installed {
        /// A rez may follow without a decision. Freeze visibility before it.
        public: bool,
        /// Destination at installation, before any install-triggered movement.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        server: Option<String>,
        card: Source,
        from: Location,
        /// An old hand handle can only be linked in its owner's history.
        hand: Option<Source>,
        host: Option<Source>,
        /// Only a basic install spends its own clicks. The choice of host
        /// or replacement can have intervened since those clicks were paid.
        #[serde(default, skip_serializing_if = "crate::is_default")]
        click_cost: u8,
        /// The previous board slot and whether the ability disclosed HQ.
        /// A swap permitting Archives must conceal even the destination.
        swap: Option<(Source, bool)>,
    },
    /// Replacing an identity creates a new public copy. It is not an install.
    IdentityChanged(Source),
    IdentityFace {
        identity: Source,
        face: u8,
    },
    /// Only deliberate placements announce the destination. A revealed
    /// candidate is not proof of which card was eventually chosen.
    DeckOrder {
        side: Side,
        actor: Side,
        bottom: bool,
        public: Option<PrintId>,
    },
    Played {
        card: Source,
        from: Location,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        grant: Option<Origin>,
        #[serde(default, skip_serializing_if = "crate::is_default")]
        click_cost: u8,
    },
    Broken {
        source: Source,
        ice: Source,
        indices: Vec<usize>,
        /// Positions describe the resolution. Only encounter identities
        /// can relate them to a request made before a grant changed.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        rows: Vec<crate::run::RowId>,
        live: usize,
        full: bool,
        #[serde(default, skip_serializing_if = "crate::is_default")]
        clicks: u8,
        #[serde(default, skip_serializing_if = "crate::is_default")]
        paid: u16,
    },
    Fired {
        index: usize,
        copied: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        replaced_by: Option<Source>,
    },
    /// The Corp can identify the losses. Only counts and a public source
    /// are safe to release to the Runner.
    Sabotage {
        source: Option<PrintId>,
        hq: usize,
        cards: Vec<PrintId>,
    },
    Trace(crate::trace::Resolution),
    Psi(crate::psi::Resolution),
    /// Capture the owner-visible handle before the discard pile rotates it.
    DiscardedFromHand(Source),
    /// Only the owner may link a newly rotated hand handle to this move.
    ToHand {
        card: Source,
        from: Location,
        /// A faceup discard was already public, even without a new reveal.
        public: bool,
        revealed: bool,
    },
    /// Public pre-move copy for a card leaving play. A new private handle
    /// exists only for a return to hand, never for a return to deck.
    Returned {
        card: Source,
        #[serde(default = "Location::unknown")]
        from: Location,
        hand: Option<Source>,
        public: bool,
        /// A swap or batch shuffle owns the caption for silent returns.
        reported: bool,
    },
    /// A hand placement outside a shuffle. The old hand handle is private.
    HandToDeck(Source),
    DiscardToDeck(Side),
    Shuffled {
        side: Side,
        batch: Option<ShuffleBatch>,
    },
    /// A purge is a single public board action, even on an empty board.
    /// Capture each physical holder before any purge reactions can move it.
    Purged {
        removed: Vec<(Source, i16)>,
        click_cost: u8,
    },
    BottomDrawPending {
        side: Side,
    },
    AssignedServer(String),
    IceSwap {
        side: Side,
        from: Box<[IcePosition; 2]>,
    },
    SelectedServer {
        server: String,
        focus: bool,
    },
    /// Cleanup follows a play, sometimes several answers after announcement.
    Resolved {
        card: Source,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        removal: Option<crate::cards::Removal>,
        /// Delayed cleanup can share a caption with this play's own effect.
        /// Its causal parent remains the original play announcement.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<EventId>,
    },
    Boost {
        source: Source,
        ice: Source,
        from: i16,
        to: i16,
        matched: Option<i16>,
    },
    /// Gains, losses and paid activations have an independent disclosure.
    /// A basic action instead shares the announcement of its result.
    Clicks {
        side: Side,
        amount: i16,
        spent: bool,
    },
    /// The same physical card became a different public print.
    Flipped(Source),
    /// Public price, without the identity of the facedown copy.
    HostedCopyPaid,
    MarkIdentified(String),
    /// One placement transfers counters. Its donor need not be the active ability.
    AdvancementMoved {
        from: Source,
        to: Source,
        amount: i16,
        remaining: i16,
        /// Installed slots are known. Their prints can have different
        /// audiences, even when a triggered rez follows this transfer.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from_public: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to_public: Option<bool>,
    },
    /// Public only after the opponent commits to a guess. Unlike a Psi
    /// contest the opponent pays nothing and no Psi reactions are fired.
    Wager {
        bid: i16,
        guess: WagerGuess,
    },
    /// An encounter ability was prevented before any subroutines fired.
    EncounterAbilityPrevented {
        card: Source,
        ice: Source,
    },
    /// One exchange with two public slots. It does not announce either
    /// card, including when a previously hidden card is rezzed later.
    RootSwap {
        from: Box<[(Source, String); 2]>,
    },
    /// A second breach or turn change can replace the state's latest
    /// batch before this decision's journal reaches a viewer.
    ArchivesFlipped(Vec<(PrintId, u64)>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WagerGuess {
    Parity { odd: bool },
    Exact(i16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pool {
    Credits,
    Run,
    /// A cost paid directly from a specific card.
    Hosted {
        card: Source,
        remaining: i16,
    },
    /// Transfer from this card to the player's credit pool.
    Payout {
        card: Source,
        remaining: i16,
    },
}

/// A payment can outlive its prompt, or be the only fact on this step.
/// Its public caption and owner depend on what the player actually bought.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaymentReason {
    /// Credit portion of a click ability's compound activation cost.
    Activation,
    /// Explicit physical target, including rezzes granted by operations.
    Rez(Source),
    Trace,
    Psi,
    /// The access audience at payment survives movement, handle
    /// rotation, and interruptions caused by the selected funding.
    Steal {
        card: Source,
        public: bool,
    },
    Trash {
        card: Source,
        public: bool,
    },
    AvoidTag,
    AvoidDamage {
        kind: DamageType,
        amount: u8,
        clicks: u8,
    },
    /// Additional account in one authorized payment. References the first
    /// debit, without changing the causal parent of either account.
    FundingShare(EventId),
    RunToll,
    /// Printed strength paid for by an activation. The amount does not
    /// depend on whether there is currently an ice to match.
    Pump(i16),
    Break,
    /// The paid protection applies to subroutines of this encounter only.
    /// A hidden ice must not become public when the receipt is rendered.
    PreventSubroutineEnd {
        ice: Option<Source>,
    },
    /// Its exact result cites this debit, including every funding share.
    Bypass,
    /// Debit combined with the named counter payment, even across a choice.
    PowerAndStealth(Uid),
    /// The physical copy being bought. A Corp install rotates its public
    /// handle and a Runner payment may be interrupted before placement.
    Install(Uid),
    /// Paid on approach, independently of any fee for declaring the run.
    ApproachToll(Source),
    /// A payout after an activation. Do not net it against the debit.
    Refund,
    /// An independent payment with the current instruction as its cause.
    Cost,
    /// The physical source whose ability was purchased. Stealth identifies
    /// a restricted cost, irrespective of which banks the player selected.
    Ability {
        source: Uid,
        stealth: bool,
    },
    /// Captured before moving the card. An extra cost may interrupt the
    /// announcement, in which case this identity remains private.
    Play(Source),
    /// The installed target, even if it leaves play during a reaction.
    Advance(Source),
    RemoveTag,
    /// The protected card was public when the Runner paid to save it.
    Save(Source),
    /// The purchased benefit remains tied to the central named when the
    /// payment was made, even if a later replacement changes the breach.
    ExtraAccess {
        server: trace7_cards::Central,
        count: u8,
        stealth: bool,
    },
    ThreatBonus(trace7_cards::orders::Bonus),
    GiveTags(u8),
}

impl PaymentReason {
    /// A standalone price owns a single payment receipt. Further accounts
    /// point to its first debit instead of each announcing the full cost.
    pub fn standalone(self) -> bool {
        use PaymentReason::*;
        match self {
            Cost
            | Ability { .. }
            | Steal { .. }
            | Trash { .. }
            | Save(_)
            | ExtraAccess { .. }
            | ThreatBonus(_)
            | GiveTags(_)
            | AvoidTag
            | AvoidDamage { .. }
            | RunToll
            | Pump(_)
            | PreventSubroutineEnd { .. }
            | ApproachToll(_) => true,
            Activation | Rez(_) | Trace | Psi | FundingShare(_) | Break | Bypass
            | PowerAndStealth(_) | Install(_) | Refund | Play(_) | Advance(_) | RemoveTag => false,
        }
    }

    /// These choices pay before their result. A decision may intervene
    /// without creating a separate payment event or log line.
    pub fn included(self) -> bool {
        matches!(
            self,
            Self::Trace
                | Self::Psi
                | Self::Break
                | Self::Bypass
                | Self::Install(_)
                | Self::PowerAndStealth(_)
        )
    }
}

/// A single mutation and its funding source. Only the engine journal holds
/// the physical bank identity. Receipt projection applies visibility rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transaction {
    pub side: Side,
    pub pool: Pool,
    pub delta: i16,
    /// Forced losses do not pay costs or satisfy "spent credits" triggers.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub loss: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<PaymentReason>,
}

impl Transaction {
    pub fn is_payment(&self) -> bool {
        self.delta < 0 && !self.loss
    }
}

/// One actual click mutation. These include costs whose parent invocation
/// already has a transcript entry, so they never consume a caption ordinal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClickChange {
    pub side: Side,
    pub before: u8,
    pub amount: i16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
}

/// Public sources of a stat or price change. Capture the actual activation while
/// resolving it. Two copies of a program may both affect the same ice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModifierChange {
    /// Explicit financial ownership, separate from the result's causal parent.
    Settlement { debit: EventId, result: EventId },
    /// Public contributions to the HQ requirement. Selected copies are
    /// private and recorded separately at the time they leave the hand.
    TrashFromHand {
        receipt: EventId,
        source: Source,
        count: u16,
    },
    /// This public receipt can be issued only once the paying card rezzes.
    AdditionalRez {
        receipt: EventId,
        base: i16,
        paid: i16,
        cost: AdditionalRez,
    },
    /// A contribution to the actual charge. Never reconstruct the
    /// discount later from the post-resolution zones or credit pools.
    Price {
        receipt: EventId,
        /// A grant made by an install rule may have no separate source card.
        source: Option<Source>,
        base: i16,
        paid: i16,
        amount: i16,
    },
    Weaken {
        target: Source,
        origin: Origin,
        amount: i16,
    },
    AddType {
        target: Source,
        source: Source,
        origin: Option<Origin>,
        receipt: Option<EventId>,
    },
}

/// Public non-credit rez payments. Secret discards have no public label.
/// Record each explicitly revealed card in a multi-card payment separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AdditionalRez {
    /// A forfeited agenda can replace part of the printed charge. Its
    /// credit contribution is separate from an ordinary required forfeit.
    ForfeitDiscount {
        agenda: PrintId,
        amount: i16,
    },
    Derez(PrintId),
    Forfeit(PrintId),
    Trash(PrintId),
    RevealTrash(PrintId),
    BadPublicity,
    RemoveTag,
}

/// Membership in a selected break, independent of who paid or when
/// the rows resolved. Both identifiers name real ability invocations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BreakActivation {
    pub request: u64,
    pub activation: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Activity {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub break_activations: Vec<BreakActivation>,
    pub events: Vec<JournalEntry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub clicks: Vec<ClickChange>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<ModifierChange>,
}

impl Activity {
    pub const EMPTY: Self = Self {
        break_activations: Vec::new(),
        events: Vec::new(),
        clicks: Vec::new(),
        modifiers: Vec::new(),
    };

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
            && self.clicks.is_empty()
            && self.modifiers.is_empty()
            && self.break_activations.is_empty()
    }

    pub fn transactions(&self) -> impl Iterator<Item = &Transaction> {
        self.events.iter().filter_map(|entry| match &entry.fact {
            Occurrence::Credits(t) => Some(t),
            _ => None,
        })
    }
}

impl Occurrence {
    /// These outcomes belong to the initiating run. Explicit stops belong
    /// to the instruction or jack-out decision which ended it.
    pub fn outcome_of_run(&self) -> bool {
        matches!(
            self,
            Self::SuccessfulRun(_)
                | Self::RunEnded {
                    stopped: None | Some((_, crate::run::RunStop::Rule)),
                    ..
                }
        )
    }
}

impl Game {
    /// A card authorized an installation or rez at a reduced price.
    /// Clip the grant at the amount actually waived and keep it with
    /// this specific occurrence, including when no credits were paid.
    pub(crate) fn record_grant(&mut self, owner: Option<EventRef>, base: i16, paid: i16) {
        self.record_discount(owner, base, paid, 0, &[]);
    }

    /// The card's own reduction applies before any discount granted by
    /// another card. Both belong to this install, rez or play receipt.
    pub(crate) fn record_discount(
        &mut self,
        owner: Option<EventRef>,
        base: i16,
        paid: i16,
        intrinsic: i16,
        discounts: &[(Source, i16)],
    ) {
        // Older checkpoints store unclipped grants. New charges store
        // the applied amounts, with taxes as negative reductions. Keep
        // offsetting parts even when the final price equals the base.
        let taxes: i32 = discounts.iter().map(|(_, n)| -i32::from((*n).min(0))).sum();
        let mut remaining = i32::from(base) + taxes - i32::from(paid);
        if remaining < 0 || (remaining == 0 && taxes == 0) {
            return;
        }
        let Some(activity) = &mut self.activity else {
            return;
        };
        let Some(owner) = owner else {
            return;
        };
        let Ok(index) = activity.events.binary_search_by_key(&owner.id, |e| e.id) else {
            return;
        };
        let entry = &activity.events[index];
        let target = match entry.fact {
            Occurrence::Installed { card, .. }
            | Occurrence::Rezzed { card, .. }
            | Occurrence::Played { card, .. } => card,
            _ => return,
        };
        for (source, amount) in
            std::iter::once((target, intrinsic)).chain(discounts.iter().copied())
        {
            let reduction = i32::from(amount).min(remaining) as i16;
            if reduction == 0 {
                continue;
            }
            activity.modifiers.push(ModifierChange::Price {
                receipt: entry.id,
                base,
                paid,
                source: Some(source),
                amount: -reduction,
            });
            remaining -= i32::from(reduction.max(0));
        }
        if remaining == 0 {
            return;
        }
        let source = entry.origin.cause.source().filter(|c| c.uid != target.uid);
        if source.is_none() && !matches!(entry.origin.cause, Cause::Rule(Rule::Install)) {
            return;
        }
        activity.modifiers.push(ModifierChange::Price {
            receipt: entry.id,
            base,
            paid,
            source,
            amount: -(remaining as i16),
        });
    }

    pub fn journal_handle(&self, source: Source) -> String {
        self.public_handle(source.handle)
    }

    pub fn journal_action(&self, invocation: u64) -> String {
        self.journal_token(b"journal/invocation", invocation)
    }

    pub fn row_handle(&self, id: crate::run::RowId) -> String {
        self.journal_token(b"journal/subroutine", id.0)
    }

    pub fn journal_event(&self, id: EventId) -> String {
        self.journal_token(b"journal/event", id.0)
    }

    /// The debit identifies the change even if its caption belongs to
    /// another event. One payout can both drain a bank and credit the pool.
    /// Separate domains keep those legs distinct without disclosing the
    /// journal cursor or linking a visible change to a private event.
    pub fn journal_transaction(&self, id: EventId, kind: &str) -> String {
        self.journal_token(format!("journal/transaction/{kind}").as_bytes(), id.0)
    }

    fn journal_token(&self, domain: &[u8], number: u64) -> String {
        let key = self.handles.domain_key(domain);
        let mut out = [0; trace7_entropy::HANDLE];
        trace7_entropy::handles(&key, number, &mut out);
        String::from_utf8(out.to_vec()).expect("base64 identifier")
    }

    pub(crate) fn start_rule(&mut self, rule: Rule) {
        if self.activity.is_some() {
            self.queue.start_rule(rule);
        }
    }

    pub(crate) fn start_rule_from(&mut self, rule: Rule, parent: Option<EventRef>) {
        if self.activity.is_some() {
            self.queue
                .start_child(self.activation(Cause::Rule(rule)), parent);
        }
    }

    /// Only these references can cross a decision boundary. Viewers map
    /// them to their own caption and event positions outside the rules.
    pub fn pending_receipts(&self) -> impl Iterator<Item = Receipt> + '_ {
        self.queue
            .pending_receipts()
            .chain(self.cascade_receipts())
            .chain(self.pending_trigger_receipts())
            .chain(
                self.runner_state
                    .staged_heap
                    .iter()
                    .filter_map(|target| target.parent)
                    .flat_map(EventRef::receipts),
            )
            .chain(
                self.waiting_derezzes()
                    .filter_map(|d| d.scope.as_ref())
                    .flat_map(Scope::receipts),
            )
            .chain(self.run.iter().flat_map(|r| r.starts()))
    }

    pub(crate) fn start_card(&mut self, uid: Uid) {
        self.start_card_from(uid, None);
    }

    /// Start an activation that can suspend directly at a prompt without
    /// queueing a separate continuation for the initial effect.
    pub(crate) fn start_card_from(&mut self, uid: Uid, parent: Option<EventRef>) {
        if self.activity.is_some()
            && let Some(card) = self.piece(uid).map(Source::from)
        {
            self.queue
                .start_child(self.activation(Cause::Card(card)), parent);
        }
    }

    pub(crate) fn start_source(&mut self, uid: Uid, cause: fn(Source) -> Cause) {
        if self.activity.is_some()
            && let Some(card) = self.piece(uid).map(Source::from)
        {
            self.queue.start_child(self.activation(cause(card)), None);
        }
    }

    pub(crate) fn record_play(&mut self, card: Source, from: Location) -> Option<EventRef> {
        let grant = self.queue.take_grant();
        let played = self.record_occurrence(Occurrence::Played {
            card,
            from,
            grant,
            click_cost: self.queue.play_clicks(card),
        })?;
        self.settle_payment(PaymentReason::Play(card), Some(played));
        self.queue.announced(played.id);
        Some(played)
    }

    /// Designate the effect that can present a delayed play's cleanup.
    /// Invocations prevent a nested activation or copy taking its place.
    pub(crate) fn resolved_by(&mut self, entry: Option<EventRef>) {
        if let Some(event) = entry {
            self.queue.resolved_by(event);
        }
    }

    /// The Jack Out action or the firing ice can end a run. The run
    /// result still owns cleanup of the event which initiated that run.
    pub(crate) fn resolved_by_run(&mut self, ended: Option<EventRef>) {
        let Some(ended) = ended else { return };
        let Some(run) = &self.run else { return };
        if let Some(start) = run.started
            && let Cause::Play(card) = start.origin.cause
            && run.source == Some(card.uid)
        {
            self.queue.resolve_play(start.origin.invocation, ended.id);
        }
    }

    pub(crate) fn record_resolution(
        &mut self,
        card: Source,
        removal: Option<crate::cards::Removal>,
        expired: i16,
    ) {
        let by = self.queue.take_resolution(card);
        let resolved = self.record_occurrence(Occurrence::Resolved { card, removal, by });
        self.during_event(resolved, |g| g.retire_credits(card, expired, true));
    }

    /// Take the label and selected print before the ordered effect can
    /// shuffle, move or turn over either card. Never name a hidden target.
    pub(crate) fn record_forced_target(&mut self, uid: Uid) {
        let Some(target) = self.piece(uid) else {
            return;
        };
        if target.id.card().side != self.side && self.public_piece(uid).is_none() {
            return;
        }
        let Some(prompt) = self.forced_prompt() else {
            return;
        };
        self.record_reminder(Occurrence::ForcedChoice {
            side: self.side,
            id: target.id,
            prompt,
        });
    }

    fn forced_prompt(&self) -> Option<ForcedPrompt> {
        use crate::run::Window;
        use crate::runner::Pending;
        use trace7_cards::{CorpEffect, Effect, Orders, Selection, selection::RunnerPile};
        if self.phase == crate::Phase::Runner {
            return match self.runner_pending.as_ref()? {
                Pending::Return {
                    owner: Side::Runner,
                    ..
                } => Some(ForcedPrompt::ReturnCardToGrip),
                Pending::Discount {
                    cards: None | Some(trace7_cards::selection::GripInstall::Equipment),
                    source,
                    ..
                } if !self.runner_state.this_turn.equipped.contains(source) => {
                    Some(ForcedPrompt::RunnerInstall)
                }
                Pending::BoardTarget { source, paid } => Some(ForcedPrompt::BoardTarget(
                    crate::runner::targets::pending_print(self, *source, *paid)?,
                )),
                Pending::HostFromPile {
                    source,
                    area: Some(_),
                } => Some(ForcedPrompt::ProgramSearch(self.piece(*source)?.id)),
                Pending::RunBoost { boost, .. } => Some(ForcedPrompt::RunBoost(*boost)),
                _ => None,
            };
        }
        if self.phase == crate::Phase::Run {
            return match self.run.as_ref()?.phase {
                Window::OtherRoot => Some(ForcedPrompt::OtherRoot),
                Window::CopyIce(_) => Some(ForcedPrompt::ChooseIce),
                Window::Pick(pick) => Some(ForcedPrompt::IcePick(pick)),
                _ => None,
            };
        }
        let request = self.prompt?;
        if let Some(host) = crate::effects::Prompt::mandatory_host_target(request.effect) {
            return Some(host);
        }
        if matches!(
            request.effect,
            Effect::RunnerPile(RunnerPile::ReturnUnrezzed(_))
        ) {
            return Some(ForcedPrompt::ReturnToHq);
        }
        if self.side == Side::Runner {
            return match request.effect {
                Effect::StackFromGrip(_) => Some(ForcedPrompt::ReturnToStack),
                Effect::RunnerPile(RunnerPile::OrderPrefix { .. }) => Some(ForcedPrompt::OrderHand),
                Effect::RunnerPile(RunnerPile::AddPrimarySubtypes | RunnerPile::TrashPassedIce) => {
                    Some(ForcedPrompt::ChooseIce)
                }
                Effect::RunnerPile(RunnerPile::Storage(step)) => {
                    Some(ForcedPrompt::Storage(self.piece(request.source)?.id, step))
                }
                Effect::RunnerPile(RunnerPile::Recycle(_)) => Some(ForcedPrompt::ShuffleIntoStack),
                Effect::RunnerPile(RunnerPile::ReserveRecycle { host, keep }) => {
                    let (count, _) = self.reserved_recycle_counts(host, keep);
                    Some(ForcedPrompt::RecycleAside(count))
                }
                Effect::RunnerPile(RunnerPile::TrashAsCost(n)) => {
                    Some(ForcedPrompt::TrashInstalled(n))
                }
                Effect::RunnerPile(RunnerPile::Trade) => {
                    Some(ForcedPrompt::Trade(self.instruction_print(request.source)?))
                }
                Effect::ToGrip(trace7_cards::selection::ToGrip::Installed { .. }) => {
                    Some(ForcedPrompt::ReturnCardToGrip)
                }
                _ => None,
            };
        }
        let source = self.piece(request.source)?;
        Some(match request.effect {
            Effect::Corp(CorpEffect::Orders(Orders::TrashIceForInstall)) => ForcedPrompt::TrashIce,
            Effect::Corp(CorpEffect::Batch(trace7_cards::orders::Batch::RecycleArchives(n))) => {
                ForcedPrompt::RecycleArchives(
                    n.min(self.corp.discard.len().try_into().unwrap_or(u8::MAX)),
                )
            }
            Effect::Corp(CorpEffect::Orders(Orders::DisableProgram)) => {
                ForcedPrompt::DisableProgram
            }
            Effect::Corp(CorpEffect::Orders(Orders::ChooseUpgrade)) => ForcedPrompt::ChooseUpgrade,
            Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(_) | Orders::Recover(_))) => {
                ForcedPrompt::Install {
                    source: source.id,
                    expended: self.corp.discard.iter().any(|p| p.uid == request.source),
                }
            }
            Effect::Corp(CorpEffect::SelectCards(Selection::Installed { .. })) => {
                ForcedPrompt::Target {
                    source: self.ability_print(source),
                    advancement: source.advancement,
                }
            }
            Effect::Corp(CorpEffect::SelectCards(
                step @ (Selection::Swap | Selection::SwapIn(_)),
            )) => ForcedPrompt::Swap {
                source: self.ability_print(source),
                incoming: matches!(step, Selection::SwapIn(_)),
            },
            Effect::Corp(CorpEffect::SelectCards(Selection::SwapScored(uid))) => {
                ForcedPrompt::SwapScored(uid.and_then(|id| self.piece(id)).map(|p| p.id))
            }
            Effect::Corp(CorpEffect::SelectCards(Selection::ReturnInstalled)) => {
                ForcedPrompt::ReturnToHq
            }
            Effect::Corp(CorpEffect::ReturnToGrip(_)) => ForcedPrompt::ReturnToGrip,
            Effect::Corp(CorpEffect::Batch(trace7_cards::orders::Batch::ExchangeHand(_))) => {
                ForcedPrompt::ExchangeHand
            }
            Effect::Corp(CorpEffect::Batch(trace7_cards::orders::Batch::ShuffleRig(_))) => {
                ForcedPrompt::ShuffleIntoStack
            }
            Effect::ReplaceBreach(trace7_cards::selection::Instead::OrderHand) => {
                ForcedPrompt::OrderHand
            }
            Effect::Corp(CorpEffect::Orders(Orders::Place(count))) => ForcedPrompt::Advance(count),
            Effect::Corp(CorpEffect::Orders(Orders::PlaceAnywhere(count))) => {
                ForcedPrompt::PlaceAnywhere {
                    source: self.ability_print(source),
                    count,
                }
            }
            Effect::Corp(CorpEffect::Orders(Orders::AdvanceLocal | Orders::AdvanceAt(_))) => {
                ForcedPrompt::AdvanceLocal(self.ability_print(source))
            }
            Effect::Corp(CorpEffect::Batch(
                batch @ trace7_cards::orders::Batch::SelectRezzed { .. },
            )) => ForcedPrompt::Batch {
                source: self.ability_print(source),
                batch,
            },
            Effect::SiftRd {
                step: trace7_cards::selection::Sift::Recover(_),
                ..
            } => ForcedPrompt::RecoverToHq,
            Effect::SiftRd {
                step: trace7_cards::selection::Sift::Arrange { .. },
                count,
            }
            | Effect::OrderRd {
                side: Side::Corp,
                count,
            } => ForcedPrompt::OrderRd(count),
            _ => return None,
        })
    }

    /// Selection reminders are local to the player. They must not become
    /// the parent of a later public payment, movement, trigger or result.
    pub(crate) fn record_reminder(&mut self, fact: Occurrence) {
        let run = self
            .run
            .as_ref()
            .filter(|r| matches!(fact, Occurrence::ExtraAccess(_)) && r.breach.target.is_none())
            .and_then(|r| r.started);
        self.remind_from(fact, run);
    }

    pub(crate) fn remind_from(&mut self, fact: Occurrence, owner: Option<EventRef>) {
        if let Some(activity) = &mut self.activity {
            let mut entry = self.queue.reminder(fact, owner);
            entry.attribute_identity(&self.corp.identity, &self.runner.identity);
            activity.events.push(entry);
        }
    }

    pub(crate) fn record_occurrence(&mut self, fact: Occurrence) -> Option<EventRef> {
        self.record_fact(self.queue.current_parent(), fact)
    }

    /// Link this fact to a specific event while preserving its own invocation.
    /// No other instruction inherits the link.
    pub(crate) fn record_child(
        &mut self,
        parent: Option<EventRef>,
        fact: Occurrence,
    ) -> Option<EventRef> {
        self.record_fact(parent.map(|event| event.id), fact)
    }

    fn record_fact(&mut self, parent: Option<EventId>, fact: Occurrence) -> Option<EventRef> {
        use Occurrence::*;
        self.observed.observe_hands(&fact, self.runner.hand.len());
        self.activity.as_ref()?;
        // Run results belong to the originating run, even if a nested card
        // or another seat happened to complete it. Leave their scopes intact.
        let run = match fact {
            Encountered { forced: false, .. } => self
                .run
                .as_ref()
                .filter(|_| {
                    matches!(
                        self.queue.origin().map(|o| o.cause),
                        Some(Cause::Rule(Rule::Run))
                    )
                })
                .and_then(|run| run.started),
            ref result if result.outcome_of_run() => self.run.as_ref().and_then(|r| r.started),
            Redirected { outside: false, .. } => self.run.as_ref().and_then(|r| r.started),
            // A successful run can open a new activation that breaches
            // elsewhere. Its accesses belong to that specific instruction.
            Accessed { .. }
            | RemainingArchives { .. }
            | Scored {
                side: Side::Runner, ..
            } => self.run.as_ref().and_then(|r| r.breach.owner.or(r.started)),
            _ => None,
        };
        let mut entry = self.queue.record(fact, parent, run);
        entry.attribute_identity(&self.corp.identity, &self.runner.identity);
        let activity = self.activity.as_mut()?;
        let event = EventRef {
            id: entry.id,
            origin: entry.origin,
        };
        if let Some(log) = &mut self.queue.cascades {
            log.record(&entry, &self.corp, &self.runner);
        }
        activity.events.push(entry);
        Some(event)
    }

    /// The intervening card owns this receipt, not the interrupted draw.
    /// Keep the draw's action and its next queued instruction intact.
    pub(crate) fn record_interruption(&mut self, source: Uid, fact: Occurrence) {
        if let Some(card) = self.piece(source).map(Source::from) {
            self.record_modifier(Cause::Card(card), fact);
        }
    }

    /// Record a modifier's own cause without changing the interrupted
    /// instruction or creating an activation for a passive allowance.
    pub(crate) fn record_modifier(&mut self, cause: Cause, fact: Occurrence) -> Option<EventRef> {
        self.activity.as_ref()?;
        self.with_source(cause, |g| g.record_occurrence(fact))
    }

    pub(crate) fn record_type_grant(
        &mut self,
        target: Uid,
        source: Uid,
        declaration: Option<&str>,
    ) {
        if self.activity.is_none() {
            return;
        }
        let Some(source) = self
            .piece(source)
            .filter(|p| p.faceup || p.uid == self.runner.identity.uid)
            .map(Source::from)
        else {
            return;
        };
        let Some(target) = self.piece(target).map(Source::from) else {
            return;
        };
        let event = declaration.and_then(|name| {
            self.record_occurrence(Occurrence::EncounterSubtype {
                ice: target,
                subtype: name.to_owned(),
            })
        });
        if let Some(activity) = &mut self.activity {
            activity.modifiers.push(ModifierChange::AddType {
                target,
                source,
                origin: event.map(|e| e.origin),
                receipt: event.map(|e| e.id),
            });
        }
    }

    pub(crate) fn record_weakening(&mut self, target: Uid, source: Uid, amount: i16) {
        if self.activity.is_none() {
            return;
        }
        let Some(origin) = self
            .queue
            .origin()
            .filter(|o| o.cause.source().is_some_and(|p| p.uid == source))
        else {
            return;
        };
        let Some(target) = self.piece(target).map(Source::from) else {
            return;
        };
        if let Some(activity) = &mut self.activity {
            activity.modifiers.push(ModifierChange::Weaken {
                target,
                origin,
                amount,
            });
        }
    }

    pub(crate) fn record_counter(
        &mut self,
        card: Source,
        kind: CounterKind,
        delta: i16,
        remaining: i16,
    ) -> Option<EventRef> {
        self.record_counter_for(card, kind, delta, remaining, None)
    }

    pub(crate) fn record_counter_for(
        &mut self,
        card: Source,
        kind: CounterKind,
        delta: i16,
        remaining: i16,
        purpose: Option<CounterPurpose>,
    ) -> Option<EventRef> {
        self.counter_effect(
            self.queue.current_parent(),
            card,
            kind,
            delta,
            remaining,
            purpose,
        )
    }

    /// A deposit may keep its causal parent without sharing its receipt.
    pub(crate) fn record_credit_deposit(
        &mut self,
        card: Source,
        delta: i16,
        remaining: i16,
        loaded: bool,
    ) -> Option<EventRef> {
        self.counter_effect(
            self.queue.current_parent(),
            card,
            CounterKind::Credits,
            delta,
            remaining,
            loaded.then_some(CounterPurpose::Load),
        )
    }

    pub(crate) fn record_agenda_load(
        &mut self,
        card: Source,
        before: i16,
        remaining: i16,
    ) -> Option<EventRef> {
        self.counter_effect(
            self.queue.current_parent(),
            card,
            CounterKind::Agenda,
            remaining - before,
            remaining,
            Some(CounterPurpose::Load),
        )
    }

    pub(crate) fn record_counter_on(
        &mut self,
        parent: Option<EventRef>,
        card: Source,
        kind: CounterKind,
        delta: i16,
        remaining: i16,
    ) -> Option<EventRef> {
        self.counter_effect(
            parent.map(|e| e.id),
            card,
            kind,
            delta,
            remaining,
            Some(CounterPurpose::Load),
        )
    }

    fn counter_effect(
        &mut self,
        parent: Option<EventId>,
        card: Source,
        kind: CounterKind,
        delta: i16,
        remaining: i16,
        purpose: Option<CounterPurpose>,
    ) -> Option<EventRef> {
        if delta == 0 {
            return None;
        }
        let entry = self.record_fact(
            parent,
            Occurrence::Counter {
                card,
                kind,
                delta,
                remaining,
                purpose,
            },
        );
        self.resolved_by(entry);
        entry
    }

    pub(crate) fn record_clicks(&mut self, side: Side, before: u8, source: Option<Source>) {
        let amount = i16::from(self.player(side).clicks) - i16::from(before);
        if amount != 0
            && let Some(activity) = &mut self.activity
        {
            let source = if amount.abs() > 1 {
                source.or_else(|| self.queue.origin()?.cause.source())
            } else {
                None
            };
            activity.clicks.push(ClickChange {
                side,
                before,
                amount,
                source,
            });
        }
    }

    /// Reserve a fresh sequence range for a new move. Recording windows and
    /// automatic decisions within this move continue allocating in that range.
    pub fn begin_revision(&mut self, revision: u32) {
        self.queue.begin_revision(revision);
    }

    pub fn begin_recording(&mut self) {
        self.retire_cancelled_debits();
        self.activity = Some(Activity::EMPTY);
        self.queue.reset_resolutions();
        if let Some(log) = &mut self.queue.cascades {
            log.reset();
        }
    }

    /// An interruption clears the pending answer without committing it.
    /// This marker belongs to the current recording span only.
    pub fn answer_committed(&self) -> bool {
        self.queue.answer_committed
    }

    pub fn activity(&self) -> &Activity {
        static EMPTY: Activity = Activity::EMPTY;
        self.activity.as_ref().unwrap_or(&EMPTY)
    }

    /// Static income is a pool change, not a gain instruction. In particular
    /// it must not trigger agenda and operation credit-gain reactions.
    pub(crate) fn modifier_income(
        &mut self,
        source: Source,
        income: i16,
    ) -> (i16, Option<EventRef>) {
        let side = source.print.card().side;
        let credits = &mut self.player_mut(side).credits;
        let delta = income.min(i16::MAX - *credits);
        if delta <= 0 {
            return (0, None);
        }
        *credits += delta;
        let receipt = self.record_modifier(
            Cause::Card(source),
            Occurrence::Credits(Transaction {
                side,
                pool: Pool::Credits,
                delta,
                loss: false,
                purpose: None,
            }),
        );
        (delta, receipt)
    }

    pub(crate) fn record_income(&mut self, side: Side, pool: Pool, delta: i16) -> Option<EventRef> {
        self.record_income_for(side, pool, delta, None)
    }

    pub(crate) fn record_income_for(
        &mut self,
        side: Side,
        pool: Pool,
        delta: i16,
        purpose: Option<PaymentReason>,
    ) -> Option<EventRef> {
        let entry = self.record_credits(Transaction {
            side,
            pool,
            delta,
            loss: delta < 0,
            purpose,
        });
        if delta > 0 {
            self.resolved_by(entry);
        }
        entry
    }

    /// The account, purpose and active instruction are captured in the same
    /// event as the debit. Reactions cannot retroactively acquire its purpose.
    pub(crate) fn record_payment(
        &mut self,
        side: Side,
        pool: Pool,
        amount: i16,
        purpose: PaymentReason,
    ) -> Option<EventRef> {
        let debit = self.record_credits(Transaction {
            side,
            pool,
            delta: -amount,
            loss: false,
            purpose: Some(purpose),
        })?;
        self.open_debit(purpose, debit);
        Some(debit)
    }

    fn record_credits(&mut self, entry: Transaction) -> Option<EventRef> {
        if entry.delta == 0 {
            return None;
        }
        self.record_occurrence(Occurrence::Credits(entry))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Action, Phase,
        Side::{Corp, Runner},
        id, pay, runner,
        test_support::{install, restore, table},
    };

    #[test]
    fn hidden_install_captures_both_handles_without_retaining_a_hand_slot() {
        let mut g = table();
        g.side = Corp;
        g.active = Corp;
        g.corp.clicks = 3;
        g.corp.hand[0].id = id("palisade").unwrap();
        let before = Source::from(&g.corp.hand[0]);
        let action = g.actions().into_iter().find(|a| {
            matches!(a, Action::Install { uid, server: Some(server), .. } if *uid == before.uid && server == "hq")
        }).unwrap();
        g.begin_recording();
        g.apply(action).unwrap();
        let after = Source::from(g.piece(before.uid).unwrap());
        assert_ne!(before.handle, after.handle);
        assert!(g.activity().events.iter().any(|e| matches!(e.fact,
            Occurrence::Installed { server: Some(ref site), from: Location::Hand, hand: Some(hand), card, host: None, swap: None, click_cost: 1, public:false }
                if site == "hq" && hand == before && card == after)));
        let mut g = restore(&g);
        g.side = Runner;
        let changes = g.observe(Runner, &[]).unwrap().hq_changes;
        assert_eq!(
            changes.recent.last(),
            Some(&(0, crate::observation::HqChange::HiddenIce))
        );
    }

    #[test]
    fn prediction_reveals_before_drawing_or_trashing_the_same_card_after_restore() {
        // A restored pool 5 prompt uses the current ten choices as well.
        for (version, card, index, correct) in [
            (5, "oracle_may", 1, true),
            (5, "oracle_may", 3, false),
            (6, "reboot_oracle_may", 1, true),
            (6, "oracle_may", 3, false),
        ] {
            let mut g = table();
            g.pool_version = version;
            let uid = install(&mut g, card);
            g.runner.deck[0].id = id("akamatsu_mem_chip").unwrap();
            g.begin_recording();
            let menu = g
                .apply_and_offer(Action::Ability { uid, index: 0 })
                .unwrap();
            assert_eq!(menu.len(), 10);
            assert!(g.revealed.is_empty());
            assert!(
                !g.activity()
                    .events
                    .iter()
                    .any(|e| matches!(e.fact, Occurrence::Reveal { .. }))
            );
            let mut wrong_seat = g.clone();
            wrong_seat.side = Corp;
            assert!(
                wrong_seat
                    .decision_for(uid, crate::Event::Activated)
                    .is_err()
            );
            let mut g = restore(&g);
            let source = Source::from(g.piece(uid).unwrap());
            let top = Source::from(&g.runner.deck[0]);
            g.begin_recording();
            let kind = trace7_cards::selection::CARD_TYPES[index];
            g.apply(Action::Runner(runner::Choice::Type(kind))).unwrap();
            let events = &g.activity().events;
            let (named, events) = events.split_first().unwrap();
            assert_eq!(named.fact, Occurrence::NamedType(kind));
            assert_eq!(named.origin, events[0].origin);
            assert_eq!(events[0].origin.cause, Cause::Card(source));
            assert_eq!(
                events[0].fact,
                Occurrence::Reveal {
                    side: Runner,
                    ids: vec![top.print],
                    from: Some(Location::Deck),
                    by_source: true
                }
            );
            if correct {
                let new = Source::from(g.runner.hand.last().unwrap());
                assert_eq!(new.uid, top.uid);
                assert_ne!(new.handle, top.handle);
                assert_eq!(
                    events[1].fact,
                    Occurrence::Draw {
                        side: Runner,
                        cards: vec![new]
                    }
                );
                assert!(matches!(
                    events[2].fact,
                    Occurrence::Credits(Transaction {
                        side: Runner,
                        delta: 2,
                        ..
                    })
                ));
            } else {
                assert!(
                    matches!(events[1].fact,Occurrence::Trash { card, from:Location::Deck,.. } if card==top)
                );
            }
        }
    }

    #[test]
    fn tags_and_damage_survive_net_zero_changes_and_flatline_does_not_sample_grip() {
        let mut g = table();
        let before: Vec<_> = g.runner.hand.iter().map(Source::from).collect();
        g.begin_recording();
        g.start_rule(Rule::Action);
        g.unpreventable_tag(2).unwrap();
        g.remove_tags_by(Corp, 2).unwrap();
        g.suffer_damage(2, DamageType::Core).unwrap();
        let remaining = g.runner.hand.len();
        g.suffer_damage(remaining + 1, DamageType::Net).unwrap();
        let events = &g.activity().events;
        assert_eq!(events.len(), 4);
        assert!(matches!(
            events[0].fact,
            Occurrence::Tags {
                by: Runner,
                delta: 2,
                purpose: None,
            }
        ));
        assert!(matches!(
            events[1].fact,
            Occurrence::Tags {
                by: Corp,
                delta: -2,
                purpose: None,
            }
        ));
        let Occurrence::Damage {
            lost,
            lethal: false,
            kind: DamageType::Core,
            amount: 2,
            ..
        } = &events[2].fact
        else {
            panic!()
        };
        assert_eq!(lost.len(), 2);
        assert!(lost.iter().all(|p| before.contains(p)));
        assert_eq!(
            lost,
            &g.runner
                .discard
                .iter()
                .map(Source::from)
                .collect::<Vec<_>>()
        );
        assert!(
            matches!(&events[3].fact, Occurrence::Damage {lethal:true, lost, ..} if lost.is_empty())
        );
        assert_eq!(g.runner.hand.len(), remaining);
        assert_eq!(g.winner, Some(Corp));
    }

    #[test]
    fn final_instalment_keeps_its_cause_after_self_trash_and_before_mandatory_draw() {
        let mut g = table();
        let uid = install(&mut g, "nico_campaign");
        g.piece_mut(uid).unwrap().credits = 3;
        let source = Source::from(g.piece(uid).unwrap());
        g.begin_turn(Corp).unwrap();
        g.apply(Action::Continue).unwrap();
        let mut g = restore(&g);
        g.begin_recording();
        g.apply(Action::Continue).unwrap();
        let events = &g.activity().events;
        let [gain, trash, draw, mandatory] = events.as_slice() else {
            panic!("{events:?}")
        };
        assert_eq!(
            gain.fact,
            Occurrence::Credits(Transaction {
                side: Corp,
                delta: 3,
                pool: Pool::Payout {
                    card: source,
                    remaining: 0
                },
                loss: false,
                purpose: None,
            })
        );
        assert_eq!(
            trash.fact,
            Occurrence::Trash {
                card: source,
                from: Location::Installed(Some("hq".to_string())),
                by: Some(Corp),
                faceup: true,
                prevented_draw: false,
                payment: None,
                into_deck: false,
            }
        );
        let hand = &g.corp.hand;
        for (event, drawn) in [draw, mandatory].into_iter().zip(&hand[hand.len() - 2..]) {
            assert_eq!(
                event.fact,
                Occurrence::Draw {
                    side: Corp,
                    cards: vec![Source::from(drawn)]
                }
            );
        }
        assert_eq!(gain.origin.cause, Cause::Card(source));
        // The final payout empties the campaign. Its instructions belong
        // to the same activation. The trash did not cause the subsequent draw.
        assert_eq!(gain.origin, trash.origin);
        assert_eq!(gain.origin, draw.origin);
        assert_eq!(trash.parent, Some(gain.id));
        assert_eq!(draw.parent, Some(gain.id));
        assert_eq!(mandatory.origin.cause, Cause::Rule(Rule::MandatoryDraw));
        assert_eq!(mandatory.parent, None);
        assert_ne!(mandatory.origin.invocation, draw.origin.invocation);
    }

    #[test]
    fn invoking_the_same_copy_twice_gets_distinct_receipt_keys() {
        let mut g = table();
        let uid = install(&mut g, "liberated_account");
        g.piece_mut(uid).unwrap().credits = 8;
        let action = Action::Ability { uid, index: 0 };
        g.begin_recording();
        g.apply(action.clone()).unwrap();
        let first = g.activity().events.last().unwrap().origin;
        assert!(matches!(first.cause,Cause::Card(card) if card.uid==uid));
        let first_key = g.journal_action(first.invocation);
        let mut g = restore(&g);
        g.begin_recording();
        while !g.actions().contains(&action) {
            assert_eq!(g.phase, Phase::Response);
            g.apply(Action::Continue).unwrap();
        }
        g.apply(action).unwrap();
        let second = g.activity().events.last().unwrap().origin;
        assert_eq!(second.cause, first.cause);
        assert_ne!(first_key, g.journal_action(second.invocation));
        assert_eq!(first_key, g.journal_action(first.invocation));
    }

    #[test]
    fn replaying_the_same_move_after_a_rewind_allocates_fresh_private_receipt_keys() {
        let original = table();
        let play = Action::Play {
            uid: original.runner.hand[0].uid,
            cost: id("sure_gamble").unwrap().card().cost.unwrap(),
        };
        let fork = |revision| {
            let mut g = restore(&original);
            g.begin_revision(revision);
            g.begin_recording();
            g.apply(play.clone()).unwrap();
            let events = &g.activity().events;
            let announcement = events
                .iter()
                .find(|e| matches!(e.fact, Occurrence::Played { .. }))
                .unwrap();
            let gain = events
                .iter()
                .find(|e| matches!(e.fact, Occurrence::Credits(t) if t.delta > 0))
                .unwrap();
            let resolved = events
                .iter()
                .find(|e| matches!(e.fact, Occurrence::Resolved { .. }))
                .unwrap();
            assert_eq!(gain.parent, Some(announcement.id));
            assert_eq!(resolved.parent, Some(announcement.id));
            let id = announcement.id;
            let invocation = announcement.origin.invocation;
            assert_eq!(id.0 >> 32, u64::from(revision));
            assert_eq!(invocation >> 32, u64::from(revision));
            assert_ne!(g.journal_event(id), g.journal_action(id.0));
            let restored = restore(&g);
            assert_eq!(restored.journal_event(id), g.journal_event(id));
            (g.journal_event(id), g.journal_action(invocation))
        };
        let first = fork(3);
        let after_rewind = fork(6);
        assert_ne!(first.0, after_rewind.0);
        assert_ne!(first.1, after_rewind.1);
    }

    #[test]
    fn interrupted_nested_trigger_resumes_the_original_play_after_restore() {
        let mut g = table();
        let play = id("guinea_pig").unwrap();
        g.runner.hand[0].id = play;
        let uid = g.runner.hand[0].uid;
        g.runner.hand[1].id = id("steelskin_scarring").unwrap();
        let reaction = Source::from(&g.runner.hand[1]);
        g.begin_recording();
        g.apply(Action::Play {
            uid,
            cost: play.card().cost.unwrap_or_default(),
        })
        .unwrap();
        let origin = g.activity().events[0].origin;
        assert!(matches!(origin.cause, Cause::Play(s) if s.uid == uid));
        let events = &g.activity().events;
        let played = events
            .iter()
            .find(|e| {
                matches!(e.fact, Occurrence::Played { card, from: Location::Hand, .. }
                if card.uid == uid && card.print == play)
            })
            .unwrap()
            .id;
        let trash = events
            .iter()
            .find(|e| matches!(e.fact, Occurrence::Trash { card, .. } if card.uid == reaction.uid))
            .unwrap()
            .id;
        for e in events
            .iter()
            .filter(|e| matches!(e.fact, Occurrence::Trash { .. }))
        {
            assert_eq!(e.parent, Some(played));
        }
        let last = events.last().unwrap().id;
        let mut g = restore(&g);
        for owner in [
            Receipt::Invocation(origin.invocation),
            Receipt::Event(played),
            Receipt::Event(trash),
        ] {
            assert!(g.pending_receipts().any(|key| key == owner), "{owner:?}");
        }
        g.begin_revision(2);
        g.begin_recording();
        g.apply(Action::Runner(runner::Choice::Confirm(true)))
            .unwrap();
        let draw = g
            .activity()
            .events
            .iter()
            .find(|e| matches!(e.fact, Occurrence::Draw { .. }))
            .unwrap();
        assert_eq!(draw.origin.cause, Cause::Card(reaction));
        assert_eq!(draw.parent, Some(trash));
        let payout = g
            .activity()
            .events
            .iter()
            .find(|e| matches!(e.fact, Occurrence::Credits(Transaction { delta: 10, .. })))
            .unwrap();
        assert_eq!(payout.origin, origin);
        assert_eq!(payout.parent, Some(played));
        assert!(payout.id > draw.id && draw.id > last);
        let resolution = g
            .activity()
            .events
            .iter()
            .find(|e| matches!(e.fact, Occurrence::Resolved { card, .. } if card.uid == uid))
            .unwrap();
        assert_eq!(resolution.parent, Some(played));
        assert!(
            matches!(resolution.fact, Occurrence::Resolved { by: Some(id), .. } if id == payout.id)
        );
    }

    fn draws(g: &Game) -> Vec<(Cause, Side, u64)> {
        g.activity()
            .events
            .iter()
            .filter_map(|e| match e.fact {
                Occurrence::Draw { side, ref cards } => {
                    Some((e.origin.cause, side, cards.len() as u64))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn mulligan_and_compulsory_draw_are_independent_even_in_one_record() {
        let mut g = table();
        g.phase = Phase::Mulligan;
        g.runner.identity.id = id("andromeda_dispossessed_ristie").unwrap();
        g.begin_recording();
        g.apply(Action::Mulligan).unwrap();
        assert_eq!(g.activity().events[0].fact, Occurrence::Mulligan(Runner));
        assert_eq!(draws(&g), [(Cause::Rule(Rule::Mulligan), Runner, 9)]);
        g.apply(Action::Continue).unwrap();
        g.apply(Action::Continue).unwrap();
        assert_eq!(
            draws(&g),
            [
                (Cause::Rule(Rule::Mulligan), Runner, 9),
                (Cause::Rule(Rule::MandatoryDraw), Corp, 1)
            ]
        );
        assert!(restore(&g).activity().is_empty());
    }

    #[test]
    fn pending_shared_draw_counts_only_cards_actually_dealt() {
        let mut g = table();
        install(&mut g, "the_class_act");
        g.begin_recording();
        g.draw_together(2).unwrap();
        assert!(draws(&g).is_empty());
        assert!(g.activity().events.iter().any(|entry| matches!(
            &entry.fact,
            Occurrence::Look {
                side: Runner,
                deck: Runner,
                ids,
                public_count: false,
            revealed: false,
            } if ids.iter().copied().eq(g.runner.deck.iter().take(3).map(|p| p.id))
        )));
        let mut resumed = restore(&g);
        resumed.begin_recording();
        let bottom = resumed.runner.deck[0].uid;
        resumed.apply(Action::Select(bottom)).unwrap();
        assert_eq!(
            draws(&resumed)
                .iter()
                .map(|&(_, _, n)| n)
                .collect::<Vec<_>>(),
            [2, 2]
        );
        resumed.begin_recording();
        resumed.corp.deck.clear();
        resumed.draw_together(1).unwrap();
        assert!(resumed.winner.is_some());
        assert!(resumed.activity().is_empty());
    }

    #[test]
    fn losses_report_the_amount_available_and_never_count_as_spending() {
        let mut g = table();
        g.corp.credits = 4;
        g.begin_recording();
        g.pay(Corp, 1).unwrap();
        g.gain(Corp, -1).unwrap();
        assert_eq!(g.lose_credits(Corp, 5), 2);
        assert_eq!(g.lose_credits(Corp, 1), 0);
        let entries = g.activity().transactions().collect::<Vec<_>>();
        assert_eq!(entries.len(), 3);
        assert!(entries[0].is_payment());
        assert!(entries[1].loss && !entries[1].is_payment());
        assert!(entries[2].loss && !entries[2].is_payment());
        assert_eq!(entries[2].delta, -2);
    }

    #[test]
    fn each_active_ixodidae_owns_one_reward_under_the_same_loss() {
        let mut g = table();
        let lamprey = install(&mut g, "lamprey");
        let a = install(&mut g, "ixodidae");
        let facedown = install(&mut g, "ixodidae");
        let b = install(&mut g, "ixodidae");
        g.piece_mut(facedown).unwrap().faceup = false;
        let balance = g.runner.credits;
        g.begin_recording();
        g.start_card(lamprey);
        g.pay(Corp, 1).unwrap();
        assert_eq!(g.runner.credits, balance);
        assert_eq!(g.lose_credits(Corp, 2), 2);
        assert_eq!(g.runner.credits, balance + 2);
        let mut credits = g
            .activity()
            .events
            .iter()
            .filter(|e| matches!(e.fact, Occurrence::Credits(_)));
        let paid = credits.next().unwrap();
        let loss = credits.next().unwrap();
        assert_eq!(paid.origin, loss.origin);
        assert_eq!(loss.origin.cause.source().unwrap().uid, lamprey);
        let first = credits.next().unwrap();
        let second = credits.next().unwrap();
        assert!(credits.next().is_none());
        assert_ne!(first.origin.invocation, second.origin.invocation);
        for (entry, uid) in [(first, a), (second, b)] {
            assert_eq!(entry.origin.cause.source().unwrap().uid, uid);
            assert_eq!(entry.parent, Some(loss.id));
            assert!(matches!(
                entry.fact,
                Occurrence::Credits(Transaction {
                    delta: 1,
                    side: Runner,
                    pool: Pool::Credits,
                    ..
                })
            ));
        }
    }

    #[test]
    fn order_of_sol_identifies_the_payment_or_loss_that_emptied_the_pool() {
        for pay in [true, false] {
            let mut g = table();
            let source = install(&mut g, "order_of_sol");
            let bank = g.runner.credits;
            g.begin_recording();
            if pay {
                g.pay(Runner, bank).unwrap();
            } else {
                assert_eq!(g.lose_credits(Runner, bank), bank);
            }
            assert_eq!(g.runner.credits, 1);
            g.pay(Runner, 1).unwrap();
            assert_eq!(g.runner.credits, 0);
            let credits = g
                .activity()
                .events
                .iter()
                .filter(|e| matches!(e.fact, Occurrence::Credits(_)))
                .collect::<Vec<_>>();
            assert_eq!(credits.len(), 3);
            assert!(matches!(&credits[0].fact, Occurrence::Credits(t) if t.is_payment() == pay));
            assert_eq!(credits[1].parent, Some(credits[0].id));
            assert_eq!(credits[1].origin.cause.source().unwrap().uid, source);
            assert_ne!(credits[1].origin.invocation, credits[2].origin.invocation);
        }
    }

    #[test]
    fn losing_unused_bad_publicity_credits_does_not_empty_the_runners_pool() {
        let mut g = table();
        let source = install(&mut g, "order_of_sol");
        g.bad_pub = 2;
        g.runner.credits = 0;
        g.begin_recording();
        g.apply(Action::Run("hq".into())).unwrap();
        assert_eq!(g.run.as_ref().unwrap().credits, 2);
        crate::run::finish(&mut g).unwrap();
        g.settle().unwrap();
        assert_eq!(g.runner.credits, 0);
        assert!(
            !g.activity().events.iter().any(|e| e
                .origin
                .cause
                .source()
                .is_some_and(|s| s.uid == source))
        );
        g.gain(Runner, 1).unwrap();
        g.pay(Runner, 1).unwrap();
        assert_eq!(g.runner.credits, 1);
    }

    #[test]
    fn payment_and_income_stay_ordered_and_unused_run_credits_expire_silently() {
        let mut g = table();
        g.bad_pub = 2;
        let p = &mut g.runner.hand[0];
        p.id = id("overclock").unwrap();
        let uid = p.uid;
        g.begin_recording();
        g.apply(Action::Play { uid, cost: 1 }).unwrap();
        g.apply(Action::Runner(runner::Choice::Run("hq".into())))
            .unwrap();
        let bank = Source::from(g.piece(uid).unwrap());
        pay::debit(&mut g, 4).unwrap();
        g.gain(Runner, 1).unwrap();
        crate::run::finish(&mut g).unwrap();
        g.settle().unwrap();
        assert_eq!(g.runner.credits, 12);
        let activity = g.activity();
        assert_eq!(
            activity
                .transactions()
                .map(|t| (t.side, t.pool, t.delta))
                .collect::<Vec<_>>(),
            [
                (Runner, Pool::Credits, -1),
                (Runner, Pool::Run, -2),
                (
                    Runner,
                    Pool::Hosted {
                        card: bank,
                        remaining: 3
                    },
                    -2
                ),
                (Runner, Pool::Credits, 1)
            ]
        );
        let encoded = serde_json::to_vec(activity).unwrap();
        assert_eq!(
            &serde_json::from_slice::<Activity>(&encoded).unwrap(),
            activity
        );
        g.begin_recording();
        assert!(g.pay(Corp, 99).is_err());
        assert!(g.activity().is_empty());
    }
}
