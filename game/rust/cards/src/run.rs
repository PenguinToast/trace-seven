//! Run targets, rewards, approach payments and access counts.
use crate::{Definition, Effect, Event};
use serde::{Deserialize, Serialize};
use trace7_catalog::Side;

/// How the printed instruction accepts a single available counter.
/// Both encodings settle the same quantity. Preserve the original command
/// when opening a paused game, regardless of the captions in this release.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PowerChoice {
    ConfirmOne,
    Amount,
}

/// A numbered, localized access menu. The first entry spends no counters.
#[derive(Clone, Copy, Debug)]
pub struct AccessAmounts {
    pub prompt: &'static str,
    pub amounts: &'static [&'static str],
}

/// Interface restrictions inspect the encountered ice. They gate breaks
/// and planned boosts, never the standalone strength ability.
pub trait BreakTarget {
    fn central(&self) -> bool;
    fn outermost(&self) -> bool;
    fn innermost(&self) -> bool;
    fn marked(&self) -> bool;
    fn protects_host_server(&self) -> bool;
    fn on_host(&self) -> bool;
    fn hosts(&self, subtype: &str) -> bool;
    fn printed_cost(&self) -> i16;
    fn virus_counters(&self) -> i16;
    fn subroutine_count(&self) -> usize;
    fn subtype_count(&self) -> usize;
    fn broke_other_ice(&self) -> bool;
}

pub type Restriction = fn(&dyn BreakTarget) -> Option<&'static str>;

/// Presentation and play timing belong to the source, independently of
/// the run's targets, credits and other instructions saved in checkpoints.
#[derive(Clone, Copy, Debug)]
pub struct BypassLimit {
    pub label: &'static str,
    pub threat: i16,
    /// Without a price the bypass is automatic.
    pub click_prompt: Option<(u8, &'static str)>,
}

#[derive(Clone, Copy, Debug)]
pub struct RunNotes {
    pub automatic: Option<BypassAt>,
    pub first_approach: Option<&'static str>,
    /// To end this run for the first time, the Corp must reveal and
    /// trash one random HQ card per card in the attacked root.
    pub first_stop_price: Option<&'static str>,
    pub first_matching_break: Option<crate::Class>,
    pub first_encounter: Option<&'static str>,
    pub bypasses: &'static [BypassLimit],
    pub server_prompt: &'static str,
    /// Choose on resolution, without an immediate run shortcut.
    pub server_menu: bool,
    pub install_before_run: Option<(&'static str, &'static str)>,
    /// A preceding effect reveals information before a server can be chosen.
    pub deferred_target: bool,
    /// Warn before committing this nonrefundable cost when no server is
    /// affordable. Never shortcut the intervening payment or effect.
    pub commitment: Option<crate::ability::Text>,
    pub instead: Option<crate::selection::Instead>,
    pub redirect: Option<&'static Redirect>,
}

#[derive(Clone, Copy, Debug)]
pub enum BypassAt {
    First(u16),
    Innermost,
}

impl RunNotes {
    /// The ordinal is a one-based count of encounters on this run.
    /// Passing unrezzed ice never consumes one of these instructions.
    pub fn bypass_limit(&self, encounter: usize, threat: i64) -> Option<&'static BypassLimit> {
        self.bypasses
            .get(encounter.checked_sub(1)?)
            .filter(|limit| threat >= i64::from(limit.threat))
    }

    pub fn automatic_bypass(&self, encounter: usize, innermost: bool, threat: i64) -> bool {
        match self.automatic {
            Some(BypassAt::First(n)) => (1..=usize::from(n)).contains(&encounter),
            Some(BypassAt::Innermost) => innermost,
            None => self
                .bypass_limit(encounter, threat)
                .is_some_and(|l| l.click_prompt.is_none()),
        }
    }

    pub const STANDARD: Self = Self {
        automatic: None,
        first_approach: None,
        first_stop_price: None,
        first_matching_break: None,
        deferred_target: false,
        commitment: None,
        instead: None,
        first_encounter: None,
        bypasses: &[],
        server_prompt: "Choose a server to run",
        server_menu: false,
        install_before_run: None,
        redirect: None,
    };
    pub const CHOOSE: Self = Self {
        server_prompt: "Choose a server",
        ..Self::STANDARD
    };
}

/// One unconditional run in the printed resolution order. A conditional
/// follow-up belongs to `run.follow_up` and is never an independent opening.
#[derive(Clone, Copy)]
pub struct RunStep {
    pub run: &'static Run,
    /// A previous run from this action must finish before this one starts.
    pub after_run: bool,
    /// Instructions between the preceding run (or the action) and this run.
    before: &'static [Effect],
}

impl RunStep {
    pub fn click_refund(self) -> u8 {
        self.before.iter().fold(0, |total, effect| match effect {
            Effect::GainClicks(n) => total.saturating_add(*n),
            _ => total,
        })
    }

    pub fn takes_tag(self) -> bool {
        self.before
            .iter()
            .any(|e| matches!(e, Effect::UnpreventableTag(1..)))
    }
}

/// A borrowed view over the same effects the rules execute. The first
/// server quote must not include a later run's costs, refunds or targets.
#[derive(Clone, Copy)]
pub struct RunSteps {
    remaining: &'static [Effect],
    after_run: bool,
}

impl RunSteps {
    pub(crate) fn new(remaining: &'static [Effect]) -> Self {
        Self {
            remaining,
            after_run: false,
        }
    }

    /// Conservative forecasts that model only a single run without
    /// additional instructions must not silently skip a setup decision.
    pub fn standalone(self) -> Option<&'static Run> {
        match self.remaining {
            [Effect::StartRun(run)] if !self.after_run => Some(run),
            _ => None,
        }
    }
}

impl Iterator for RunSteps {
    type Item = RunStep;

    fn next(&mut self) -> Option<RunStep> {
        let (at, run) = self
            .remaining
            .iter()
            .enumerate()
            .find_map(|(i, effect)| match effect {
                Effect::StartRun(run) => Some((i, run)),
                _ => None,
            })?;
        let step = RunStep {
            run,
            before: &self.remaining[..at],
            after_run: self.after_run,
        };
        self.remaining = &self.remaining[at + 1..];
        self.after_run = true;
        Some(step)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Run {
    pub target: Target,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_jack_out: bool,
    /// Once this server is reached, redirect the success and breach together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub success_server: Option<Central>,
    /// Cards currently installed in the attacked root have no abilities.
    #[serde(default)]
    pub suppress_root: bool,
    pub rez_tax: i16,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub add_printed_rez: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ice_rez_limit: Option<u8>,
    pub credits: i16,
    pub draw_on_success: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_up: Option<FollowUp>,
    #[serde(default)]
    pub store_on_success: i16,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stop_first_subroutine: bool,
    #[serde(default)]
    pub gain_after_success: i16,
    #[serde(default)]
    pub gain_after: u8,
    #[serde(default)]
    pub gain_after_per_passed: u8,
    pub take_on_success: i16,
    pub extra_access: Access,
}

impl Run {
    pub const ANY: Self = Self {
        target: Target::Any,
        no_jack_out: false,
        success_server: None,
        suppress_root: false,
        rez_tax: 0,
        add_printed_rez: false,
        ice_rez_limit: None,
        credits: 0,
        draw_on_success: 0,
        store_on_success: 0,
        follow_up: None,
        stop_first_subroutine: false,
        gain_after_success: 0,
        gain_after: 0,
        gain_after_per_passed: 0,
        take_on_success: 0,
        extra_access: Access::None,
    };
}

/// Check the completed run, including redirects, independently of the
/// destination of the next run. Failure excludes an invalidated server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RunOutcome {
    Any,
    Successful,
    SuccessfulAt(Central),
    Unsuccessful,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NextServer {
    Previous,
    Choose(Target),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Initiation {
    /// Ask about the toll after choosing a destination.
    Normal,
    /// Offer only sites affordable at the moment of resolution.
    Affordable,
    /// Waive all initiation costs, including agenda costs.
    Free,
}

/// A single additional run. Its own success reward is independent of
/// the first run's effects, and the offer cannot recurse into itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FollowUp {
    pub when: RunOutcome,
    pub destination: NextServer,
    pub initiation: Initiation,
    pub bypass_last: bool,
    pub carry_credits: bool,
    pub gain_on_success: i16,
}

impl FollowUp {
    pub const fn to(target: Target) -> Self {
        Self {
            when: RunOutcome::Any,
            destination: NextServer::Choose(target),
            initiation: Initiation::Normal,
            bypass_last: false,
            carry_credits: false,
            gain_on_success: 0,
        }
    }

    pub fn target(self) -> Target {
        match self.destination {
            NextServer::Previous => Target::Any,
            NextServer::Choose(target) => target,
        }
    }

    pub fn matches(self, server: &str, success: bool, unsuccessful: bool) -> bool {
        match self.when {
            RunOutcome::Any => true,
            RunOutcome::Successful => success,
            RunOutcome::SuccessfulAt(site) => success && server == site.id(),
            RunOutcome::Unsuccessful => unsuccessful,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Target {
    Archives,
    Any,
    HqOrRd,
    Central,
    WithUnrezzedIce,
    Protected,
    Hq,
    UnrunCentral,
    Remote,
    Rd,
}

impl crate::Modifier {
    pub fn stealth_access(self, server: &str) -> Option<i16> {
        match (self, server) {
            (Self::PayForCentralAccess { hq, .. }, "hq") => Some(hq),
            (Self::PayForCentralAccess { rd, .. }, "rd") => Some(rd),
            _ => None,
        }
    }

    /// A first-breach bonus survives a failed run or a replaced breach.
    /// The caller supplies site eligibility for effects with a target filter.
    pub fn breach_bonus(
        self,
        server: &str,
        first_hq: bool,
        eligible: impl FnOnce(Target) -> bool,
    ) -> u8 {
        match self {
            Self::FirstBreachHq(n) if server == "hq" && first_hq => n,
            Self::ExtraBreach(target, n) if eligible(target) => n,
            _ => 0,
        }
    }
}

/// A redirect must identify one server. Saved answers retain the existing
/// Target representation even though targeting filters cannot be destinations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Central {
    Archives,
    Hq,
    Rd,
}

/// Breaches replaced by a source other than the initiating run card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlternativeBreach {
    Install(Central),
    Payout,
    Position(u8),
    OrderTop { power: u8, count: u8 },
    ReturnArchive,
    GainFirstChosen(i16),
    DrawFirstChosen(u8),
}

impl Central {
    /// HQ and R&D share a single first-success window. An Archives run
    /// cannot consume it, even when it was the first successful central.
    pub fn first_hq_or_rd_success(server: &str, succeeded: impl Fn(&str) -> bool) -> bool {
        let hq = Self::Hq.id();
        let rd = Self::Rd.id();
        (server == hq || server == rd) && !succeeded(hq) && !succeeded(rd)
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Archives => "archives",
            Self::Hq => "hq",
            Self::Rd => "rd",
        }
    }

    pub fn target(self) -> Target {
        match self {
            Self::Archives => Target::Archives,
            Self::Hq => Target::Hq,
            Self::Rd => Target::Rd,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RedirectOption {
    pub destination: Central,
    pub label: &'static str,
    pub mode: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub enum Redirect {
    Forced {
        from: Central,
        to: Central,
    },
    Optional {
        from: Central,
        only_on_success: bool,
        stealth: i16,
        prompt: &'static str,
        choices: &'static [RedirectOption],
    },
}

impl Redirect {
    pub fn origin(self) -> Central {
        match self {
            Self::Forced { from, .. } | Self::Optional { from, .. } => from,
        }
    }

    pub fn choice(self, target: Target) -> Option<&'static RedirectOption> {
        let Self::Optional { choices, .. } = self else {
            return None;
        };
        choices.iter().find(|c| c.destination.target() == target)
    }

    pub fn stealth(self) -> i16 {
        match self {
            Self::Forced { .. } => 0,
            Self::Optional { stealth, .. } => stealth,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Access {
    None,
    Bottom,
    UnusedMemory(u8),
    /// An instruction earned on success, for the ensuing breach.
    Extra(u8),
    Virus,
    /// Bind to the chosen central as the run begins. Each matching
    /// breach receives the award independently of success or redirection.
    EachBreach(u8),
}

impl Access {
    /// How much is earned and when it is measured are independent.
    /// A success-only instruction can measure live MU or virus counters
    /// at breach without applying when success was prevented.
    pub fn on_arrival(self, successful: bool) -> Self {
        match self {
            Self::None | Self::EachBreach(_) => self,
            Self::Extra(_) | Self::UnusedMemory(_) | Self::Bottom | Self::Virus => {
                if successful {
                    self
                } else {
                    Self::None
                }
            }
        }
    }

    pub fn count(self, unused_memory: i64, viruses: i64) -> i64 {
        match self {
            Self::Extra(n) | Self::EachBreach(n) => i64::from(n),
            Self::UnusedMemory(n) => unused_memory.clamp(0, i64::from(n)),
            Self::Virus => viruses.max(0),
            Self::None | Self::Bottom => 0,
        }
    }
}

/// One question at the attacked server. The Runner may always choose
/// to end the run. The Corp can only opt in when both costs can be paid.
/// This is a projection of the printed instruction, never checkpoint data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApproachOffer {
    AdvancedIce(i16),
    Runner { credits: i16, clicks: u8 },
    Corp { credits: i16, cards: u8 },
}

impl ApproachOffer {
    pub fn payer(self) -> Side {
        match self {
            Self::Runner { .. } | Self::AdvancedIce(_) => Side::Runner,
            Self::Corp { .. } => Side::Corp,
        }
    }

    pub fn hq_cost(self) -> usize {
        match self {
            Self::Runner { .. } | Self::AdvancedIce(_) => 0,
            Self::Corp { cards, .. } => usize::from(cards),
        }
    }

    pub fn available(self, corp_credits: i16, hq: usize) -> bool {
        match self {
            Self::Runner { .. } | Self::AdvancedIce(_) => true,
            Self::Corp { credits, .. } => corp_credits >= credits && hq >= self.hq_cost(),
        }
    }
}

/// Charges from this server can linger on the run after their source leaves.
/// Global fees, including fees per advancement, only apply while active.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ServerStealTax {
    pub credits: i16,
    pub clicks: u8,
    pub net: u8,
    pub grip: u8,
    pub requires_copy: bool,
}

/// The printed instruction paid in addition to credits, clicks and server
/// taxes. Damage and a chosen card in the grip use different payment rules.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StealRequirement {
    #[default]
    None,
    Net(u8),
    Cards(StealCards),
}

/// A commitment to a kind and quantity. The Runner chooses actual cards
/// only when paying. A score ability can share a predicate without making
/// that ability's optionality or target list part of this cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum StealCards {
    // Empty structs keep deny_unknown_fields effective for these tagged
    // commands. An extra count or historical key must never be ignored.
    TrashInstalledProgram {},
    TrashGrip {},
    ShuffleInstalled { count: u8 },
}

impl StealRequirement {
    pub fn net(self) -> u8 {
        match self {
            Self::Net(n) => n,
            Self::None | Self::Cards(_) => 0,
        }
    }

    pub fn cards(self) -> Option<StealCards> {
        match self {
            Self::Cards(cards) => Some(cards),
            Self::None | Self::Net(_) => None,
        }
    }

    pub fn required_grip(self) -> u8 {
        match self {
            Self::Net(n) => n,
            Self::Cards(StealCards::TrashGrip {}) => 1,
            Self::None | Self::Cards(_) => 0,
        }
    }

    pub fn requires_installation(self) -> bool {
        self.shuffle_count().is_some() || self.trash_target().is_some()
    }

    pub fn shuffle_count(self) -> Option<u8> {
        match self {
            Self::Cards(StealCards::ShuffleInstalled { count }) => Some(count),
            _ => None,
        }
    }

    pub fn trashes(self) -> bool {
        matches!(
            self,
            Self::Cards(StealCards::TrashGrip {} | StealCards::TrashInstalledProgram {})
        )
    }

    pub fn trash_target(self) -> Option<&'static crate::selection::Target> {
        match self {
            Self::Cards(StealCards::TrashInstalledProgram {}) => {
                Some(&crate::selection::Target::TRASH_PROGRAM)
            }
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StealFee {
    pub base: i16,
    pub per_advancement: i16,
}

impl StealFee {
    pub fn amount(self, advancement: i16) -> i16 {
        self.base
            .saturating_add(self.per_advancement.saturating_mul(advancement))
    }
}

impl Definition {
    pub fn server_steal_tax(&self) -> ServerStealTax {
        use crate::Modifier::*;
        let mut tax = ServerStealTax::default();
        for &modifier in self.modifiers {
            match modifier {
                StealCreditsHere(n) => tax.credits = tax.credits.saturating_add(n),
                StealClicksHere(n) => tax.clicks = tax.clicks.saturating_add(n),
                StealNetHere(n) => tax.net = tax.net.saturating_add(n),
                StealGripHere(n) => tax.grip = tax.grip.saturating_add(n),
                StealRequiresCopy => tax.requires_copy = true,
                _ => {}
            }
        }
        tax
    }

    pub fn global_steal_fee(&self) -> StealFee {
        let mut fee = StealFee::default();
        for &modifier in self.modifiers {
            match modifier {
                crate::Modifier::StealTax(n) => fee.base = fee.base.saturating_add(n),
                crate::Modifier::StealTaxPerAdvancement(n) => {
                    fee.per_advancement = fee.per_advancement.saturating_add(n)
                }
                _ => {}
            }
        }
        fee
    }

    /// Read the same bound instruction used to schedule the run. A reminder
    /// and a suspended run both use the server chosen by this copy.
    pub fn designated_run(&self, site: crate::selection::Site) -> Option<Run> {
        self.triggers.iter().find_map(|trigger| {
            let crate::Body::Designated(bind) = trigger.body else {
                return None;
            };
            match bind(site) {
                Effect::Runner(crate::RunnerEffect::RunAt { target, spec }) if target == site => {
                    Some(spec)
                }
                _ => None,
            }
        })
    }

    pub fn pays_after_run(&self) -> bool {
        self.play_runs()
            .any(|step| step.run.gain_after > 0 || step.run.gain_after_per_passed > 0)
    }

    pub fn play_runs(&self) -> RunSteps {
        RunSteps::new(self.play)
    }

    /// Independent initiating abilities. A later run in the same ability
    /// is not a second way to launch an attack from the action menu.
    pub fn run_abilities(&self) -> impl Iterator<Item = (&'static crate::Ability, RunStep)> {
        self.abilities
            .iter()
            .filter_map(|ability| Some((ability, ability.runs().next()?)))
    }

    /// Only local access modifiers and explicitly retained reactions keep
    /// their source when a rezzed upgrade is trashed during access. Other
    /// text on the same card stops applying when it leaves play.
    pub fn persists_after_access_trash(&self) -> bool {
        use crate::Modifier::*;
        !self.persistent_events.is_empty()
            || self.server_steal_tax() != ServerStealTax::default()
            || self
                .modifiers
                .iter()
                .any(|m| matches!(m, AssetTrashCostHere(_) | LimitOtherAccess))
    }

    /// Registration checks that each source has at most one approach offer.
    pub fn approach_offer(&self) -> Option<ApproachOffer> {
        self.triggers
            .iter()
            .find(|trigger| trigger.on == Event::ApproachServer)?
            .effect(None)?
            .approach_offer()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_later_run_cannot_change_the_opening_target_or_fund_its_click_toll() {
        const STEPS: &[Effect] = &[
            Effect::StartRun(Run {
                target: Target::Hq,
                ..Run::ANY
            }),
            Effect::GainClicks(1),
            Effect::UnpreventableTag(1),
            Effect::StartRun(Run {
                target: Target::Rd,
                follow_up: Some(FollowUp {
                    when: RunOutcome::SuccessfulAt(Central::Rd),
                    gain_on_success: 2,
                    ..FollowUp::to(Target::Rd)
                }),
                ..Run::ANY
            }),
        ];
        let mut runs = RunSteps::new(STEPS);
        assert!(runs.standalone().is_none());
        let first = runs.next().unwrap();
        assert_eq!(first.run.target, Target::Hq);
        assert!(!first.after_run && !first.takes_tag());
        assert_eq!(first.click_refund(), 0);
        let second = runs.next().unwrap();
        assert_eq!(second.run.target, Target::Rd);
        assert!(second.after_run && second.takes_tag());
        assert_eq!(second.click_refund(), 1);
        // The conditional repeat is decided by the outcome of the R&D run.
        assert!(runs.next().is_none());
    }
}
