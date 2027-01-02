//! Card text runs against this interface. Reading a decision is pure so
//! previews, payment review and recovery cannot spend resources or draw
//! randomness. Only the chosen continuation receives mutation rights.
//!
//! A pending reaction is identified by the physical source and event.
//! Functions and UI text never enter a checkpoint.
use crate::{Effect, Event, ability::Text};
use std::borrow::Cow;

mod immediate;
pub(crate) use immediate::Immediate;
use trace7_catalog::{Kind, PrintId, Side};

pub type Result<T = ()> = std::result::Result<T, &'static str>;
pub type Handler = fn(&mut dyn Actions) -> Result;
/// A pure sequence bound to a public balance or chosen value at resolution.
/// The same builder can recover committed terms without access to a game.
pub type BuildSteps<T = i16> = fn(T) -> Result<smallvec::SmallVec<[Effect; 3]>>;

/// Prefer a printable sequence when all terms are known at selection. A
/// callback may instead depend on new information, such as revealing a card.
pub enum Answer<T> {
    Queue(BuildSteps<T>),
    Apply(fn(&mut dyn Actions, T) -> Result),
}

impl<T> Answer<T> {
    pub fn resolve(&self, actions: &mut dyn Actions, value: T) -> Result {
        match self {
            Self::Queue(steps) => actions.queue(&steps(value)?),
            Self::Apply(apply) => apply(actions, value),
        }
    }
}

/// Who performs a public reveal. Both forms keep the resolving ability
/// or play as the cause of the event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevealBy {
    Controller,
    Card,
}

/// A printed victory condition can depend on the resulting counter balance.
/// The engine binds a returned victory to that specific counter change.
pub struct Victory {
    pub winner: Side,
    pub reason: &'static str,
}

pub type AfterCounters = fn(&mut dyn Actions, i16) -> Result<Option<Victory>>;

pub type Callback = fn(&Context) -> Decision;

/// A permission to activate in a normally inactive zone is different from
/// a restriction to that zone. Text on an active Current is in neither score area.
#[derive(Clone, Copy, Debug)]
pub enum AgendaAbilities {
    Active,
    AlsoInRunnerScore,
    OnlyInRunnerScore,
}

/// Adding a card to a score area is distinct from scoring or stealing it.
/// Existing counters survive transfers and a puzzle starts after placement.
#[derive(Debug)]
pub struct Scoring {
    pub added_counters: fn(ScoreEntry) -> i16,
    pub active: fn(Side, i16) -> bool,
    pub points: fn(i16, i16) -> i16,
    /// Number of excess advancements per additional counter, if any.
    pub overadvance: Option<u8>,
    pub abilities: AgendaAbilities,
    /// Display an ongoing public effect even without agenda counters.
    pub score_effect: Option<Side>,
    /// Whether this copy can be forfeited from either score area, regardless of value.
    pub forfeitable: bool,
    pub pending_this_turn: bool,
    /// A required selection must resolve before scoring.
    pub cost_restriction: Option<ScoreCost>,
}

/// The cost determines both the legality check and the instruction to
/// resume. The localized reason is never used to identify an effect.
#[derive(Clone, Copy, Debug)]
pub enum ScoreCost {
    InstalledTarget { unavailable: &'static str },
}

impl ScoreCost {
    pub fn selection(self) -> crate::Selection {
        match self {
            Self::InstalledTarget { .. } => crate::Selection::Installed { margin: 0 },
        }
    }
}

pub struct ScoreEntry {
    pub side: Side,
    pub from_archives: bool,
}

impl Scoring {
    pub const DEFAULT: Self = Self {
        added_counters: |_| 0,
        active: |side, n| side == Side::Corp && n > 0,
        points: |printed, _| printed,
        overadvance: None,
        abilities: AgendaAbilities::Active,
        score_effect: None,
        forfeitable: true,
        pending_this_turn: false,
        cost_restriction: None,
    };

    pub const CORP_EFFECT: Self = Self {
        score_effect: Some(Side::Corp),
        ..Self::DEFAULT
    };

    pub const COUNTER_BONUS: Self = Self {
        points: |printed, _| printed + 1,
        ..Self::DEFAULT
    };

    pub fn for_print(id: PrintId) -> &'static Self {
        crate::definition(id)
            .and_then(|d| d.scoring)
            .unwrap_or(&Self::DEFAULT)
    }

    pub fn value(&self, side: Side, counters: i16, printed: i16) -> i16 {
        if (self.active)(side, counters) {
            (self.points)(printed, counters)
        } else {
            printed
        }
    }
}

impl crate::Definition {
    pub fn agenda_abilities_apply(&self, score_owner: Option<Side>) -> bool {
        let rule = self.scoring.unwrap_or(&Scoring::DEFAULT);
        match rule.abilities {
            AgendaAbilities::Active => score_owner != Some(Side::Runner),
            AgendaAbilities::AlsoInRunnerScore => true,
            AgendaAbilities::OnlyInRunnerScore => score_owner == Some(Side::Runner),
        }
    }

    /// A fixed addition to this scored copy, distinct from loading its
    /// initial balance or choosing another agenda to receive counters.
    pub fn corp_agenda_counters_on(&self, on: Event) -> Option<i16> {
        match self.binding(on)? {
            crate::TriggerCallback::AddCorpAgendaCounters(n, _) => Some(n),
            _ => None,
        }
    }
}

/// Losses accumulate until the Runner's next turn. Taking them at
/// turn start, unlike reducing the allotment, can trigger a refund.
pub(crate) const fn runner_start_loss<const N: u8>(on: Event) -> crate::Trigger {
    crate::Trigger {
        on,
        body: crate::Body::Callback(crate::TriggerCallback::RunnerStartLoss(N, |g| {
            g.lose_clicks_at_start(Side::Runner, N)
        })),
    }
}

impl crate::Definition {
    pub fn runner_start_loss(&self, on: Event) -> Option<u8> {
        match self.binding(on)? {
            crate::TriggerCallback::RunnerStartLoss(n, _) => Some(n),
            _ => None,
        }
    }
}

pub const fn when(on: Event, begin: Callback) -> crate::Trigger {
    crate::Trigger {
        on,
        body: crate::Body::Callback(crate::TriggerCallback::Dynamic(begin)),
    }
}

/// Facts used by continuous modifiers. No mutable or hidden collections.
#[derive(Clone, Copy)]
pub struct Stats {
    pub archives: usize,
    pub corp_action_phase: bool,
    pub corp_turn: bool,
    pub corp_income: bool,
    pub unbroken_rows: usize,
    /// Includes "considered tagged" effects even when the count is zero.
    pub tagged: bool,
    /// Quantities include additional tags from active modifiers.
    pub effective_tags: u16,
    /// Only counters can be spent or removed.
    pub removable_tags: u16,
    pub bad_pub: u8,
    pub corp_credits: i16,
    pub runner_credits: i16,
    pub runner_scored: usize,
    pub runner_installed: usize,
    pub runner_clicks: u8,
    pub successful_run: bool,
    /// Higher of the two public agenda scores.
    pub threat: i16,
    pub scored_this_turn: i16,
    pub stolen_last_turn: i16,
    pub grip: usize,
    pub hq: usize,
    pub core: u8,
}

#[derive(Clone, Copy)]
pub struct ScoredSubject {
    pub uid: u32,
    pub print: PrintId,
    pub side: Side,
}

#[derive(Clone, Copy)]
pub struct Context {
    /// Only a public copy still in a score area qualifies. An earlier
    /// simultaneous instruction may already have moved the subject.
    pub scored_subject: Option<ScoredSubject>,
    /// Protection at resolution, after any earlier simultaneous reactions.
    pub unprotected_root: bool,
    /// Installed root cards on the attacked server, excluding hosted cards.
    pub attacked_root_size: usize,
    /// Names of face-down ice are never exposed to a card's offer.
    pub encountered: Option<(u32, PrintId)>,
    pub approach_bypass_cost: Option<i16>,
    pub face: u8,
    pub available: bool,
    pub stats: Stats,
    /// Available to remove as a cost. Printed thresholds use advancement.
    pub physical_advancement: usize,
    pub advancement: usize,
    pub viruses: i16,
    pub power: i16,
    pub cannot_pay_tag: bool,
    pub title_protected_before: bool,
    pub can_jack_out: bool,
    pub can_bypass: bool,
    pub breached_target: bool,
    pub ice_rezzed: bool,
    pub rd_size: usize,
    pub rd_accessed: i16,
    pub access_at_limit: bool,
    pub stole_during_run: bool,
    pub rezzed: bool,
    pub trace_base: Option<i16>,
}

/// Facts evaluated on demand by a resolving card, after costs and any
/// earlier instructions. Asking for a count never exposes the cards.
#[derive(Clone, Copy, Debug)]
pub enum Count {
    ClickGainsDuringRuns,
    ClicksLostThisRun,
    SourcePower,
    SourceCredits,
    Hq,
    FaceupArchiveTypes,
    FaceupAgendas,
    RunnerAgendas,
    SuccessfulRuns,
    ScoredCopies(Side),
    DistinctScoredTitles(Side),
    RootedRemotes,
    ProtectedRemotes,
    AdvancedCards,
    ProtectingIce,
    EncounterRows,
    EncounteredRezCost,
    PrintedX,
    RezzedAssetsHere,
    ProtectsCentral,
    InstalledRunnerKind(trace7_catalog::Kind),
    InstalledRunnerSubtype(&'static str),
    InstalledResourceSubtype(&'static str),
    RezzedIce,
    RezzedIceOf(&'static str),
    RezzedSubtype(&'static str),
    RunnerCards(crate::economy::RunnerCards),
    GripLimit,
    RunnerClicks,
    UnusedMemory,
}

/// The rules own zone bookkeeping, damage prevention, victory and any
/// resulting triggers. A card never receives the underlying position.
pub trait Actions {
    fn name_print(&mut self, id: PrintId);
    fn create_events(&mut self, print: &str, count: u8) -> Result;
    /// Reveal a fixed sample. Take matching prints immediately, then offer
    /// each remaining physical copy for the printed ability price.
    fn offer_revealed_stack(&mut self, count: u8, fee: i16, free: fn(PrintId) -> bool) -> Result;
    fn context(&self) -> Context;
    fn flip(&mut self) -> Result<u8>;
    /// Counters held on the source are separate from the Corp's publicity.
    fn change_bad_publicity_counters(&mut self, delta: i16, after: Option<AfterCounters>)
    -> Result;
    /// Read the source's current location after intervening effects.
    fn in_unprotected_root(&self) -> bool;
    fn in_rig(&self) -> bool;
    /// Queue a sequence in printed order under this source and controller.
    /// Each instruction and its reactions finish before the next starts.
    fn queue(&mut self, effects: &[Effect]) -> Result;
    fn trash_to(&mut self, effects: &[Effect]) -> Result;
    fn damage(&mut self, amount: usize, kind: Damage) -> Result;
    /// The specified player paid to prevent a hit on this card before it
    /// opened a damage window. Only the successful payment branch calls this.
    fn prevented_damage(&mut self, payer: Side, amount: usize, kind: Damage) -> Result;
    fn damage_with_bonus(&mut self, formula: DamageFormula, kind: Damage) -> Result;
    /// Repeat after all reactions only if the named print was lost to this batch.
    fn damage_and_repeat_on_hit(&mut self, amount: usize, kind: Damage, named: PrintId) -> Result;
    fn reveal_source(&mut self) -> Result;
    fn announce_type(&mut self, kind: Kind);
    /// Reveal and add the top card of the stack to the grip without drawing.
    fn reveal_stack_to_grip(&mut self) -> Result<Option<PrintId>>;
    /// Set the physical R&D access aside until the run ends, or bottom it
    /// immediately outside a run. Another reaction may have moved it first.
    fn defer_accessed_rd(&mut self) -> bool;
    /// A public reveal returns the physical copy for further instructions.
    /// This is a resolution action, never a fact visible when building an offer.
    fn reveal_top(&mut self, side: Side, by: RevealBy) -> Option<(u32, PrintId)>;
    /// Damage points taken by the Runner this turn, including bonuses.
    fn damage_taken(&self) -> u16;
    /// Resolve a fixed batch without revealing the order of the remaining deck.
    fn trash_top(&mut self, deck: Side, by: Side, count: u16) -> Result;
    fn trash(&mut self, uid: u32) -> Result;
    fn trash_source(&mut self) -> Result;
    /// Capture the current host installation before the attachment leaves play.
    /// Resolves after the current instruction and any reactions it produces.
    fn queue_on_host(&mut self, effect: fn(u32) -> Effect) -> Result<bool>;
    /// Reveal and consume the hidden choice even if its consequence is skipped.
    fn reveal_central(&mut self) -> Option<crate::Central>;
    fn running_on(&self, central: crate::Central) -> bool;
    fn rehost_inward(&mut self) -> Result<crate::ice::HostMovement>;
    fn trash_random_grip(&mut self) -> Result;
    fn trash_random_grip_by(&mut self, by: Side) -> Result;
    /// Snapshot the attacked server at resolution, then apply one trash batch.
    fn trash_attacked_root(&mut self) -> Result;
    fn tag(&mut self, count: u16) -> Result;
    fn unpreventable_tag(&mut self, count: u8) -> Result;
    fn remove_all_tags(&mut self) -> Result;
    fn spend_advancement(&mut self, count: u8) -> Result;
    /// Remove the physical counters on this source, excluding virtual bonuses.
    fn clear_advancements(&mut self) -> Result;
    fn gain_clicks(&mut self, side: Side, count: u8) -> Result;
    fn lose_clicks(&mut self, side: Side, count: u8) -> Result;
    fn count(&self, what: Count) -> i16;
    fn other_scored_copy(&self) -> bool;
    fn gain(&mut self, side: Side, amount: i16) -> Result;
    fn change_next_clicks(&mut self, delta: i16) -> Result;
    /// A loss after the opening paid window triggers click-loss reactions.
    fn lose_clicks_at_start(&mut self, side: Side, count: u8) -> Result;
    fn prevent_scoring_this_turn(&mut self);
    fn prevent_advance_this_turn(&mut self);
    fn skip_discard_this_turn(&mut self);
    fn shuffle_hq_into_rd(&mut self);
    fn shuffle_source_into_deck(&mut self) -> Result;
    /// Prevent another run on this server this turn. Returns whether the run succeeded.
    fn block_attacked_server(&mut self) -> Result<bool>;
    fn shuffle_self_into_rd(&mut self) -> Result;
    fn forfeit_self(&mut self) -> Result;
    fn trash_resource_subtypes(&mut self, subtypes: &[&str]) -> Result {
        self.trash_runner_type(trace7_catalog::Kind::Resource, subtypes)
    }
    /// Trash the matching faceup rig cards and, if requested, the grip as
    /// a single batch. The selected copies are fixed before protection.
    fn trash_runner_cards(&mut self, grip: bool, installed: fn(PrintId) -> bool) -> Result;
    fn trash_runner_type(&mut self, kind: trace7_catalog::Kind, subtypes: &[&str]) -> Result;
    fn mark_scored_this_turn(&mut self, pending: bool) -> Result;
    fn add_to_score(&mut self, side: Side, points: i16) -> Result;
    fn scored_victory(
        &mut self,
        side: Side,
        count: usize,
        matches: fn(PrintId) -> bool,
        reason: &'static str,
    );
    /// Establish the printed score-area balance, including on a steal.
    fn load_agenda_counters(&mut self, side: Side, amount: i16) -> Result;
    /// Place additional counters as an independent effect.
    fn add_agenda_counters(&mut self, side: Side, count: i16) -> Result;
    /// Set the counter balance from the score-time excess. A printed
    /// threshold takes precedence over the game's modified requirement.
    fn set_excess_counters(&mut self) -> Result;
    fn add_counters_to_agendas(&mut self, side: Side, count: u8) -> Result;
    fn remove_agenda_counters(&mut self, side: Side, count: i16) -> Result;
    /// Paying a counter cost also activates income effects for the scored card's owner.
    fn spend_agenda_counters(&mut self, count: u8) -> Result;
    fn remove_from_heap(&mut self, named: Option<PrintId>);
    /// Shuffle without exposing the order. The physical top card is
    /// returned only when the printed effects need its value.
    fn shuffle_and_top(&mut self, side: Side) -> Option<PrintId>;
    /// Peek privately and leave the deck unchanged.
    fn runner_look(&mut self, owner: Side) -> Option<(u32, PrintId)>;
    fn lose_credits(&mut self, side: Side, amount: i16) -> i16;
    /// Pay out only the amount actually lost, retaining its cause across
    /// any intervening instructions and prevention windows.
    fn credit_transfer(&mut self, terms: crate::economy::Transfer) -> Result;
    fn switch_identity(&mut self, id: PrintId) -> Result;
    fn remove_from_game(&mut self, reason: crate::Removal) -> Result;
    fn change_ice_strength(&mut self, delta: i16) -> Result;
    fn return_to_hand(&mut self) -> Result;
    fn advance_source(&mut self, count: i16) -> Result;
    fn protect_title(&mut self) -> Result;
    fn mark_used(&mut self) -> Result;
    /// A free install still opens the normal replacement and on-install windows.
    fn install_on_attacked_server(&mut self, uid: u32, depth: usize) -> Result;
    fn approached_ice(&self) -> bool;
    fn jack_out(&mut self) -> Result;
    fn claim_first_advance(&mut self) -> bool;
    fn change_virus(&mut self, amount: i16) -> Result;
    /// Remove a physical counter from this copy. Shared counters cannot substitute.
    fn take_local_virus(&mut self) -> bool;
    fn grant_approached_row(&mut self) -> Result;
    /// The source gains this many copies of its extra row for this run.
    fn grant_self_rows(&mut self, count: usize) -> Result;
    fn add_run_strength(&mut self, amount: i16) -> Result;
    fn remember_encountered_ice(&mut self) -> Result;
    fn encountered_strength(&self) -> Option<i16>;
    fn trash_encountered_ice(&mut self) -> Result;
    fn return_encountered_ice(&mut self) -> Result;
    fn prevent_run_end(&mut self) -> Result;
    fn skip_next_subroutines(&mut self, count: u8) -> Result;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Damage {
    Net,
    Core,
    Meat,
}

/// Printed damage before increases or prevention. The eventual hit may
/// differ and the source may have moved by the time it resolves.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DamageFormula {
    pub base: usize,
    pub bonus: usize,
    pub reason: DamageBonus,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DamageBonus {
    Advancement,
}

/// Only the cards trashed by one damage event. Most hits fit inline.
#[derive(Default)]
pub struct DamageReport {
    pub trashed: smallvec::SmallVec<[PrintId; 4]>,
}

impl DamageReport {
    pub fn hit(&self, named: PrintId) -> bool {
        self.trashed.contains(&named)
    }
}

#[derive(Clone, Copy)]
pub enum Naming {
    Agenda,
    Archives,
    ArchivesExceptSource,
    Side(Side),
    Heap,
}

impl Naming {
    pub fn name(self) -> &'static str {
        match self {
            Self::Side(side) => side.name(),
            Self::Agenda => "agenda",
            Self::Heap => "heap",
            Self::Archives | Self::ArchivesExceptSource => "archives",
        }
    }
}

impl Decision {
    pub(crate) fn runner_offer(question: Text, yes: Branch) -> Self {
        Self::Choose(Choice {
            side: Side::Runner,
            prompt: Prompt::Message(question),
            yes,
            no: Branch::pass(Label::Answer),
        })
    }
}

/// Information available to a card filtering copies in its owner's hand.
/// The copy identifier is passed only to the validated continuation.
pub struct HandCard {
    pub print: PrintId,
    pub can_install_at_attacked_server: bool,
}

// A handler returns one transient decision by value. Keeping its two branches
// inline avoids an allocation each time a window is previewed or rechecked.
#[expect(clippy::large_enum_variant)]
pub enum Decision {
    Done,
    AssignServer,
    FromHand {
        prompt: &'static str,
        eligible: fn(HandCard) -> bool,
        optional: bool,
        then: fn(&mut dyn Actions, u32) -> Result,
    },
    Apply(Handler),
    Ice(crate::ice::Instruction),
    Queue(BuildSteps),
    Income(crate::economy::Income),
    Impact(crate::combat::Impact),
    Choose(Choice),
    ScaledDamage(crate::combat::ScaledDamage),
    /// Choose a type from an ordered list. Use the source's title for
    /// prompts without their own text.
    CardType {
        kinds: &'static [Kind],
        prompt: Option<&'static str>,
        then: Answer<Kind>,
    },
    /// A public design from this game's pinned pool. An empty menu resolves
    /// immediately, so the card can still pay its remove-from-game cost.
    Identity {
        eligible: fn(PrintId, PrintId) -> bool,
        prompt: &'static str,
        /// Sorted identities are labels, not print pickers.
        sort: bool,
        then: fn(&mut dyn Actions, Option<PrintId>) -> Result,
    },
    Name {
        /// Highlights likely names. Eligibility comes from the pinned pool.
        hint: Naming,
        historical: bool,
        then: fn(&mut dyn Actions, PrintId) -> Result,
    },
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Price {
    pub credits: i16,
    pub clicks: u8,
    /// Hosted counters belong to this ability's source. Other cards
    /// cannot pay them, even if they share a credit account.
    pub power: u8,
}

impl Price {
    pub fn affordable(self, clicks: i64, credits: i64, power: i64) -> bool {
        self.credits >= 0
            && credits >= i64::from(self.credits)
            && clicks >= i64::from(self.clicks)
            && power >= i64::from(self.power)
    }

    pub const fn credits(credits: i16) -> Self {
        Self {
            credits,
            clicks: 0,
            power: 0,
        }
    }
}

pub struct Choice {
    pub side: Side,
    pub prompt: Prompt,
    pub yes: Branch,
    pub no: Branch,
}

impl Choice {
    /// The question can disclose a private subject even before either
    /// branch is selected. The caption itself never grants visibility.
    pub fn inspects_top_rd(&self) -> bool {
        matches!(self.prompt, Prompt::TopRd(_))
    }

    pub(crate) fn runner_steps(question: Text, effects: &'static [Effect]) -> Self {
        Self {
            side: Side::Runner,
            prompt: Prompt::Message(question),
            yes: Branch::steps(Label::Answer, effects),
            no: Branch::steps(Label::Answer, &[]),
        }
    }

    pub fn branch(&self, yes: bool) -> &Branch {
        if yes { &self.yes } else { &self.no }
    }

    /// For evaluating the two outcomes only. A printed click price is paid
    /// on commitment, while prevention can itself cause a loss of clicks.
    pub fn clicks_to_avoid_damage(&self) -> Option<(u8, Damage, u8)> {
        let Body::Impact(crate::combat::Impact::Damage(kind, amount)) = self.no.body else {
            return None;
        };
        let amount = u8::try_from(amount).ok()?;
        if self.side != Side::Runner || !self.no.is_free() || amount == 0 {
            return None;
        }
        let clicks = match &self.yes.body {
            Body::Pass
                if matches!(self.yes.payment, Payment::Ordinary)
                    && self.yes.price.credits == 0
                    && self.yes.price.power == 0 =>
            {
                self.yes.price.clicks
            }
            Body::Instructions(steps)
                if self.yes.is_free()
                    && matches!(steps.as_ref(), [Effect::LoseClicks(Side::Runner, _)]) =>
            {
                self.yes.click_loss()
            }
            Body::Immediate {
                immediate:
                    Immediate::PreventDamage {
                        kind: prevented,
                        amount: n,
                        ..
                    },
                then,
            } if self.yes.is_free() && then.is_empty() && (*prevented, *n) == (kind, amount) => {
                self.yes.click_loss()
            }
            _ => return None,
        };
        (clicks > 0).then_some((clicks, kind, amount))
    }
}

/// How a choice is funded and what the player is paying to avoid.
/// The choice's printed terms apply independently of the localized prompt.
#[derive(Clone, Copy, serde::Serialize)]
pub enum Payment {
    Ordinary,
    Ability,
    ForfeitSelf,
    AvoidDamage { kind: Damage, amount: u8 },
    RevealAndTrashRandomHq(u16),
}

/// The purpose can inform policy and identify a portable answer whether
/// the player sees Yes/No or a custom verb.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Confirmation {
    Optional,
    Draw,
    Forfeit,
    Purge,
    AccessLimit,
}

impl Confirmation {
    pub fn key(self) -> &'static str {
        match self {
            Self::Optional => "optional",
            Self::Draw => "draw",
            Self::Forfeit => "forfeit",
            Self::Purge => "purge",
            Self::AccessLimit => "accessLimit",
        }
    }

    pub(crate) fn caption(self, text: Text) -> BranchChoice {
        BranchChoice::Purpose(self, Some(text))
    }
}

impl From<Confirmation> for BranchChoice {
    fn from(purpose: Confirmation) -> Self {
        Self::Purpose(purpose, None)
    }
}

/// What the player commits to. A confirmation can have a stable name
/// for replay and still be answered with Yes or No. Printed alternatives
/// are selected by their own identifier regardless of the current wording.
#[derive(Clone, Copy)]
pub enum BranchChoice {
    Confirm {
        label: Label,
        name: Option<&'static str>,
    },
    Purpose(Confirmation, Option<Text>),
    Pay {
        show_effect: bool,
    },
    TakeTags(u8),
    Mode {
        id: &'static str,
        label: Text,
        terms: Option<&'static ModeTerms>,
    },
    EndRun(Text),
    Tag,
}

impl From<Label> for BranchChoice {
    fn from(label: Label) -> Self {
        Self::Confirm { label, name: None }
    }
}

impl BranchChoice {
    pub(crate) fn named(name: &'static str, label: Label) -> Self {
        Self::Confirm {
            label,
            name: Some(name),
        }
    }
}

pub struct Branch {
    pub choice: BranchChoice,
    pub price: Price,
    pub payment: Payment,
    body: Body,
}

/// Keep fixed instructions available as data, including the boundary between
/// a paid cost and the effects that still have to resolve after an interruption.
#[derive(serde::Serialize)]
#[serde(untagged)]
enum Body {
    Pass,
    Instructions(Cow<'static, [Effect]>),
    TrashTo(Cow<'static, [Effect]>),
    Immediate {
        immediate: Immediate,
        then: Cow<'static, [Effect]>,
    },
    RevealThen {
        reveal_then: &'static [Effect],
    },
    SharedIncome {
        each: i16,
    },
    Impact(crate::combat::Impact),
    RemoveThen {
        remove: crate::Removal,
        then: crate::combat::Impact,
    },
    Overflow {
        #[serde(skip)]
        reason: &'static str,
    },
}

impl crate::Definition {
    pub fn shared_income(&self) -> Option<i16> {
        let choice = self.optional_choice(Event::Played, Default::default())?;
        match choice.yes.body {
            Body::SharedIncome { each } if choice.side == Side::Corp => Some(each),
            _ => None,
        }
    }

    /// Only the controller choosing to reveal this installation gets its reward.
    pub fn outside_hq_reward(&self) -> Option<(i64, i64)> {
        use crate::{CorpEffect::Orders, Orders::PlaceAnywhere};
        let choice = self.optional_choice(Event::InstalledOutsideHq, Default::default())?;
        match choice.yes.body {
            Body::RevealThen {
                reveal_then:
                    [
                        Effect::Corp(Orders(PlaceAnywhere(n))),
                        Effect::Gain(credits),
                    ],
            } if choice.side == Side::Corp => Some((i64::from(*n), i64::from(*credits))),
            _ => None,
        }
    }
}

impl Branch {
    /// A consequence of resolving this branch, independent of the cost of
    /// choosing it. In particular a loss never makes this branch unaffordable.
    pub fn click_loss(&self) -> u8 {
        if let Some([Effect::LoseClicks(Side::Runner, clicks)]) = self.instructions() {
            return *clicks;
        }
        match self.body {
            Body::Immediate {
                immediate: Immediate::PreventDamage { clicks, .. },
                ..
            } => clicks,
            _ => 0,
        }
    }

    pub fn is_free(&self) -> bool {
        matches!(self.payment, Payment::Ordinary) && self.price.affordable(0, 0, 0)
    }

    /// Declining an optional instruction costs nothing and does nothing.
    /// A branch without a list of instructions can still have an immediate
    /// effect, such as revealing a card or marking an activation used.
    pub fn is_free_pass(&self) -> bool {
        self.is_free()
            && (matches!(self.body, Body::Pass)
                || matches!(&self.body, Body::Instructions(steps) if steps.is_empty()))
    }

    pub(crate) fn reveal_then(effects: &'static [Effect]) -> Self {
        Self::with_body(
            Label::Answer,
            Body::RevealThen {
                reveal_then: effects,
            },
        )
    }

    /// Equal payments are made in printed order, even if a player cannot
    /// gain credits. Neither side's receipt determines the other's amount.
    pub(crate) fn share_credits(purpose: Confirmation, each: i16) -> Self {
        Self::with_body(purpose, Body::SharedIncome { each })
    }

    pub(crate) fn impact(choice: impl Into<BranchChoice>, impact: crate::combat::Impact) -> Self {
        Self::with_body(choice, Body::Impact(impact))
    }

    pub(crate) fn remove_then(
        choice: impl Into<BranchChoice>,
        reason: crate::Removal,
        impact: crate::combat::Impact,
    ) -> Self {
        Self::with_body(
            choice,
            Body::RemoveThen {
                remove: reason,
                then: impact,
            },
        )
    }

    pub fn pass(choice: impl Into<BranchChoice>) -> Self {
        Self::with_body(choice, Body::Pass)
    }

    pub(crate) fn overflow(choice: impl Into<BranchChoice>, reason: &'static str) -> Self {
        Self::with_body(choice, Body::Overflow { reason })
    }

    pub(crate) fn immediate(choice: impl Into<BranchChoice>, immediate: Immediate) -> Self {
        Self::before(choice, immediate, &[])
    }

    /// Preserve the timing of a synchronous operation (e.g. marking the
    /// activation used) followed by instructions below payment reactions.
    pub(crate) fn before(
        choice: impl Into<BranchChoice>,
        immediate: Immediate,
        then: &'static [Effect],
    ) -> Self {
        Self::with_body(
            choice,
            Body::Immediate {
                immediate,
                then: Cow::Borrowed(then),
            },
        )
    }

    pub(crate) fn before_resolved<const N: usize>(
        choice: impl Into<BranchChoice>,
        immediate: Immediate,
        then: [Effect; N],
    ) -> Self {
        Self::with_body(
            choice,
            Body::Immediate {
                immediate,
                then: Cow::Owned(then.into()),
            },
        )
    }

    /// A conditional "you may trash this to..." pays a nested cost.
    /// Keep the original instruction sequence for signed answers and
    /// forecasts. Only the tail is still due after accepting the cost.
    pub(crate) fn trash_to(label: Label, then: Effect) -> Self {
        let steps = vec![Effect::TrashSourceAsCost, then];
        Self::with_body(label, Body::TrashTo(steps.into()))
    }

    pub fn steps(choice: impl Into<BranchChoice>, effects: &'static [Effect]) -> Self {
        Self::with_body(choice, Body::Instructions(Cow::Borrowed(effects)))
    }

    /// Preserve values known only when the choice opens, such as which
    /// copy is being encountered. Static branches need no heap allocation.
    pub fn resolved_steps<const N: usize>(
        choice: impl Into<BranchChoice>,
        effects: [Effect; N],
    ) -> Self {
        Self::with_body(choice, Body::Instructions(Cow::Owned(effects.into())))
    }

    /// Bind the instructions to the actual copies before paying. The
    /// payment and its reactions resolve ahead of these queued steps.
    pub fn forfeiting_self<const N: usize>(
        choice: impl Into<BranchChoice>,
        effects: [Effect; N],
    ) -> Self {
        let mut branch = Self::resolved_steps(choice, effects);
        branch.payment = Payment::ForfeitSelf;
        branch
    }

    fn with_body(choice: impl Into<BranchChoice>, body: Body) -> Self {
        Self {
            choice: choice.into(),
            price: Price::default(),
            payment: Payment::Ordinary,
            body,
        }
    }

    /// A stable identifier for an answer with a caption-only public label.
    /// The identifier binds signed terms and is independent of translation.
    pub fn named_choice(id: &'static str, caption: Text, effects: &'static [Effect]) -> Self {
        Self::steps(BranchChoice::named(id, Label::Choice(caption)), effects)
    }

    pub fn mode(&self) -> Option<&'static str> {
        match self.choice {
            BranchChoice::Confirm { name, .. } => name,
            BranchChoice::Mode { id, .. } => Some(id),
            BranchChoice::Tag
            | BranchChoice::EndRun(_)
            | BranchChoice::TakeTags(_)
            | BranchChoice::Pay { .. }
            | BranchChoice::Purpose(..) => None,
        }
    }

    /// The resolution data itself is the answer contract. Keep the
    /// historical signed spelling of a source-power debit on a sequence.
    pub fn contract(mut self, side: Side) -> impl serde::Serialize {
        if let Body::Instructions(effects) = &mut self.body
            && self.price.power > 0
        {
            let n = -i16::from(self.price.power);
            let spend = match side {
                Side::Corp => Effect::Corp(crate::CorpEffect::ChangePower(n)),
                Side::Runner => Effect::Runner(crate::RunnerEffect::Power(n)),
            };
            effects.to_mut().insert(0, spend);
        }
        (
            self.mode(),
            self.price.credits,
            self.price.clicks,
            self.payment,
            self.body,
        )
    }

    /// A recording rebinds physical subjects through the author's visible
    /// print and location. Static text cannot capture a table handle. Audit
    /// computed steps explicitly so adding a new one cannot leak an ID.
    pub fn portable_contract<P: serde::Serialize>(
        mut self,
        side: Side,
        visible: impl Fn(u32) -> Option<P>,
    ) -> Option<impl serde::Serialize> {
        use crate::{CorpEffect, RunnerEffect, orders::Batch};
        let mut subjects = Vec::new();
        if let Body::Instructions(Cow::Owned(steps))
        | Body::TrashTo(Cow::Owned(steps))
        | Body::Immediate {
            then: Cow::Owned(steps),
            ..
        } = &mut self.body
        {
            for effect in steps {
                match effect {
                    Effect::ReturnFromScore { uid, .. }
                    | Effect::TrashBrokenIce(uid)
                    | Effect::DerezTarget(uid) => {
                        subjects.push(visible(*uid)?);
                        *uid = 0;
                    }
                    Effect::TrashSelf
                    | Effect::TrashSourceAsCost
                    | Effect::RemoveFromRig
                    | Effect::Damage(..)
                    | Effect::Gain(_)
                    | Effect::GainFor(..)
                    | Effect::Predict(crate::selection::Prediction::NameClass)
                    | Effect::BadPublicity(_)
                    | Effect::Tag(_)
                    | Effect::Corp(
                        CorpEffect::LoseRunnerCredits(_)
                        | CorpEffect::Batch(Batch::ShuffleRig(_) | Batch::TrashInstalledKind { .. }),
                    )
                    | Effect::Runner(
                        RunnerEffect::AddEncounterSubtype(_)
                        | RunnerEffect::BoardTarget
                        | RunnerEffect::JackOut,
                    ) => {}
                    _ => return None,
                }
            }
        }
        Some((self.contract(side), subjects))
    }

    pub fn immediate_impact(&self) -> Option<crate::combat::Impact> {
        match self.body {
            Body::Impact(impact) | Body::RemoveThen { then: impact, .. } => Some(impact),
            _ => None,
        }
    }

    pub fn instructions(&self) -> Option<&[Effect]> {
        match &self.body {
            Body::Instructions(effects) | Body::TrashTo(effects) => Some(effects),
            _ => None,
        }
    }

    /// Called by the rules after validating the answer and paying its price.
    pub fn resolve(&self, actions: &mut dyn Actions) -> Result {
        match &self.body {
            Body::Instructions(effects) => actions.queue(effects),
            Body::TrashTo(steps) => actions.trash_to(&steps[1..]),
            Body::RevealThen {
                reveal_then: effects,
            } => {
                actions.reveal_source()?;
                actions.queue(effects)
            }
            Body::Pass => Ok(()),
            Body::Overflow { reason } => Err(reason),
            Body::Immediate { immediate, then } => {
                immediate.apply(actions)?;
                if !then.is_empty() {
                    actions.queue(then)?;
                }
                Ok(())
            }
            Body::Impact(impact) => impact.apply(actions),
            Body::RemoveThen { remove, then } => {
                actions.remove_from_game(*remove)?;
                then.apply(actions)
            }
            Body::SharedIncome { each } => {
                actions.gain(Side::Runner, *each)?;
                actions.gain(Side::Corp, *each)
            }
        }
    }

    /// This source is using an ability, so eligible recurring credits apply.
    pub fn paying_ability(mut self, amount: i16) -> Self {
        self.payment = Payment::Ability;
        self.price.credits = amount;
        self
    }

    pub(crate) fn spending_power(mut self, power: u8) -> Self {
        self.price.power = power;
        self
    }

    pub fn avoiding_damage(mut self, kind: Damage, amount: u8) -> Self {
        self.payment = Payment::AvoidDamage { kind, amount };
        self
    }

    pub fn revealing_and_trashing_hq(mut self, amount: u16) -> Self {
        self.payment = Payment::RevealAndTrashRandomHq(amount);
        self
    }

    pub fn ability_payment(&self) -> bool {
        matches!(self.payment, Payment::Ability)
    }

    pub fn paying(mut self, price: Price) -> Self {
        self.price = price;
        self
    }
}

pub enum ModeWarning {
    Draw(u8),
    Message(Text),
}

pub enum Prompt {
    AccessedCard,
    /// Only the Corp may see the top card for this question.
    TopRd(&'static str),
    /// Display both labeled branches with any warnings in choice order.
    OneMode([Option<ModeWarning>; 2]),
    Message(Text),
    NumberAndSource(&'static str, usize),
    CardAndSource(&'static str, PrintId),
    SourceAndCard(&'static str, PrintId),
    MessageAndSource(&'static str, Text),
    PayToTrigger,
    Source,
}

#[derive(Clone, Copy)]
pub enum Label {
    Answer,
    AnswerWith(Text),
    AnswerEffect(Text),
    AnswerWithDetail {
        effect: Text,
        detail: Text,
    },
    PreventForClicks {
        clicks: u8,
        kind: Damage,
        amount: u8,
    },
    /// The affirmative button names the cost and also previews the effect.
    ConfirmCost {
        effect: Text,
        cost: Text,
    },
    AnswerTerms {
        effect: &'static Text,
        cost: &'static Text,
    },
    Choice(Text),
    Described(Text, &'static ModeTerms),
    /// Only the preview uses this label. The trigger declares eligibility.
    Preview(Text),
    Prevent(Damage, u8),
}

pub struct ModeTerms {
    pub effect: Text,
    pub detail: Detail,
    pub credit_gain: bool,
    pub damage: Option<(Damage, u8)>,
}

pub enum Detail {
    Text(Text),
    Count(&'static str, i16),
}

pub fn paid_trigger(side: Side, credits: i16, yes: Branch) -> Decision {
    Decision::Choose(Choice {
        side,
        prompt: Prompt::PayToTrigger,
        yes: yes.paying(Price::credits(credits)),
        no: Branch::pass(Confirmation::Optional),
    })
}
