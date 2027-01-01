//! Printed subroutines and icebreaker characteristics.
use crate::{
    Effect,
    behavior::{Damage, DamageReport, Stats},
};
use serde::{Deserialize, Serialize};
use trace7_catalog::{Kind, Side};

mod trigger;
pub use trigger::{EncounterRows, Instruction};

#[derive(Clone, Copy, Debug)]
pub struct PowerPurchase {
    pub prompt: &'static str,
    pub suggest: fn(&Budget, &mut dyn Iterator<Item = Defense>) -> Option<i16>,
}

pub struct Budget {
    pub credits: i16,
    pub strength: i16,
    pub power: i16,
}

pub struct Defense {
    pub current: bool,
    pub strength: i16,
    pub rows: usize,
}

/// An installed source may replace every unbroken subroutine of the
/// first encounter at a chosen server. Selection expires at the turn boundary.
#[derive(Debug)]
pub struct Assignment {
    pub prompt: &'static str,
    pub preview: &'static str,
    pub alias: &'static str,
    pub label: &'static str,
    pub replacement: &'static str,
    pub net: u8,
}

/// Public state of one installed copy. An absent successor means that
/// payment removes this copy, including any other way to pay with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct BypassSource {
    pub power: i64,
    pub used: bool,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct BypassPayment {
    pub power: u8,
    pub after: Option<BypassSource>,
}

impl BypassPayment {
    pub const REMOVE: Self = Self {
        power: 0,
        after: None,
    };
}

#[derive(Clone, Copy, Debug)]
pub struct BypassContext {
    pub source: BypassSource,
    pub threat: i64,
    pub strength: Option<i64>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BypassQuote {
    pub spend: Option<BypassPayment>,
    pub remove: Option<BypassPayment>,
}

impl BypassQuote {
    pub fn available(self) -> bool {
        self.spend.is_some() || self.remove.is_some()
    }

    pub fn last_power(self) -> bool {
        self.spend.is_some_and(|payment| payment.after.is_none())
    }
}

/// Only opt in where declining the prompt has no other effect.
#[derive(Clone, Copy, Debug)]
pub enum JointDecline {
    Plain,
    Quoted(fn(BypassQuote) -> crate::ability::Text),
}

#[derive(Clone, Copy, Debug)]
pub struct Bypass {
    pub decline: Option<JointDecline>,
    pub subtypes: &'static [&'static str],
    pub target: BypassTarget,
    pub once: bool,
    pub cost: BypassCost,
    pub prompt: BypassPrompt,
}

#[derive(Clone, Copy, Debug)]
pub enum BypassTarget {
    CorpCreditsAtLeast(i16),
    Any,
    ChosenIce,
    HostExcept(Class),
    MarkedServer,
}

#[derive(Clone, Copy, Debug)]
pub enum BypassCost {
    /// A nested cost in the encounter instruction (CR 1.16.11).
    Trash,
    PerSubroutine(i16),
    Alternatives(fn(BypassContext) -> BypassQuote),
    Power(u8),
    Stealth(i16),
}

impl Bypass {
    /// A route forecast has no host, mark or prior choice to authorize a
    /// restricted bypass. Only quote modes whose entire scope is supplied.
    pub fn route_quote(self, cx: BypassContext) -> Option<BypassQuote> {
        match self.cost {
            BypassCost::Alternatives(quote)
                if matches!(self.target, BypassTarget::Any)
                    && !self.once
                    && self.subtypes.is_empty() =>
            {
                Some(quote(cx))
            }
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum BypassPrompt {
    Source(&'static str),
    Question(&'static str),
    Ice(&'static str),
    AmountAndIce(&'static str),
}

/// A printed bonus determined by the destination or advancement. Both live
/// encounters and hypothetical installs can evaluate it without a board.
#[derive(Clone, Copy, Debug)]
pub enum Protection {
    Remote(i16),
    Server(&'static str, i16),
    Advanced { threshold: i16, bonus: i16 },
}

impl Protection {
    pub fn awaiting_advancement(self, advancement: i16) -> Option<bool> {
        match self {
            Self::Advanced { threshold, .. } => Some(advancement < threshold),
            _ => None,
        }
    }

    pub fn bonus(self, server: Option<&str>, advancement: impl FnOnce() -> i16) -> i16 {
        match self {
            Self::Remote(n) if server.is_some_and(|id| !matches!(id, "hq" | "rd" | "archives")) => {
                n
            }
            Self::Server(id, n) if server == Some(id) => n,
            Self::Advanced { bonus, .. }
                if self.awaiting_advancement(advancement()) == Some(false) =>
            {
                bonus
            }
            _ => 0,
        }
    }
}

/// A turn-long restriction on the Runner's use of printed ice abilities.
/// Resolve the subtype on the current target, including temporary grants.
#[derive(Clone, Copy, Debug)]
pub struct PrintedAbilityLock {
    pub subtype: &'static str,
    pub label: &'static str,
    pub prompt: &'static str,
    pub effect: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct EncounterDrain {
    pub advancement: u8,
    pub credits: i16,
}

impl EncounterDrain {
    pub fn offered(self, counters: usize) -> bool {
        counters >= usize::from(self.advancement)
    }
}

impl crate::Modifier {
    /// Printed restrictions count virtual advancement, unlike counter
    /// costs. Resolve the server and modifiers only when this text needs them.
    pub fn forbids_ai_break(&self, advancement: impl FnOnce() -> i16) -> bool {
        matches!(*self, Self::NoAiBreak(n) if advancement() >= i16::from(n))
    }

    pub fn printed_break_limit(
        &self,
        advancement: impl FnOnce() -> i16,
        hq: impl FnOnce() -> bool,
    ) -> Option<usize> {
        match *self {
            Self::LimitHqBreaks(n) if hq() => Some(usize::from(n)),
            Self::LimitPrintedBreaks {
                limit,
                advancement: threshold,
            } if advancement() >= i16::from(threshold) => Some(usize::from(limit)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ice {
    /// Mandatory effect of encountering this ice at its effective advancement.
    /// This does not depend on any subroutine firing.
    pub encounter_impact: Option<fn(usize) -> Option<crate::combat::Impact>>,
    pub encounter_drain: Option<EncounterDrain>,
    pub paid_lock: Option<PrintedAbilityLock>,
    pub alternatives: &'static [Alternative],
    pub subs: &'static [Subroutine],
    /// A definition of X printed outside the subroutines. Copying a row
    /// leaves that definition behind on its original ice.
    pub printed_x: Option<fn(&dyn Strength) -> i16>,
    /// Damage from this ice's subroutines can cause a second hit when the
    /// first trashes the chosen type, including granted and replaced rows.
    pub chosen_damage: Option<(Damage, u8)>,
    /// Remove printed rows from the end before applying granted rows.
    pub lose_rows: Option<fn(&dyn Strength) -> usize>,
    pub extra: Option<ExtraRows>,
    pub rez_adjustment: Option<fn(&dyn crate::rez::Context) -> i16>,
    /// For ice whose strength depends on the protected server, emit a
    /// localized explanation even when the current adjustment is zero.
    pub server_label: Option<fn(i16) -> &'static str>,
    /// Zero disables the Runner's click-to-break ability.
    pub break_clicks: u8,
    pub break_count: u8,
}

/// A printed ability that pays for breaking the ice's own subroutines.
/// This governs the printed terms. The encounter separately checks live
/// targets, suppression, ability locks and available funds.
#[derive(Clone, Copy, Debug)]
pub enum PrintedBreak {
    Clicks { cost: u8, count: u8 },
    Credits { cost: i16, untagged: bool },
}

impl PrintedBreak {
    pub fn permitted(self, tagged: impl FnOnce() -> bool) -> bool {
        !matches!(self, Self::Credits { untagged: true, .. }) || !tagged()
    }

    /// Total clicks and credits for a specific set of unresolved rows.
    pub fn price(self, rows: usize) -> (i64, i64) {
        match self {
            Self::Clicks { cost, count } => (
                rows.div_ceil(usize::from(count.max(1))) as i64 * i64::from(cost),
                0,
            ),
            Self::Credits { cost, .. } => (0, rows as i64 * i64::from(cost)),
        }
    }
}

impl crate::Definition {
    pub fn printed_break(&self) -> Option<PrintedBreak> {
        use crate::Modifier;
        let ice = self.ice?;
        if ice.break_clicks > 0 {
            return Some(PrintedBreak::Clicks {
                cost: ice.break_clicks,
                count: ice.break_count.max(1),
            });
        }
        self.modifiers.iter().find_map(|m| match *m {
            Modifier::BreakWithCredits(cost) => Some(PrintedBreak::Credits {
                cost,
                untagged: self.modifiers.contains(&Modifier::BreakWhileUntagged),
            }),
            _ => None,
        })
    }
}

/// Public facts of an installed card affected by a continuous rig ability.
/// The host and server relationships refer to the source of that ability.
#[derive(Clone, Copy)]
pub struct StrengthTarget {
    pub encountered: bool,
    pub card: &'static trace7_catalog::Card,
    pub host: bool,
    pub hosted: bool,
    pub protects_host_server: bool,
    pub viruses: i16,
}

/// Geometry of ice cards only. Positions are zero-based, innermost first.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub server: usize,
    pub central: bool,
    pub index: usize,
    pub outermost: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostMovement {
    NoHost,
    Moved,
    Blocked,
}

#[derive(Clone, Copy, Debug)]
pub enum IceHost {
    Hosted,
    Protecting(Site),
}

impl IceHost {
    pub fn position(self) -> Option<Site> {
        match self {
            Self::Hosted => None,
            Self::Protecting(position) => Some(position),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct HostMove {
    /// Only a program without an ice host starts at None.
    pub from: Option<IceHost>,
    pub to: IceHost,
    pub occupied: bool,
}

impl HostMove {
    /// Adjacency and alignment compare two protective positions.
    pub fn positions(self) -> Option<(Site, Site)> {
        Some((self.from?.position()?, self.to.position()?))
    }
}

/// Read public facts on demand. Computing a counter bonus needs no
/// traversal of the rig, heap or servers.
pub trait Strength {
    fn printed_x(&self) -> i16;
    fn advancement(&self) -> i16;
    fn viruses(&self) -> i16;
    fn power(&self) -> i16;
    fn installed_this_turn(&self) -> bool;
    fn run_event(&self) -> bool;
    fn used_this_turn(&self) -> bool;
    fn core(&self) -> i16;
    fn icebreakers(&self) -> i16;
    fn unused_memory(&self) -> i16;
    fn heap_subtype(&self, subtype: &str) -> i16;
    fn only_ice(&self) -> bool;
    fn server_name(&self) -> Option<&str>;
    fn protecting_count(&self) -> usize;
    fn matching_stack(&self) -> u8;
    fn current_active(&self) -> bool;
    fn faceup_archived_operations(&self, subtype: &str) -> usize;
    fn protecting_outermost(&self) -> bool;
    fn installed_subtype(&self, subtype: &str) -> i16;
    fn rezzed_subtype(&self, subtype: &str) -> i16;
    fn hand(&self) -> usize;
    fn tagged(&self) -> bool;
    fn tags(&self) -> u16;
    fn broke_with_clicks(&self) -> bool;
    fn lost_click(&self) -> bool;
    fn threat(&self) -> i16;
    fn grip(&self) -> i16;
    fn programs(&self) -> i16;
    fn attacked_ice(&self) -> i16;
    fn rezzed_assets(&self) -> usize;
    fn other_unrezzed_ice(&self) -> i16;
    fn bad_publicity(&self) -> usize;
    fn corp_points(&self) -> i16;
    fn corp_credits(&self) -> i16;
}

/// Continuous row modifiers follow live public facts. Rows granted by an
/// ability use the same run-duration grants as any other card instead.
#[derive(Clone, Copy, Debug)]
pub struct ExtraRows {
    pub label: crate::ability::Text,
    pub instruction: Subroutine,
    pub count: RowCount,
}

#[derive(Clone, Copy, Debug)]
pub enum RowCount {
    Before(fn(&dyn Strength) -> usize),
    After(fn(&dyn Strength) -> usize),
}

#[derive(Clone, Copy, Debug)]
pub enum RowLabel {
    /// A granted arrow retains the template that supplied it, even when
    /// copied again after the card granting it has left play.
    GrantedBy(trace7_catalog::PrintId, crate::ability::Text),
    /// An encounter adds copies of a named instruction from this ice.
    /// The template is the source, even when this print is a reissue.
    NamedGrant(crate::ability::Text),
    Borrowed(Template),
    Printed(usize),
    Copied(usize),
    Granted(crate::ability::Text),
}

#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub label: RowLabel,
    pub instruction: Subroutine,
}

impl Row {
    /// Which card supplies the instructions for this row? A borrowed or
    /// granted row can sit on a different ice. The host still owns the
    /// firing and any references to "this ice".
    pub fn text_print(self, host: trace7_catalog::PrintId) -> trace7_catalog::PrintId {
        Template::capture(host, self.label).map_or(host, Template::print)
    }

    /// A constrained firing still has the same printed identity. Describe
    /// only the remaining effect when paying for an alternative is forbidden.
    pub fn without_spending(mut self) -> Self {
        use Subroutine::*;
        self.instruction = match self.instruction {
            PayOr { penalty, .. } => match penalty {
                Penalty::NetDamage(amount) => Damage(Hit::net(amount)),
                Penalty::Tag => Tag(1),
                Penalty::EndRun => EndRun,
                Penalty::TrashProgram => Trash(self::Trash::PROGRAM),
            },
            TagUnlessPay { tags, .. } => Tag(tags),
            other => other,
        };
        self
    }

    /// Only the original printed instructions count against printed-row caps.
    pub fn is_granted(self) -> bool {
        !matches!(self.label, RowLabel::Printed(_))
    }
}

/// Stable references to the immutable templates, never a live card index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Template {
    Printed(trace7_catalog::PrintId, u16),
    Generated(trace7_catalog::PrintId),
    Granted(trace7_catalog::PrintId),
}

impl Template {
    pub fn print(self) -> trace7_catalog::PrintId {
        match self {
            Self::Printed(id, _) | Self::Generated(id) | Self::Granted(id) => id,
        }
    }

    pub fn lookup(self) -> Option<Row> {
        let d = crate::definition(self.print())?;
        Some(match self {
            Self::Printed(_, i) => Row {
                label: RowLabel::Copied(i.into()),
                instruction: *d.ice?.subs.get(usize::from(i))?,
            },
            Self::Generated(_) => {
                let extra = d.ice?.extra?;
                Row {
                    label: RowLabel::Granted(extra.label),
                    instruction: extra.instruction,
                }
            }
            Self::Granted(by) => {
                let mut row = d.granted?;
                // Once placed on another card, an unnamed grant must
                // remain distinguishable from that card's generated rows.
                if let RowLabel::Granted(text) = row.label {
                    row.label = RowLabel::GrantedBy(by, text);
                }
                row
            }
        })
    }

    pub fn capture(print: trace7_catalog::PrintId, label: RowLabel) -> Option<Self> {
        Some(match label {
            RowLabel::Printed(i) | RowLabel::Copied(i) => Self::Printed(print, i.try_into().ok()?),
            RowLabel::Granted(_) => Self::Generated(print),
            RowLabel::NamedGrant(_) => Self::Granted(print),
            RowLabel::GrantedBy(from, _) => Self::Granted(from),
            RowLabel::Borrowed(template) => template,
        })
    }

    /// Keep the original template when the physical row has moved or vanished.
    pub fn borrowed(self) -> Option<Row> {
        Some(Row {
            label: RowLabel::Borrowed(self),
            instruction: self.lookup()?.instruction,
        })
    }
}

impl Ice {
    pub fn chosen_bonus(self, kind: Damage) -> Option<u8> {
        self.chosen_damage
            .filter(|(required, _)| *required == kind)
            .map(|(_, amount)| amount)
    }

    /// Printed subroutines survive the loss of every other ability on ice.
    pub fn printed_only(self) -> Self {
        Self {
            alternatives: &[],
            chosen_damage: None,
            printed_x: None,
            lose_rows: None,
            extra: None,
            rez_adjustment: None,
            server_label: None,
            encounter_impact: None,
            encounter_drain: None,
            paid_lock: None,
            break_clicks: 0,
            ..self
        }
    }

    fn printed(self, facts: &dyn Strength) -> &'static [Subroutine] {
        let removed = self.lose_rows.map_or(0, |count| count(facts));
        &self.subs[..self.subs.len().saturating_sub(removed)]
    }

    /// The printed index stays independent of inserted and granted rows.
    pub fn rows(self, facts: &dyn Strength) -> impl Iterator<Item = Row> + use<> {
        let printed = self.printed(facts);
        let mut before = None;
        let mut after = None;
        if let Some(extra) = self.extra {
            let row = Row {
                label: RowLabel::Granted(extra.label),
                instruction: extra.instruction,
            };
            match extra.count {
                RowCount::Before(count) => before = Some(std::iter::repeat_n(row, count(facts))),
                RowCount::After(count) => after = Some(std::iter::repeat_n(row, count(facts))),
            }
        }
        let printed = printed.iter().enumerate().map(|(i, &instruction)| Row {
            label: RowLabel::Printed(i),
            instruction,
        });
        before
            .into_iter()
            .flatten()
            .chain(printed)
            .chain(after.into_iter().flatten())
    }
}

/// The chooser determines whether the damage is a cost. Keep the
/// printed alternatives distinct for quotes and signed choice modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoreOffer {
    Deal(Side),
    Suffer,
}

impl CoreOffer {
    pub fn chooser(self) -> Side {
        match self {
            Self::Deal(side) => side,
            Self::Suffer => Side::Runner,
        }
    }
}

/// Costs that can be chosen instead of an encounter's default effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Alternative {
    LoseCredits(i16),
    PayTags(u8),
    PayNet(u8),
    CorpTrashesInstalled,
}

/// Where a run resumes after a card moves it outside a server.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
pub enum Outside {
    Same,
    Archives,
    OtherArchives,
}

/// Restrictions travel with the arrow when another card resolves it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CopyScope {
    Other,
    Class { class: Class, other: bool },
    Bioroid,
    Psi,
    Ap,
}

impl CopyScope {
    pub fn subtype(self) -> Option<&'static str> {
        match self {
            Self::Other => None,
            Self::Class { class, .. } => class.subtype(),
            Self::Bioroid => Some("bioroid"),
            Self::Psi => Some("psi"),
            Self::Ap => Some("ap"),
        }
    }

    pub fn allows_source(self) -> bool {
        matches!(self, Self::Psi | Self::Class { other: false, .. })
    }
}

/// A pure stop runs against the board at the instant its row fires.
/// A credit floor also exposes the exact reserve a route must preserve.
#[derive(Clone, Copy, Debug)]
pub enum StopCondition {
    When(fn(Stats) -> bool),
    RunnerCreditsBelow(i16),
}

impl StopCondition {
    pub fn met(self, stats: Stats) -> bool {
        match self {
            Self::When(test) => test(stats),
            Self::RunnerCreditsBelow(n) => stats.runner_credits < n,
        }
    }
}

impl Subroutine {
    pub const fn end_if(test: fn(Stats) -> bool) -> Self {
        Self::EndIf(StopCondition::When(test))
    }
}

/// Printed instructions are static. Only the fired/broken state and a
/// pending decision belong in a checkpoint.
#[derive(Clone, Copy, Debug)]
pub enum Subroutine {
    Trace(&'static crate::trace::Trace),
    Copy(CopyScope),
    /// Offer the first mode only if its cost is available in full.
    Choose {
        first: Mode,
        otherwise: Mode,
    },
    EndRun,
    /// Offer a credit payment only when the Runner can afford it.
    PayOr {
        credits: i16,
        penalty: Penalty,
    },
    CorpPayToContinue(i16),
    PayOrTrash(i16),
    CoreOrEnd(CoreOffer),
    RunnerGain(i16),
    /// Card-owned dynamic effects publish only their static risk.
    OnFire(Risk),
    IfSubtype(&'static str, Risk, &'static [Effect]),
    /// The effect and the preview can depend on different facts. Evaluate
    /// the printed instruction only when the unbroken row actually fires.
    Dynamic(Risk, fn(&dyn Strength) -> Option<Effect>),
    Strengthen(i16),
    Damage(Hit),
    InstallIceInward,
    Tag(u8),
    Trash(Trash),
    TrashAll(TrashTarget),
    EndIf(StopCondition),
    EndUnlessNetDamage(u8),
    NetUnlessJackOut(u8),
    Resolve(&'static [Effect]),
    Install(InstallFrom),
    GrantOtherIce,
    GrantNextIce,
    CopyNextRows,
    Gain(i16),
    LoseCredits(i16),
    LoseClicks(u8),
    TagUnlessPay {
        credits: i16,
        tags: u8,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Penalty {
    TrashProgram,
    EndRun,
    Tag,
    NetDamage(u8),
}

#[derive(Clone, Copy, Debug)]
pub enum Risk {
    CreditLoss(u8),
    ReturnHqToRd,
    Trash,
    None,
    Credits,
    Damage(u8),
    DamageAndTagsPerTag,
    Tag,
    DamageOrTag(u8),
    DamageAndSelfTrash(u8),
    TrashAndSelfTrash,
    SelfTrash,
    CreditsOrTag,
    EndOrTag,
    ConditionalEndAndTag,
    ConditionalEndAndCredits,
    ConditionalEndAndDamage(u8),
    ConditionalEnd,
    Core(u8),
    EndRun,
    EndUnless,
}

pub(crate) const TRASH_TO_END_LOCAL_RUN: crate::ability::Ability = {
    use crate::ability::{Badge, Offer, Requirement, Text, action};
    action(
        crate::Cost::TrashAndAdvance(0),
        &[crate::Effect::Corp(crate::CorpEffect::EndRun)],
        |_| Offer {
            badge: Badge::Hidden,
            ..Offer::new(Text::Key("End the run"))
        },
    )
    .requires(Requirement::DuringLocalRun)
};

pub const fn pay_end(credits: i16) -> Subroutine {
    Subroutine::PayOr {
        credits,
        penalty: Penalty::EndRun,
    }
}

/// Counting as tagged does not supply a tag toward a numeric threshold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum TagRequirement {
    Tagged,
    AtLeast(u8),
}

impl TagRequirement {
    pub fn met(self, tagged: bool, count: u16) -> bool {
        match self {
            Self::Tagged => tagged,
            Self::AtLeast(n) => count >= u16::from(n),
        }
    }
}

/// A follow-up sees only the cards trashed by this hit. A replacement
/// may already have moved one of those cards out of the heap.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub amount: u8,
    pub kind: Damage,
    pub requires: Option<TagRequirement>,
    pub after: AfterDamage,
}

#[derive(Clone, Copy, Debug)]
pub enum AfterDamage {
    Continue,
    OfferJackOut,
    EndIf {
        test: fn(&DamageReport) -> bool,
        risk: &'static str,
    },
}

impl Hit {
    pub const fn net(amount: u8) -> Self {
        Self {
            amount,
            kind: Damage::Net,
            requires: None,
            after: AfterDamage::Continue,
        }
    }

    pub const fn core(amount: u8) -> Self {
        Self {
            kind: Damage::Core,
            ..Self::net(amount)
        }
    }

    pub fn ends_run(self, report: &DamageReport) -> bool {
        matches!(self.after, AfterDamage::EndIf {test,..} if test(report))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trash {
    pub target: TrashTarget,
    pub alternative: TrashChoice,
    pub chooser: Side,
}

/// A modal subroutine can offer these instructions directly or alongside
/// a trash. Each amount is printed on the card, independent of the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    EndRun,
    NetDamage(u8),
    Mill(u8),
}

impl Mode {
    pub fn available(self, stack: usize) -> bool {
        !matches!(self, Self::Mill(n) if usize::from(n) > stack)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OnDecline {
    EndRun,
    Damage(Damage, u8),
}

/// Presentation of a trash selection, separate from how it is paid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrashPrompt {
    #[default]
    Default,
    Installed,
    NameTarget,
    ContinueRun,
    ShowAlternative,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrashChoice {
    None,
    /// Choose a mode first. The subsequent target selection is mandatory.
    Before {
        other: Mode,
        trash_first: bool,
    },
    /// The alternative is available alongside the eligible targets.
    WithTargets {
        otherwise: OnDecline,
        as_cost: bool,
        allow_empty: bool,
        prompt: TrashPrompt,
    },
}

impl TrashChoice {
    pub const fn pay_or(otherwise: OnDecline, prompt: TrashPrompt) -> Self {
        Self::WithTargets {
            otherwise,
            as_cost: true,
            allow_empty: false,
            prompt,
        }
    }

    pub fn prompt(self) -> TrashPrompt {
        match self {
            Self::WithTargets { prompt, .. } => prompt,
            _ => TrashPrompt::Default,
        }
    }

    pub fn as_cost(self) -> bool {
        matches!(self, Self::WithTargets { as_cost: true, .. })
    }

    pub fn offers_stack(self) -> bool {
        matches!(
            self,
            Self::Before {
                other: Mode::Mill(_),
                ..
            }
        )
    }

    pub fn decline(self) -> Option<OnDecline> {
        match self {
            Self::WithTargets { otherwise, .. } => Some(otherwise),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrashTarget {
    Installed,
    OneInstalled,
    OneInstalledKind(Kind),
    Icebreaker,
    Program,
    AiProgram,
    Resource,
    Hardware,
    Console,
    VirtualResource,
    ResourceOrHardware,
    NonSpecialistProgram,
}

impl Trash {
    pub const INSTALLED: Self = Self {
        target: TrashTarget::Installed,
        alternative: TrashChoice::None,
        chooser: Side::Corp,
    };
    pub const PROGRAM: Self = Self {
        target: TrashTarget::Program,
        ..Self::INSTALLED
    };
    pub const HARDWARE: Self = Self {
        target: TrashTarget::Hardware,
        ..Self::INSTALLED
    };
    pub const RESOURCE: Self = Self {
        target: TrashTarget::Resource,
        ..Self::INSTALLED
    };
    pub const RUNNER_PROGRAM: Self = Self {
        chooser: Side::Runner,
        ..Self::PROGRAM
    };
    pub const OWN: Self = Self {
        chooser: Side::Runner,
        ..Self::INSTALLED
    };

    pub fn prompt(self) -> &'static str {
        if self.alternative.prompt() == TrashPrompt::Installed {
            return "Trash an installed Runner card";
        }
        match (self.chooser, self.target) {
            (_, TrashTarget::OneInstalled) => "Trash one installed card",
            (_, TrashTarget::Console) => "Trash 1 installed piece of hardware",
            (Side::Runner, TrashTarget::Program) | (_, TrashTarget::AiProgram) => "Trash a program",
            _ => "Trash an installed Runner card",
        }
    }
}

impl TrashTarget {
    pub fn accepts(self, card: &trace7_catalog::Card) -> bool {
        match self {
            TrashTarget::Installed | TrashTarget::OneInstalled => true,
            TrashTarget::OneInstalledKind(kind) => card.kind == kind,
            TrashTarget::Icebreaker => card.has_subtype("icebreaker"),
            TrashTarget::Program => card.kind == Kind::Program,
            TrashTarget::Resource => card.kind == Kind::Resource,
            TrashTarget::Hardware => card.kind == Kind::Hardware,
            TrashTarget::Console => card.kind == Kind::Hardware && card.has_subtype("console"),
            TrashTarget::VirtualResource => {
                card.kind == Kind::Resource && card.has_subtype("virtual")
            }
            TrashTarget::ResourceOrHardware => matches!(card.kind, Kind::Resource | Kind::Hardware),
            TrashTarget::AiProgram => card.kind == Kind::Program && card.has_subtype("ai"),
            TrashTarget::NonSpecialistProgram => {
                card.kind == Kind::Program
                    && !["fracter", "killer", "decoder"]
                        .iter()
                        .any(|class| card.has_subtype(class))
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pick {
    TrashGrip,
    RemoveHeap { announce: bool },
    Advance,
    TopFromHq,
    ReturnToDeck,
    ShuffleIntoDeck,
}

impl Pick {
    pub const fn pick_purpose(self) -> Option<crate::selection::PickPurpose> {
        match self {
            Self::TrashGrip => Some(crate::selection::PickPurpose::Trash),
            Self::Advance => Some(crate::selection::PickPurpose::Advance),
            Self::ReturnToDeck => Some(crate::selection::PickPurpose::ReturnToDeck),
            Self::ShuffleIntoDeck => Some(crate::selection::PickPurpose::Recycle),
            Self::RemoveHeap { .. } | Self::TopFromHq => None,
        }
    }

    pub fn prompt(self) -> &'static str {
        match self {
            Self::TrashGrip => "Trash a card from the grip",
            Self::RemoveHeap { .. } => "Remove a card in the heap from the game",
            Self::Advance => "Place 1 advancement counter",
            Self::TopFromHq => "Top of R&D",
            Self::ReturnToDeck => "Return an HQ card to the top of R&D",
            Self::ShuffleIntoDeck => "Shuffle a card into R&D",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstallFrom {
    Hq,
    HqOrArchives,
    HqOrArchivesNamed,
    FreeFromHqOrArchives,
    Archives,
    FreeIceFromHq,
    FreeIceFromArchives,
    FreeOtherIce,
    FreeProtectOther,
    InwardFromHq,
    InwardTemporaryBioroid,
}

impl InstallFrom {
    pub const fn prompt(self) -> &'static str {
        match self {
            Self::HqOrArchivesNamed => "Install from HQ or Archives?",
            Self::FreeIceFromHq => "Install ice",
            Self::FreeIceFromArchives => "Install ice from Archives at no cost",
            Self::FreeOtherIce => "Choose ice",
            Self::FreeProtectOther => "Install ice protecting another server",
            _ => "Install a card",
        }
    }
}

/// An additional repeatable interface. Its eligibility is checked at
/// every payment boundary, independently of the ordinary printed batch.
#[derive(Clone, Copy, Debug)]
pub struct Alternate {
    pub class: Class,
    pub credits: i16,
    pub requires: fn(AlternateContext) -> Option<&'static str>,
}

/// Facts available for both an installed copy and a proposed installation.
pub struct AlternateContext {
    pub installed_this_turn: bool,
    pub virtual_resources: usize,
}

pub struct AlternateQuote {
    pub breaker: Breaker,
    pub reason: Option<&'static str>,
    primary_batch: Option<Class>,
}

impl Alternate {
    pub fn quote(
        self,
        primary: Breaker,
        installed_this_turn: bool,
        active: impl Iterator<Item = trace7_catalog::PrintId>,
    ) -> AlternateQuote {
        let virtual_resources = active
            .filter(|id| id.card().kind == Kind::Resource && id.card().has_subtype("virtual"))
            .count();
        AlternateQuote {
            breaker: Breaker {
                class: self.class,
                break_cost: self.credits,
                break_count: BreakLimit::Fixed(1),
                fixed_batch: false,
                ..primary
            },
            reason: (self.requires)(AlternateContext {
                installed_this_turn,
                virtual_resources,
            }),
            primary_batch: primary.fixed_batch.then_some(primary.class),
        }
    }
}

impl AlternateQuote {
    /// If both interfaces match, keep a fixed pair ahead of the single
    /// activation. The manual alternative remains available either way.
    pub fn preferred(self, matches: impl Fn(Class) -> bool) -> Option<Breaker> {
        (self.reason.is_none()
            && matches(self.breaker.class)
            && !self.primary_batch.is_some_and(matches))
        .then_some(self.breaker)
    }
}

/// A manual pump or break whose cost or result cannot be quoted as
/// repeated credit payments. Optional stealth bonuses use the actual receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InterfaceCost {
    Credits(i16),
    TrashGrip(u8),
    TrashInstalled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Interface {
    pub cost: InterfaceCost,
    pub amount: u8,
    pub with_stealth: Option<u8>,
    pub end_run_only: bool,
}

impl Interface {
    pub const fn new(cost: InterfaceCost, amount: u8) -> Self {
        Self {
            cost,
            amount,
            with_stealth: None,
            end_run_only: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Breaker {
    pub class: Class,
    #[serde(default)]
    pub payment: BreakPayment,
    pub break_cost: i16,
    pub break_count: BreakLimit,
    /// The activation must break exactly this many subroutines if possible.
    #[serde(default)]
    pub fixed_batch: bool,
    #[serde(default)]
    pub target_strength: StrengthRule,
    pub pump_cost: i16,
    pub pump: Pump,
    #[serde(default)]
    pub after_break: AfterBreak,
}

/// The rest of the printed paid ability. A program that copies the ability
/// gains these instructions, even though it does not gain triggered abilities.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AfterBreak<T = ()> {
    #[default]
    Done,
    PreventAccess,
    TrashAfterRun(T),
    OfferBothDrawIfBroken,
}

impl Breaker {
    pub fn trash_after_run(self) -> bool {
        matches!(self.after_break, AfterBreak::TrashAfterRun(()))
    }
}

impl AfterBreak {
    /// Only a self-reference needs the installation that paid. Other
    /// instructions survive even if it leaves play while paying.
    pub fn bind<T>(self, source: T) -> AfterBreak<T> {
        match self {
            Self::Done => AfterBreak::Done,
            Self::PreventAccess => AfterBreak::PreventAccess,
            Self::OfferBothDrawIfBroken => AfterBreak::OfferBothDrawIfBroken,
            Self::TrashAfterRun(()) => AfterBreak::TrashAfterRun(source),
        }
    }
}

/// Maximum rows covered by one activation, independent of payment and
/// whether the player must use the entire batch. A zero limit disables it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BreakLimit {
    Fixed(usize),
    Any,
}

impl BreakLimit {
    pub const fn capacity(self, eligible: usize) -> usize {
        match self {
            Self::Fixed(n) => n,
            Self::Any => eligible,
        }
    }
}

impl Default for BreakLimit {
    fn default() -> Self {
        Self::Fixed(0)
    }
}

/// Additional requirements on the encountered ice, checked before pumping.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StrengthRule {
    #[default]
    Normal,
    Exact,
    Maximum(i16),
}

impl StrengthRule {
    pub fn restriction(self, ice: i16, breaker: i16) -> Option<(&'static str, i16)> {
        match self {
            Self::Maximum(n) if ice > n => Some(("Requires ice with strength {0} or less.", n)),
            Self::Exact if ice != breaker => Some(("Requires strength {0}.", ice)),
            _ => None,
        }
    }
}

/// Non-credit costs apply once per activation, never once per subroutine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BreakPayment {
    #[default]
    Credits,
    Power(u8),
    Virus(u8),
    OncePerEncounter,
    TrashSelf,
}

impl BreakPayment {
    /// Project a printed interface onto the same cost as a paid ability.
    /// The live credit price (which may include a fee) is quoted separately.
    /// Once per encounter constrains use and consumes no physical resource.
    pub fn cost(self) -> crate::Cost {
        match self {
            Self::Power(n) => crate::Cost::Power(n),
            Self::Virus(n) => crate::Cost::Virus(n),
            Self::TrashSelf => crate::Cost::TrashAndPay(0),
            Self::Credits | Self::OncePerEncounter => crate::Cost::Pay(0),
        }
    }

    pub fn counter(self) -> Option<(&'static str, u8)> {
        self.cost().counter()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Class {
    Barrier,
    CodeGate,
    Sentry,
    Tracer,
    Ap,
    Destroyer,
    Grail,
    Any,
}

impl Class {
    pub fn subtype(self) -> Option<&'static str> {
        match self {
            Self::Any => None,
            Self::Barrier => Some("barrier"),
            Self::Sentry => Some("sentry"),
            Self::Tracer => Some("tracer"),
            Self::Ap => Some("ap"),
            Self::Destroyer => Some("destroyer"),
            Self::Grail => Some("grail"),
            Self::CodeGate => Some("code gate"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pump {
    Fixed(i16),
    Power(i16),
    Virus(i16),
    Icebreakers,
}

impl Pump {
    pub fn counter(self) -> Option<&'static str> {
        match self {
            Self::Power(_) => Some("power"),
            Self::Virus(_) => Some("virus"),
            Self::Fixed(_) | Self::Icebreakers => None,
        }
    }
}

/// Declaration order is also the order used to enumerate nonempty subsets.
pub fn declared_types(mask: u8) -> impl Iterator<Item = &'static str> {
    ["barrier", "sentry", "code gate"]
        .into_iter()
        .enumerate()
        .filter_map(move |(i, kind)| (mask & (1 << i) != 0).then_some(kind))
}
