//! Static abilities belong to the printing. An activation resolves either a
//! sequence of ordinary effects or an interaction with the encountered ice.
//! Neither the legality check nor the renderer reconstructs an ability from
//! the number or order of instructions in that sequence.
use crate::{Effect, Target};
use serde::{Deserialize, Serialize};

/// Stable protocol identity for a printed ability with multiple choices.
/// Its display order is independent of trigger resolution and translations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbilityMode {
    /// Combined legacy actions may have display order without an explicit choice key.
    pub id: Option<&'static str>,
    pub order: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cost {
    ClickPower(u8),
    ClickPowerAndTrash(u8),
    ClickVirus(u8),
    AnyInstalledVirus,
    TrashGrip,
    ClickAdvance(u8),
    ClickAgenda(u8),
    ClickRemoveTag,
    ClickAndPay(i16),
    /// One click plus a spend eligible for ability-specific funding.
    #[serde(rename = "ClickThenPay")]
    ClickAndAbilityPay(i16),
    Agenda(u8),
    ClickAndTrash(u8),
    Pay(i16),
    Stealth(i16),
    Power(u8),
    TakeTags(u8),
    TrashAndPay(i16),
    RemoveTag,
    TrashTarget,
    /// The first instruction collects a cost choice (e.g. a forfeited
    /// agenda, X or a counter source). No effect target can be locked yet.
    // Keep the signed shape of unchanged forfeit and counter-source offers.
    #[serde(rename = "TrashAfterSelection")]
    SelectPayment,
    Click(u8),
    Virus(u8),
    RemoveSelf,
    ForfeitSelf,
    Expend {
        clicks: u8,
        credits: i16,
    },
    Advancement(u8),
    /// Trash this card and spend the indicated advancement counters.
    TrashAndAdvance(u8),
}

impl Cost {
    /// Credit component of the quote. Funding restrictions and when the
    /// player commits are still determined by the original cost.
    pub fn credits(self) -> Option<i16> {
        match self {
            Self::Pay(n)
            | Self::Stealth(n)
            | Self::TrashAndPay(n)
            | Self::ClickAndPay(n)
            | Self::ClickAndAbilityPay(n)
            | Self::Expend { credits: n, .. } => Some(n),
            _ => None,
        }
    }

    pub fn counter(self) -> Option<(&'static str, u8)> {
        use Cost::*;
        match self {
            Power(n) | ClickPower(n) | ClickPowerAndTrash(n) => Some(("power", n)),
            Virus(n) | ClickVirus(n) => Some(("virus", n)),
            AnyInstalledVirus => Some(("virus", 1)),
            Agenda(n) | ClickAgenda(n) => Some(("agenda", n)),
            Advancement(n) | ClickAdvance(n) | TrashAndAdvance(n) => Some(("advancement", n)),
            _ => None,
        }
    }

    pub fn trashes_self(self) -> bool {
        matches!(
            self,
            Self::TrashAndPay(_)
                | Self::ClickAndTrash(_)
                | Self::ClickPowerAndTrash(_)
                | Self::TrashAndAdvance(_)
        )
    }

    pub fn clicks(self) -> Option<u8> {
        match self {
            Self::Click(n) | Self::ClickAndTrash(n) | Self::Expend { clicks: n, .. } => Some(n),
            Self::ClickAdvance(_) => Some(1),
            Self::ClickPower(_)
            | Self::ClickPowerAndTrash(_)
            | Self::ClickVirus(_)
            | Self::ClickAgenda(_)
            | Self::ClickAndPay(_)
            | Self::ClickAndAbilityPay(_)
            | Self::ClickRemoveTag => Some(1),
            _ => None,
        }
    }
}

/// Checks happen again when paying. A predicate applies to a mode, even
/// if several modes use the same price or share part of their effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Requirement {
    All(&'static [Self]),
    Any(&'static [Self]),
    Hq,
    /// Honor the printed filter, destinations and permission to choose nothing.
    InstallFromHq,
    ApproachingUnrezzed,
    RedirectOutermost(crate::Central),
    AllCentrals,
    RunnerScoredCard,
    HostedAgenda,
    ForfeitToReplay,
    RecoverFaction,
    UnusedEquipmentInstall(i16),
    MatchingAgenda,
    AffordableAgenda,
    SpendableAgenda,
    RecoverableAgenda,
    ForfeitableAgenda,
    RunnerBelow(i16),
    OwnTurn,
    Untagged,
    Tagged,
    DamagedByCorp,
    AfterDamage,
    SufferedMeat,
    BoardTarget,
    OtherInstalled,
    SuccessfulCentral,
    SuccessfulHq,
    SuccessfulRd,
    BreakerProgram,
    Icebreaker,
    OwnRun,
    OwnTagged,
    DuringRun,
    AvailableMode(&'static str),
    RevealFromHqDuringRun,
    DuringRunOn(&'static str),
    OutsideRun,
    AfterOperation,
    IceExchange,
    LocalRunWithoutClicks,
    LocalRunWithTag,
    HeldCredits(i16),
    CanHostAndRez(i16),
    BoostableIce {
        local: bool,
    },
    GripInstall(crate::selection::GripInstall, i16),
    BrokenSubroutine,
    DuringLocalRun,
    DuringOtherRun,
    Face(u8),
    RunTarget(&'static str),
    InstalledTarget(&'static str),
    OncePerRun,
    Threat(i16),
    OtherRoot {
        advanceable: bool,
    },
    OncePerRunAtThreat {
        minimum: i16,
        label: &'static str,
    },
    MoveUpgrade,
    ApproachingRezzed(&'static str),
    InstalledIce,
    UnrezzedCard,
    TemporaryRezTarget,
    InstallableIce,
    AdvancementTarget(crate::orders::Placement),
    Archives,
    Rd,
    OtherServer,
    Heap,
    Grip,
    HeapProgram,
    ProgramTrade,
    MarkedIce(&'static str),
    Stack,
    CanCharge,
    CanSwap,
    AnotherIce,
    RehostTrojan,
    MoveHost,
    HostedPile,
    CopyInGrip,
    FaceupHostedCopy,
    InstallHostedProgram,
    GripEquipment,
    HeldCards(u8),
    GripProgram,
    InstallHeld {
        affordable: bool,
    },
    ProgramInGrip(crate::selection::Program),
    SelectedServer,
    Virus(u8),
    Advancement(u8),
}

/// Facts needed to renew a declined Smart start-window offer. Abilities
/// without an explicit rule always require a fresh decision.
#[derive(Clone, Copy, Debug)]
pub enum PassCoverage {
    /// The printed mode, cost, usage and hosted counters are sufficient.
    Counters,
    /// A search of the entire stack also depends on install discounts.
    StackInstall,
    /// A top-card offer depends on the last stack change or disclosure.
    TopInstall,
    /// A changed sacrifice cost renews the offer even at the same price.
    ProgramTrade,
    /// A pending draw can introduce new stack or heap targets.
    BeforeDraw,
    /// The opportunity to remove a tag declined before a new Corp turn.
    TagRemoval,
    /// The shortfall against publicly affordable damage prevention.
    EmergencyCredits,
    /// An installation offer with a public set of hosted targets.
    HostedInstall,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub enum BreakClasses {
    Fixed(crate::Class),
    Either(crate::Class, crate::Class),
    Declared,
}
impl BreakClasses {
    pub fn accepts(
        self,
        declared: Option<crate::Class>,
        matches: impl Fn(crate::Class) -> bool,
    ) -> bool {
        match self {
            Self::Fixed(t) => matches(t),
            Self::Either(a, b) => matches(a) || matches(b),
            Self::Declared => declared.is_some_and(matches),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub enum Edge {
    First,
    Last,
}

impl Edge {
    /// The printed position is fixed even when intervening choices break a
    /// different row or one end of the list is already broken.
    pub fn index(self, count: usize) -> Option<usize> {
        match self {
            Self::First => (count != 0).then_some(0),
            Self::Last => count.checked_sub(1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum AdditionalCost {
    OncePerRun,
    FlipHostedCopy,
    Power { class: crate::Class, count: u8 },
}

impl AdditionalCost {
    pub const fn minimum(self) -> Cost {
        match self {
            Self::Power { count, .. } => Cost::Power(count),
            Self::OncePerRun | Self::FlipHostedCopy => Cost::Pay(1),
        }
    }

    pub const fn class(self, primary: crate::Class) -> crate::Class {
        match self {
            Self::Power { class, .. } => class,
            _ => primary,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub enum Encounter {
    BreakEdge(Edge),
    Break {
        count: u8,
        host_only: bool,
        /// Offer the same payment for each batch in a planned break.
        repeatable: bool,
    },
    /// A secondary cost on the printed breaker, with its usual class and strength requirements.
    Interface(crate::ice::BreakLimit),
    /// Break all eligible rows in one activation, without a selection prompt.
    Sweep,
    /// Name the one subroutine to leave alone, including an already broken row.
    BreakExcept,
    /// Choose X before paying. The entire batch consumes one additional cost.
    PerRow(AdditionalCost),
    /// A non-repeatable interface. It has no multi-activation board plan.
    ManualBreak(#[serde(skip)] fn(&trace7_catalog::Card, i16) -> bool),
    GrantSubtype,
    SwapAdjacent(crate::Class),
    Infect(crate::Class),
    PreventEnd(crate::Class),
    BoostSelf(i16),
    BoostBreaker {
        amount: i16,
        allow_ai: bool,
    },
    BreakType {
        class: BreakClasses,
        count: u8,
    },
    Weaken(i16),
    TrashIce {
        maximum: i16,
    },
    Bypass {
        class: crate::Class,
        lose_clicks: bool,
    },
    Derez(crate::Class),
    ReturnAfterFullBreak(crate::Class),
    DerezAfterFullBreak,
    /// Choose X against the current strength. Costs resolve before checking
    /// the ice again. The final instructions apply regardless of success.
    DerezForPower {
        #[serde(skip)]
        prompt: &'static str,
        cost: &'static [Effect],
        after: &'static [Effect],
    },
    WeakenIfStrong(i16),
}

impl Encounter {
    /// Only interactions whose entire payoff is a derez require an
    /// eligible ice up front. Other instructions can still take effect.
    pub fn requires_derez(self) -> bool {
        matches!(
            self,
            Self::Derez(_) | Self::ReturnAfterFullBreak(_) | Self::DerezAfterFullBreak
        )
    }

    /// Number of rows selected per activation when the ability permits
    /// choosing subroutines directly. Sweeps have no selection.
    pub fn break_limit(self) -> Option<crate::ice::BreakLimit> {
        match self {
            Self::Break { count, .. } | Self::BreakType { count, .. } => {
                Some(crate::ice::BreakLimit::Fixed(usize::from(count)))
            }
            Self::Interface(limit) => Some(limit),
            _ => None,
        }
    }
}

/// The picker gathers intent and the authority to spend. The paid
/// instruction rechecks that intent after resolving cost reactions.
#[derive(Clone, Copy, Debug, Serialize)]
pub enum ProgramMove {
    Swap(crate::selection::Program),
    Rehost,
}

#[derive(Clone, Copy, Debug, Serialize)]
enum Activation {
    Resolve(&'static [Effect]),
    Move(ProgramMove),
    ShuffleHeld,
    InstallFromHost(i16),
    /// Capture a state-dependent instruction before paying its costs.
    CashOut(#[serde(skip)] fn(Counters) -> Effect),
    Encounter(Encounter),
    PerPower(&'static PerPower),
}

/// Capture the number of repetitions at activation. Each instruction
/// still resolves separately and can suspend the remaining sequence.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct PerPower {
    pub before: &'static [Effect],
    pub each: &'static [Effect],
    pub after: &'static [Effect],
}

impl PerPower {
    pub fn groups(self, power: i16) -> impl DoubleEndedIterator<Item = &'static [Effect]> {
        std::iter::once(self.before)
            .chain(std::iter::repeat_n(self.each, power.max(0) as usize))
            .chain(std::iter::once(self.after))
    }

    pub(crate) const fn action(&'static self, clicks: u8, quote: fn(Counters) -> Offer) -> Ability {
        Ability {
            activation: Activation::PerPower(self),
            ..action(Cost::Click(clicks), &[], quote)
        }
    }
}

/// A click ability can have an additional cost with its own reactions.
/// The quote and payment are both owned by the printed ability.
#[derive(Clone, Copy, Debug)]
pub struct ExtraCost {
    pub effects: &'static [Effect],
    pub label: Text,
}

/// An installed card can grant a click ability to the opposing player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activator {
    Owner,
    Corp,
    Runner,
    Either,
}

#[derive(Clone, Copy, Debug)]
pub struct Ability {
    /// Permanent, print-scoped ID. A single ability defaults to zero. Preserve
    /// this number when changing presentation order or adding a second mode.
    pub id: usize,
    pub activator: Activator,
    pub mode: Option<AbilityMode>,
    /// A simple one-click offer can be paid directly from the board.
    pub single_click: bool,
    pub cost: Cost,
    pub extra: Option<&'static ExtraCost>,
    pub once: bool,
    pub requirement: Option<Requirement>,
    /// Optional benefit, not a cost. The ability can still be activated
    /// if there is no suitable card to find or move.
    pub useful_when: Option<Requirement>,
    pub pass_coverage: Option<PassCoverage>,
    /// A legal but currently unproductive activation. Shared by the menu
    /// and the policies that prepare or select it.
    pub warning: Option<ActivationWarning>,
    /// Strategic income opt-in bound to this stable ability identity.
    pub payout: Option<crate::economy::Payout>,
    /// Opt in to pump timing and shortcuts independently of display terms.
    pub pump: Option<PumpOffer>,
    activation: Activation,
    pub quote: fn(Counters) -> Offer,
}

pub type ActivationWarning = fn(&dyn crate::reactions::Facts) -> Option<&'static str>;

impl crate::Definition {
    /// The placement instruction can also be a subroutine. Only an
    /// actual paid ability has activation terms to forecast or collect.
    pub fn local_advancement(&self) -> Option<&Ability> {
        self.abilities.iter().find(|a| a.advances_here())
    }

    /// Printed cost to activate a stack search before a target is chosen.
    pub fn program_search_fee(&self) -> Option<i16> {
        self.abilities.iter().find_map(Ability::program_search_fee)
    }
}

impl Ability {
    pub fn advances_here(&self) -> bool {
        matches!(
            self.effects(),
            [Effect::Corp(crate::CorpEffect::Orders(
                crate::Orders::AdvanceLocal
            ))]
        )
    }

    /// Validate and read the actual collection or gain at definition time.
    pub(crate) const fn income(mut self) -> Self {
        use crate::economy::Payout;
        let Activation::Resolve(effects) = self.activation else {
            panic!("Income requires a printed payout");
        };
        self.payout = Some(match effects {
            [Effect::Take(n)] => Payout::FromCounters(*n),
            [Effect::Load(n), Effect::TakeAll] => Payout::TakeAllPlus(*n),
            [effect, ..] => Payout::Fixed(effect.credit_gain().expect("No income instruction")),
            _ => panic!("No income instruction"),
        });
        self
    }

    /// A direct increase belongs to the activating program. Increases to
    /// a chosen breaker and power counters have different rules.
    pub const fn self_boost(&self) -> Option<i16> {
        match self.activation {
            Activation::Resolve([Effect::Runner(crate::RunnerEffect::Boost(amount))]) => {
                Some(*amount)
            }
            Activation::Encounter(Encounter::BoostSelf(amount)) => Some(amount),
            _ => None,
        }
    }

    /// Preserve the printed Smart timing opt-in. The cost and effect,
    /// including the amount bought by one grip card, are declared once.
    pub(crate) const fn pump(mut self) -> Self {
        self.pump = Some(match (self.cost, self.self_boost()) {
            (Cost::TrashGrip, Some(amount)) => PumpOffer::Grip(amount),
            (_, Some(_)) => PumpOffer::Boost,
            _ if matches!(
                self.activation,
                Activation::Resolve([Effect::Runner(crate::RunnerEffect::Power(_))])
            ) =>
            {
                PumpOffer::Stored
            }
            _ => panic!("Pump requires a printed strength or power instruction"),
        });
        self
    }

    /// A stack search trashes its source and pays this fee before the
    /// optional install. Discounts on the install cannot pay the fee.
    pub fn program_search_fee(&self) -> Option<i16> {
        match (self.cost, self.effects()) {
            (Cost::TrashAndPay(fee), [Effect::Runner(crate::RunnerEffect::SearchProgram)]) => {
                Some(fee)
            }
            _ => None,
        }
    }

    /// Expend resolves a printed instruction from HQ. Revealing the print
    /// never authorizes a link to the physical copy in the player's hand.
    pub const fn is_expend(&self) -> bool {
        matches!(self.cost, Cost::Expend { .. })
    }

    /// The terms of an activation for a particular copy. This deliberately
    /// excludes text, display order and function pointers. The named mode
    /// and permanent ID distinguish offers with the same visible costs.
    pub fn contract(&self, counters: Counters) -> impl Serialize + use<> {
        #[derive(Serialize)]
        #[serde(untagged)]
        enum Bound {
            CashOut(Effect),
            Repetitions(i16),
        }
        let (cost, activation) = self
            .prior_trash_sequence()
            .map_or((self.cost, self.activation), |(cost, effects)| {
                (cost, Activation::Resolve(effects))
            });
        // Preserve the signed shape of existing program move requests.
        #[derive(Serialize)]
        enum Terms {
            SwapProgram(crate::selection::Program),
            RehostIce(i16),
            #[serde(untagged)]
            Ordinary(Activation),
        }
        let activation = match self.proposed_move() {
            Some((ProgramMove::Swap(filter), _)) => Terms::SwapProgram(filter),
            Some((ProgramMove::Rehost, price)) => Terms::RehostIce(price),
            None => Terms::Ordinary(activation),
        };
        (
            self.id,
            self.mode.and_then(|mode| mode.id),
            self.once,
            cost,
            activation,
            self.extra.map(|extra| extra.effects),
            self.cash_out_effect(counters)
                .map(Bound::CashOut)
                .or_else(|| self.per_power().map(|_| Bound::Repetitions(counters.power))),
        )
    }

    pub(crate) const fn identified(mut self, id: usize) -> Self {
        self.id = id;
        self
    }

    pub(crate) const fn warn_when(mut self, warning: ActivationWarning) -> Self {
        self.warning = Some(warning);
        self
    }

    pub(crate) const fn usable_by(mut self, activator: Activator) -> Self {
        self.activator = activator;
        self
    }

    pub fn usable(&self, owner: trace7_catalog::Side, actor: trace7_catalog::Side) -> bool {
        match self.activator {
            Activator::Owner => owner == actor,
            Activator::Corp => actor == trace7_catalog::Side::Corp,
            Activator::Runner => actor == trace7_catalog::Side::Runner,
            Activator::Either => true,
        }
    }

    pub(crate) const fn keep_pass(mut self, coverage: PassCoverage) -> Self {
        self.pass_coverage = Some(coverage);
        self
    }

    pub(crate) const fn pay_extra(mut self, cost: &'static ExtraCost) -> Self {
        self.extra = Some(cost);
        self.single_click = false;
        self
    }

    pub(crate) const fn once(mut self) -> Self {
        self.once = true;
        self
    }

    pub const fn mark_on_activation(&self) -> bool {
        self.once
    }

    pub(crate) const fn mode(mut self, id: &'static str, order: u8) -> Self {
        self.single_click = false;
        self.mode = Some(AbilityMode {
            id: Some(id),
            order: Some(order),
        });
        self
    }

    pub(crate) const fn named(mut self, id: &'static str) -> Self {
        self.mode = Some(AbilityMode {
            id: Some(id),
            order: None,
        });
        self
    }

    pub(crate) const fn ordered(mut self, order: u8) -> Self {
        self.mode = Some(AbilityMode {
            id: None,
            order: Some(order),
        });
        self
    }

    pub(crate) const fn requires(mut self, requirement: Requirement) -> Self {
        self.requirement = Some(requirement);
        self
    }

    pub(crate) const fn useful_when(mut self, condition: Requirement) -> Self {
        self.useful_when = Some(condition);
        self
    }

    pub fn encounter(&self) -> Option<Encounter> {
        match self.activation {
            Activation::Encounter(interaction) => Some(interaction),
            Activation::Resolve(_)
            | Activation::PerPower(_)
            | Activation::CashOut(_)
            | Activation::Move(_)
            | Activation::ShuffleHeld
            | Activation::InstallFromHost(_) => None,
        }
    }

    /// The two printed Runner break interfaces lose their trigger clicks.
    /// The quantity still belongs to the activation for quotes and funding.
    pub fn break_click_loss(&self) -> Option<u8> {
        match (self.cost, self.encounter()?) {
            (Cost::Click(n), Encounter::Break { .. } | Encounter::BreakType { .. }) => Some(n),
            _ => None,
        }
    }

    /// The activation, including its full tax, must be funded from stealth.
    pub fn stealth_break(&self) -> Option<(crate::ice::BreakLimit, i16)> {
        let Cost::Stealth(price) = self.cost else {
            return None;
        };
        match self.encounter()? {
            Encounter::Interface(limit) => Some((limit, price)),
            Encounter::Sweep => Some((crate::ice::BreakLimit::Any, price)),
            _ => None,
        }
    }

    /// Pick a replacement, then pay on the installed copy before returning it.
    pub(crate) const fn swap_program(
        filter: crate::selection::Program,
        price: i16,
        quote: fn(Counters) -> Offer,
    ) -> Self {
        Self {
            activation: Activation::Move(ProgramMove::Swap(filter)),
            requirement: Some(Requirement::ProgramInGrip(filter)),
            ..action(Cost::Pay(price), &[], quote)
        }
    }

    pub(crate) const fn rehost_ice(price: i16, quote: fn(Counters) -> Offer) -> Self {
        Self {
            activation: Activation::Move(ProgramMove::Rehost),
            requirement: Some(Requirement::MoveHost),
            ..action(Cost::Pay(price), &[], quote)
        }
    }

    pub(crate) const fn shuffle_held(quote: fn(Counters) -> Offer) -> Self {
        Self {
            activation: Activation::ShuffleHeld,
            requirement: Some(Requirement::HostedPile),
            ..action(Cost::TrashAndPay(0), &[], quote)
        }
    }

    pub(crate) const fn install_from_host(discount: i16, quote: fn(Counters) -> Offer) -> Self {
        Self {
            activation: Activation::InstallFromHost(discount),
            ..action(Cost::TrashAndPay(0), &[], quote)
        }
    }

    pub fn release_discount(&self) -> Option<i16> {
        if let Activation::InstallFromHost(n) = self.activation {
            Some(n)
        } else {
            None
        }
    }

    pub fn shuffles_held(&self) -> bool {
        matches!(self.activation, Activation::ShuffleHeld)
    }

    pub fn proposed_move(&self) -> Option<(ProgramMove, i16)> {
        match (self.activation, self.cost) {
            (Activation::Move(intent), Cost::Pay(n)) => Some((intent, n)),
            _ => None,
        }
    }

    pub fn central_access_target(&self) -> Option<(u8, u8)> {
        match (self.cost, self.effects()) {
            (Cost::Power(cost), [Effect::AssignCentralAccess(amount)]) => Some((cost, *amount)),
            _ => None,
        }
    }

    pub fn returns_held(&self) -> bool {
        matches!(
            (self.cost, self.effects()),
            (Cost::TrashAndPay(0), [Effect::RetrieveStored])
        )
    }

    /// Preserve the signed request for these same activations. Older
    /// versions described part of the trigger cost as an instruction.
    pub fn prior_trash_sequence(&self) -> Option<(Cost, &'static [Effect])> {
        use crate::{RunnerEffect, selection::RunBoost};
        if self.returns_held() {
            return Some((
                Cost::Pay(0),
                &[Effect::RetrieveStored, Effect::TrashSourceAsCost],
            ));
        }
        if matches!(
            (self.cost, self.effects()),
            (
                Cost::TrashAndPay(0),
                [Effect::Runner(RunnerEffect::RunBoost(RunBoost::Grip))]
            )
        ) {
            return Some((
                self.cost,
                &[Effect::Runner(RunnerEffect::RunBoost(RunBoost::Bind(
                    crate::Event::Activated,
                )))],
            ));
        }
        None
    }

    pub fn effects(&self) -> &'static [Effect] {
        match self.activation {
            Activation::Resolve(effects) => effects,
            Activation::Encounter(_)
            | Activation::PerPower(_)
            | Activation::CashOut(_)
            | Activation::Move(_)
            | Activation::ShuffleHeld
            | Activation::InstallFromHost(_) => &[],
        }
    }

    pub fn per_power(&self) -> Option<&'static PerPower> {
        match self.activation {
            Activation::PerPower(sequence) => Some(sequence),
            _ => None,
        }
    }

    pub fn cash_out_effect(&self, counters: Counters) -> Option<Effect> {
        match self.activation {
            Activation::CashOut(bind) => Some(bind(counters)),
            _ => None,
        }
    }

    pub fn runs(&self) -> crate::RunSteps {
        crate::RunSteps::new(self.effects())
    }

    pub fn run_target(&self) -> Option<Target> {
        Some(self.runs().next()?.run.target)
    }
}

pub(crate) const fn action(
    cost: Cost,
    effects: &'static [Effect],
    quote: fn(Counters) -> Offer,
) -> Ability {
    Ability {
        id: 0,
        cost,
        quote,
        payout: None,
        pump: None,
        activation: Activation::Resolve(effects),
        single_click: false,
        mode: None,
        activator: Activator::Owner,
        extra: None,
        once: false,
        requirement: None,
        useful_when: None,
        pass_coverage: None,
        warning: None,
    }
}

/// X is chosen from the priced menu. The unbound ability checks the
/// minimum credit or counter requirement before enumerating legal values.
pub(crate) const fn per_row(extra: AdditionalCost, quote: fn(Counters) -> Offer) -> Ability {
    encounter(extra.minimum(), Encounter::PerRow(extra), quote)
}

pub(crate) const fn encounter(
    cost: Cost,
    interaction: Encounter,
    quote: fn(Counters) -> Offer,
) -> Ability {
    Ability {
        activation: Activation::Encounter(interaction),
        ..action(cost, &[], quote)
    }
}

pub(crate) const fn click(effects: &'static [Effect], quote: fn(Counters) -> Offer) -> Ability {
    Ability {
        single_click: true,
        ..action(Cost::Click(1), effects, quote)
    }
}

/// The full credit balance is bound before trashing the source.
pub(crate) const fn cash_out_credits(cost: Cost, quote: fn(Counters) -> Offer) -> Ability {
    Ability {
        payout: Some(crate::economy::Payout::TakeAllPlus(0)),
        ..cash_out(cost, |p| Effect::Gain(p.credits), quote)
    }
}

/// Both signed terms and execution bind the same choice on this copy.
/// Capturing counters before trashing a source is one common use.
pub(crate) const fn bound_action(
    cost: Cost,
    bind: fn(Counters) -> Effect,
    quote: fn(Counters) -> Offer,
) -> Ability {
    Ability {
        activation: Activation::CashOut(bind),
        ..action(cost, &[], quote)
    }
}

pub(crate) use bound_action as cash_out;

/// Only facts that can be shown to the player inspecting this ability.
#[derive(Clone, Copy, Debug, Default)]
pub struct Counters {
    pub held: bool,
    pub runner_resource: bool,
    pub credits: i16,
    pub viruses: i16,
    pub physical_viruses: i16,
    pub installed_hq: bool,
    pub advancement: i16,
    pub power: i16,
    pub bad_pub: u8,
    pub runner_credits: i16,
    pub damage_points: u16,
    pub trashed_program: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Text {
    Credits(&'static str, i16),
    Opaque(&'static str, &'static str),
    Key(&'static str),
    Join(&'static Self, &'static Self),
    Series(&'static [Self]),
    Plus(&'static Self, &'static Self),
    Separated(&'static str, &'static Self, &'static Self),
    Spaced(&'static Self, &'static Self),
    Nested(&'static str, &'static str, Option<i32>),
    Wrapped(&'static str, &'static Self),
    Number(&'static str, i32),
    Count(&'static str, i32),
    Signed(&'static str, i32),
    Numbers(&'static str, i32, i32),
    GainAndDraw { credits: i16, cards: i16 },
    WithNumber(&'static str, &'static Text, i32),
    NumberAndSource(&'static str, i32),
    Card(&'static str, trace7_catalog::PrintId),
    Source(&'static str),
    Alias(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub enum Label {
    Full,
    Brief,
    Custom(Text),
}

#[derive(Clone, Copy, Debug)]
pub enum Badge {
    Effect,
    Hidden,
    Verb(Text),
}

#[derive(Clone, Copy, Debug)]
pub enum Quick {
    TrashAndCounter,
    TrashAndGrip,
    RemoveProgram,
    RezPrice,
    Forfeit,
    RemoveSelf,
    Clicks,
    Pay,
    TrashAndPay,
    Spend,
    SpendForCredits,
    SpendOnce,
    Trash,
}

/// When a disabled quick action still belongs on the current ice.
/// An offer can be relevant even when the owner cannot yet pay it.
#[derive(Clone, Copy, Debug)]
pub enum QuickTarget {
    Encounter,
    Matching(crate::Class),
    PumpToBreak,
}

/// Payment and storage for abilities using the pump shortcut. Their
/// actual lifetime depends on the recipient and live rules window.
#[derive(Clone, Copy, Debug)]
pub enum PumpOffer {
    Boost,
    Grip(i16),
    Stored,
}

/// Public terms shared by selectable and disabled actions. Keep translation
/// keys here and build the protocol messages only at the view boundary.
#[derive(Clone, Copy, Debug)]
pub struct Offer {
    pub effect: Text,
    pub detail: Option<Text>,
    pub note: Option<&'static str>,
    pub cost: Option<Text>,
    pub label: Label,
    pub badge: Badge,
    pub cue: Option<&'static str>,
    pub credit_gain: bool,
    pub regain_clicks: bool,
    pub stores: Option<&'static str>,
    pub quick: Option<Quick>,
    pub blocked_at_ice: Option<QuickTarget>,
    pub dynamic: Option<&'static str>,
    /// Expose a separate credit quote for clients planning a paid ability.
    /// Some activations present the price only in their localized terms.
    pub quote_credits: bool,
}

impl Offer {
    /// Only direct paid shortcuts with another independent activation can
    /// accept a second press. The board still needs a unique legal choice.
    pub fn repeating_quick(&self, cost: Cost) -> bool {
        matches!(
            (self.quick, cost),
            (Some(Quick::Pay), Cost::Pay(_))
                | (Some(Quick::SpendForCredits), _)
                | (Some(Quick::Spend), Cost::Virus(_))
        )
    }

    pub const fn new(effect: Text) -> Self {
        Self {
            effect,
            detail: None,
            note: None,
            cost: None,
            label: Label::Full,
            badge: Badge::Effect,
            cue: None,
            credit_gain: false,
            regain_clicks: false,
            stores: None,
            quick: None,
            blocked_at_ice: None,
            dynamic: None,
            quote_credits: true,
        }
    }

    pub const fn gain(amount: i32) -> Self {
        Self {
            credit_gain: true,
            ..Self::new(Text::Number("Gain {0}₡", amount))
        }
    }
}

/// Click to take up to the printed amount. These cards trash on empty.
pub(crate) const fn collect<const N: i16>() -> Ability {
    click(const { &[Effect::Take(N)] }, |p| Offer {
        detail: Some(Text::Key("Trashed when empty")),
        credit_gain: true,
        ..Offer::new(Text::Number("Take {0}₡", p.credits.min(N) as i32))
    })
    .income()
}

/// Printed terms of a heap install. A trade requires a program to be
/// trashed before this card unless one was already trashed this turn.
#[derive(Clone, Copy, Debug)]
pub struct HeapInstall {
    pub accepts: fn(trace7_catalog::PrintId) -> bool,
    pub discount: i16,
    pub prompt: &'static str,
    pub trade_hint: Option<&'static str>,
}
