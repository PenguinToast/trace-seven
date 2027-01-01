//! The offer and the debit visit the same modifiers. A dry run only
//! needs the total. At commitment, freeze the contributing sources before
//! a credit reaction can change them. Attribution is by copy, disclosure
//! by viewer when the installation or play is recorded.
use super::{Grant, Terms};
use crate::play::EventWindow;
use crate::runner::{self, discount, modifiers, program_hosts as hosts};
use crate::{Game, Kind, Piece, PrintId, Result, definition};
use crate::{Source, terms::PriceQuote};
use serde::{Deserialize, Serialize};
use trace7_cards::Modifier;

/// Both ordinary and additional charges are sums of signed adjustments.
/// Only commitment needs the contributing copies. Applying a modifier
/// changes its subtotal and, when requested, its receipt in one step.
struct Subtotal<'a> {
    value: i16,
    parts: Option<&'a mut Adjustments>,
}

impl<'a> Subtotal<'a> {
    fn new(value: i16, parts: Option<&'a mut Adjustments>) -> Self {
        Self { value, parts }
    }

    fn apply(&mut self, source: &Piece, amount: i16) {
        self.value = self.value.saturating_add(amount);
        if amount != 0
            && let Some(parts) = &mut self.parts
        {
            parts.0.push((Some(source.into()), amount));
        }
    }
}

pub(crate) fn extra_cost(g: &Game, p: &Piece) -> i16 {
    additional(g, p, &g.runner_state.installation, None)
}

/// A title named by a scored agenda is public. The grip it might tax
/// remains private. A heap play must exclude itself from the repeat test.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Serialize)]
enum Fee {
    Named(PrintId, i16),
    Repeated(i16),
}

impl Fee {
    fn amount(self, print: PrintId, repeated: bool) -> i16 {
        match self {
            Self::Named(id, n) if print == id => n,
            Self::Repeated(n) if repeated => n,
            _ => 0,
        }
    }
}

fn named_taxes(g: &Game) -> impl Iterator<Item = (&Piece, Fee)> {
    g.named_cards
        .iter()
        .filter_map(|&(uid, named)| {
            let p = g.corp.scored.iter().find(|p| p.uid == uid)?;
            Some((p, named))
        })
        .flat_map(|(p, named)| {
            modifiers(p).iter().filter_map(move |m| match *m {
                Modifier::NamedRunnerTax(n) => Some((p, Fee::Named(named, n))),
                _ => None,
            })
        })
}

fn repeat_taxes(g: &Game) -> impl Iterator<Item = (&Piece, Fee)> {
    g.corp_sources().flat_map(|p| {
        g.ability_text(p)
            .into_iter()
            .flat_map(|d| d.modifiers)
            .filter_map(move |m| match *m {
                Modifier::RepeatEventTax(n) => Some((p, Fee::Repeated(n))),
                _ => None,
            })
    })
}

fn additional(g: &Game, p: &Piece, terms: &Terms, parts: Option<&mut Adjustments>) -> i16 {
    let event = p.id.card().kind == Kind::Event;
    // A grant that covers all install costs also waives the additional fees.
    if !event && terms.free() {
        return 0;
    }
    let repeated = event
        && g.runner
            .discard
            .iter()
            .any(|q| q.id == p.id && q.uid != p.uid);
    let mut total = Subtotal::new(0, parts);
    for (source, fee) in named_taxes(g) {
        total.apply(source, fee.amount(p.id, repeated));
    }
    if terms.selected_from_heap(p.uid) || g.runner.discard.iter().any(|q| q.uid == p.uid) {
        for (source, m) in runner::modifier_sources(g) {
            total.apply(source, heap_adjustment(m, source.power, event));
        }
    }
    if repeated {
        for (source, fee) in repeat_taxes(g) {
            total.apply(source, fee.amount(p.id, repeated));
        }
    }
    total.value
}

/// A discount can take the ordinary cost to zero. Additional costs
/// are applied afterwards. Keep the signed values for X and the receipt.
pub(in crate::runner) struct Price {
    pub(super) ordinary: i16,
    pub(super) additional: i16,
}

impl Price {
    pub(super) fn minimum(&self) -> i16 {
        self.additional.max(0)
    }

    pub(super) fn for_placement(
        g: &Game,
        p: &Piece,
        terms: &Terms,
        ordinary: i16,
        parts: Option<&mut Adjustments>,
    ) -> Self {
        let mut total = Subtotal::new(ordinary, parts);
        if let Some((source, rule)) = hosts::host_rule(g, p) {
            total.apply(source, -rule.discount);
        }
        // Before a virus decision this is only a preview. An accepted
        // payment becomes a grant and a declined one contributes nothing.
        let virus = discount::virus(g, p, terms).unwrap_or(0);
        Self {
            ordinary: total.value - virus,
            additional: additional(g, p, terms, total.parts),
        }
    }

    pub(in crate::runner) fn discounted(&self, amount: i16) -> i16 {
        self.ordinary
            .saturating_sub(amount)
            .max(0)
            .saturating_add(self.additional)
            .max(0)
    }
}

pub(in crate::runner) fn price(g: &Game, p: &Piece) -> Price {
    price_with(g, p, None)
}

fn ordinary(g: &Game, p: &Piece, terms: &Terms, mut parts: Option<&mut Adjustments>) -> i16 {
    let adjusted = adjusted_for(g, p.id, terms, parts.as_deref_mut());
    let mut total = Subtotal::new(adjusted.ordinary, parts);
    total.apply(p, -adjusted.printed.total(g));
    total.value
}

fn price_with(g: &Game, p: &Piece, parts: Option<&mut Adjustments>) -> Price {
    g.runner_state.installation.price(g, p, parts)
}

impl Terms {
    pub(super) fn price(&self, g: &Game, p: &Piece, mut parts: Option<&mut Adjustments>) -> Price {
        Price::for_placement(
            g,
            p,
            self,
            ordinary(g, p, self, parts.as_deref_mut()),
            parts,
        )
    }
}

pub fn cost(g: &Game, p: &Piece) -> i16 {
    price(g, p).discounted(0)
}

pub fn printed_cost(g: &Game, id: PrintId) -> i16 {
    adjusted(g, id).signed(g).max(0)
}

impl Game {
    /// A standing play uses the actual copy but has no grant, paid
    /// reduction or counter decision from another action in progress.
    pub fn runner_hand_cost(&self, p: &Piece) -> i16 {
        Terms::default().price(self, p, None).discounted(0)
    }
}

/// Intrinsic reductions come from the incoming print. A replacement
/// menu can lose a breaker, so keep the rate until the rig is known.
#[derive(Default)]
struct PrintedReductions {
    fixed: i16,
    per_breaker: i16,
}

impl PrintedReductions {
    fn total(&self, g: &Game) -> i16 {
        self.amount(|| g.rig.iter().filter(|p| contributes(p)).count())
    }

    fn amount(&self, breakers: impl FnOnce() -> usize) -> i16 {
        if self.per_breaker == 0 {
            return self.fixed;
        }
        self.fixed + breakers() as i16 * self.per_breaker
    }
}

#[derive(Default)]
pub(super) struct Adjusted {
    ordinary: i16,
    printed: PrintedReductions,
}

impl Adjusted {
    pub(super) fn signed(&self, g: &Game) -> i16 {
        self.ordinary - self.printed.total(g)
    }

    pub(super) fn per_breaker(&self) -> i16 {
        self.printed.per_breaker
    }

    pub(super) fn before_breakers(&self) -> i16 {
        (self.ordinary - self.printed.fixed).max(0)
    }
}

pub(super) fn contributes(p: &Piece) -> bool {
    p.faceup && p.id.card().has_subtype("icebreaker")
}

/// First-install history belongs to the turn. A trashed program still
/// used the first program slot and an earlier resource used only the
/// general slot. Neither statement depends on which cards remain installed.
#[derive(Clone, Copy, Default, Debug, Hash, PartialEq, Serialize)]
struct InstallHistory {
    any: bool,
    equipment: bool,
    program: bool,
    identity: bool,
}

impl InstallHistory {
    fn current(g: &Game) -> Self {
        let program = g.runner_state.this_turn.installed_program == Some(g.serial);
        let equipment = program || g.runner_state.this_turn.installed_hardware == Some(g.serial);
        Self {
            any: equipment || g.runner_state.installed_resource == Some(g.serial),
            equipment,
            program,
            identity: g.runner.identity.used == Some(g.serial),
        }
    }

    fn identity_rebate(self, source: PrintId, incoming: PrintId) -> i16 {
        if self.identity {
            return 0;
        }
        definition(source)
            .and_then(|d| d.bonuses.first_install_discount)
            .map_or(0, |amount| amount(incoming))
    }

    fn discount(self, kind: Kind, modifier: Modifier) -> i16 {
        match modifier {
            Modifier::ProgramDiscount(n) if kind == Kind::Program => n,
            Modifier::FirstProgramDiscount(n) if kind == Kind::Program && !self.program => n,
            Modifier::FirstHardwareOrProgramDiscount(n)
                if matches!(kind, Kind::Program | Kind::Hardware) && !self.equipment =>
            {
                n
            }
            _ => 0,
        }
    }
}

pub(super) fn first_install_amount(g: &Game, id: PrintId) -> i16 {
    InstallHistory::current(g).identity_rebate(g.runner.identity.id, id)
}

pub(super) fn first_install(g: &Game) -> bool {
    !InstallHistory::current(g).any
}

/// These taxes can all be observed without showing the proposed card.
/// The live copy is retained only for attributing the actual charge.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Serialize)]
enum InstallTax {
    Technology(i16),
    First(i16),
    Resource(i16),
    Physical(i16),
}

impl InstallTax {
    fn amount(self, id: PrintId, history: InstallHistory) -> i16 {
        let card = id.card();
        match self {
            Self::Technology(n) if technology(id) => n,
            Self::First(n) if !history.any => n,
            Self::Resource(n) if card.kind == Kind::Resource => n,
            Self::Physical(n) if card.kind == Kind::Resource && !card.has_subtype("virtual") => n,
            _ => 0,
        }
    }
}

fn install_taxes(g: &Game) -> impl Iterator<Item = (&Piece, InstallTax)> {
    let standing = g.corp_sources().flat_map(|source| {
        modifiers(source).iter().filter_map(move |&m| {
            let tax = match m {
                Modifier::TechnologyInstallTax(n) => InstallTax::Technology(n),
                Modifier::FirstInstallPerPower(n) => InstallTax::First(n * source.power),
                _ => return None,
            };
            Some((source, tax))
        })
    });
    let currents = g.currents().flat_map(|source| {
        g.ability_text(source)
            .into_iter()
            .flat_map(|d| d.modifiers)
            .filter_map(move |&m| {
                if let Modifier::ResourceInstallTax(n) = m {
                    Some((source, InstallTax::Resource(n)))
                } else {
                    None
                }
            })
    });
    let physical = g.agenda_modifiers().filter_map(|(source, m)| {
        if let Modifier::PhysicalResourceTax(n) = m {
            Some((source, InstallTax::Physical(n)))
        } else {
            None
        }
    });
    standing.chain(currents).chain(physical)
}

fn heap_adjustment(m: Modifier, power: i16, event: bool) -> i16 {
    match m {
        Modifier::FromHeapDiscount(n) => -n,
        Modifier::HeapInstallTaxPerPower if !event => power,
        _ => 0,
    }
}

pub(in crate::runner) fn technology(id: PrintId) -> bool {
    let p = id.card();
    matches!(p.kind, Kind::Program | Kind::Hardware)
        || (p.kind == Kind::Resource && p.has_subtype("virtual"))
}

pub(crate) fn event_adjustment(g: &Game) -> i16 {
    let mut total = Subtotal::new(0, None);
    event_modifiers(g, &mut total);
    total.value
}

fn event_modifiers(g: &Game, total: &mut Subtotal<'_>) {
    for (source, amount) in g.play_tax_sources() {
        total.apply(source, amount);
    }
    for (source, m) in runner::modifier_sources(g) {
        if let Modifier::EventDiscount(n) = m {
            total.apply(source, -n);
        }
    }
}

pub(super) fn adjusted(g: &Game, id: PrintId) -> Adjusted {
    adjusted_for(g, id, &g.runner_state.installation, None)
}

/// Read install discounts before paying or marking a first install. The menu
/// only needs their sum. A recorded payment also needs each physical source.
fn install_adjustments(g: &Game, id: PrintId, total: &mut Subtotal<'_>) {
    let turn = InstallHistory::current(g);
    let identity = &g.runner.identity;
    if !g.suppressed(identity.uid) {
        total.apply(identity, -turn.identity_rebate(identity.id, id));
    }
    let kind = id.card().kind;
    if matches!(kind, Kind::Program | Kind::Hardware) {
        for (source, modifier) in runner::modifier_sources(g) {
            total.apply(source, -turn.discount(kind, modifier));
        }
    }
    for (source, tax) in install_taxes(g) {
        total.apply(source, tax.amount(id, turn));
    }
}

pub(super) fn adjusted_for(
    g: &Game,
    id: PrintId,
    terms: &Terms,
    parts: Option<&mut Adjustments>,
) -> Adjusted {
    let card = id.card();
    if terms.free() && card.kind != Kind::Event {
        return Adjusted::default();
    }
    // Apply discounts for an event's own text and active effects together.
    let mut price = Subtotal::new(card.cost.unwrap_or_default(), parts);
    if card.kind == Kind::Event {
        event_modifiers(g, &mut price);
    } else {
        // The grant and any paid reductions already belong to the install.
        // Settle their frozen sources after the live modifiers.
        price.value -= terms.discount();
        install_adjustments(g, id, &mut price);
    }
    Adjusted {
        ordinary: price.value,
        printed: printed_discount(g, id),
    }
}

fn printed_discount(g: &Game, id: PrintId) -> PrintedReductions {
    printed_reductions(
        id,
        !g.this_turn.successful.is_empty(),
        || g.this_turn.successful.servers().iter().any(|s| s == "hq"),
        || runner::link(g),
        || g.server("hq").map_or(0, |s| s.ice.len()),
    )
}

// Resolve only the facts this print uses. Link and server scans are unnecessary
// for almost all live quotes.
fn printed_reductions(
    id: PrintId,
    successful: bool,
    successful_hq: impl Fn() -> bool,
    link: impl Fn() -> i16,
    hq_ice: impl Fn() -> usize,
) -> PrintedReductions {
    let mut amount = 0;
    let mut per_breaker = 0;
    if let Some(d) = definition(id) {
        for &m in d.modifiers {
            match m {
                Modifier::SuccessfulRunDiscount(n) if successful => amount += n,
                Modifier::DiscountAfterHq(n) if successful_hq() => amount += n,
                Modifier::LinkDiscount(n) => amount += link() * n,
                Modifier::HqIceDiscount(n) => amount += hq_ice() as i16 * n,
                Modifier::IcebreakerDiscount(n) => per_breaker += n,
                _ => {}
            }
        }
    }
    PrintedReductions {
        fixed: amount,
        per_breaker,
    }
}

/// Public inputs to a hypothetical play. Additional taxes keep their
/// trigger because both the title and the heap can change in a forecast.
#[derive(Clone, Debug, Default, Hash, PartialEq, Serialize)]
pub struct RunnerPrices {
    installs: InstallHistory,
    install_taxes: Vec<InstallTax>,
    successful_hq: bool,
    adjustment: i16,
    fees: Vec<Fee>,
    current_lock: Option<PrintId>,
    double_discount: bool,
    pub funds: crate::pay::EventFunds,
}

impl RunnerPrices {
    pub fn first_install_available(&self) -> bool {
        !self.installs.any
    }

    fn fees(&self, id: PrintId, repeated: bool) -> i16 {
        self.fees
            .iter()
            .map(|fee| fee.amount(id, repeated))
            .fold(0, i16::saturating_add)
    }

    pub(crate) fn policy_adjustment<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_i16(self.adjustment)
    }

    pub(crate) fn observe(g: &Game) -> Self {
        Self {
            installs: InstallHistory::current(g),
            install_taxes: install_taxes(g).map(|(_, tax)| tax).collect(),
            successful_hq: g.this_turn.successful.servers().iter().any(|s| s == "hq"),
            adjustment: event_adjustment(g),
            fees: named_taxes(g)
                .chain(repeat_taxes(g))
                .map(|(_, fee)| fee)
                .collect(),
            current_lock: g.current_lock(),
            double_discount: g.double_event_discount(),
            funds: crate::pay::EventFunds::observe(g),
        }
    }

    fn available(&self, window: EventWindow<'_>) -> crate::pay::EventFunds {
        match window {
            EventWindow::AfterPlay {
                paid,
                refreshed: true,
            } => paid.remaining.refreshed(),
            EventWindow::AfterPlay { paid, .. } => paid.remaining,
            _ => self.funds.refreshed(),
        }
    }
}

/// Installation projections quote only fixed-price, paid purchases.
/// The source discount applies to the ordinary charge, never the fees.
#[derive(Clone, Copy)]
pub enum InstallFrom {
    Standard(i64),
    Heap(i64),
}

#[derive(Clone, Copy)]
pub enum InstallWindow {
    Current,
    AfterInstall(PrintId),
    AfterProgram,
    NextTurn,
    NextTurnAfterProgram,
}

impl InstallWindow {
    /// Discounts and recurring installation credits renew together.
    pub fn next_turn(self) -> bool {
        matches!(self, Self::NextTurn | Self::NextTurnAfterProgram)
    }
}

impl crate::observation::Observation {
    /// The caller supplies the surviving, faceup rig of this branch.
    /// Projected purchases can remove a sponsor or add a new modifier.
    pub fn projected_install_cost<'a>(
        &self,
        id: PrintId,
        from: InstallFrom,
        window: InstallWindow,
        rig: impl Iterator<Item = &'a crate::observation::Card> + Clone,
    ) -> Option<i64> {
        let kind = id.card().kind;
        if !matches!(kind, Kind::Program | Kind::Resource | Kind::Hardware) {
            return None;
        }
        let r = &self.runner;
        let terms = &r.prices;
        let current_turn = !window.next_turn();
        let mut history = if current_turn {
            terms.installs
        } else {
            InstallHistory::default()
        };
        match window {
            InstallWindow::AfterInstall(prior) => {
                history.any = true;
                history.program |= prior.card().kind == Kind::Program;
                history.equipment |= history.program || prior.card().kind == Kind::Hardware;
                history.identity |= r
                    .active_identity
                    .is_some_and(|source| history.identity_rebate(source, prior) > 0);
            }
            InstallWindow::AfterProgram | InstallWindow::NextTurnAfterProgram => {
                history.any = true;
                history.equipment = true;
                history.program = true;
            }
            InstallWindow::Current | InstallWindow::NextTurn => {}
        }
        let (discount, heap) = match from {
            InstallFrom::Standard(n) => (n, false),
            InstallFrom::Heap(n) => (n, true),
        };
        let mut ordinary = id
            .card()
            .cost?
            .saturating_sub(i16::try_from(discount).ok()?);
        let mut additional = terms.fees(id, false);
        if let Some(source) = r.active_identity {
            ordinary = ordinary.saturating_sub(history.identity_rebate(source, id));
        }
        let sources = r
            .active_identity
            .map(|print| (print, r.identity_counters.power))
            .into_iter()
            .chain(
                rig.clone()
                    .filter(|p| !p.suppressed)
                    .filter_map(|p| Some((p.borrowed_print.or(p.id)?, p.counters.power))),
            )
            .chain(r.active_current.map(|print| (print, 0)));
        for (source, power) in sources {
            let Some(d) = definition(source) else {
                continue;
            };
            for &m in d.modifiers {
                ordinary = ordinary.saturating_sub(history.discount(kind, m));
                if heap {
                    additional = additional.saturating_add(heap_adjustment(m, power as i16, false));
                }
            }
        }
        for tax in &terms.install_taxes {
            ordinary = ordinary.saturating_add(tax.amount(id, history));
        }
        let printed = printed_reductions(
            id,
            current_turn && r.successful_run,
            || current_turn && terms.successful_hq,
            || r.link as i16,
            || {
                self.servers
                    .iter()
                    .find(|s| s.id == "hq")
                    .map_or(0, |s| s.ice.len())
            },
        );
        let reduction = printed.amount(|| {
            rig.filter(|p| p.id.is_some_and(|id| id.card().has_subtype("icebreaker")))
                .count()
        });
        Some(i64::from(
            Price {
                ordinary: ordinary - reduction,
                additional,
            }
            .discounted(0),
        ))
    }
}

/// A play removes the event and any damage cost from grip. Keep the
/// actual split and remaining accounts for later steps in this branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProjectedEvent {
    pub print: PrintId,
    pub price: i64,
    pub debit: crate::pay::EventDebit,
    pub remaining: crate::pay::EventFunds,
    pub cards: usize,
    pub clicks: u8,
}

impl crate::observation::Observation {
    /// Forecast an event from grip at the start of a turn with the public
    /// board held fixed. The Corp can propose one installation before then.
    /// Unknown prerequisites remain possible. A lethal additional cost is
    /// legal, but cannot lead to an access.
    pub fn opening_event(&self, id: PrintId, proposed_ice: Option<&str>) -> Option<ProjectedEvent> {
        self.projected_event(id, proposed_ice, EventWindow::Opening)
    }

    /// Prior choices determine the play conditions, the live heap and
    /// unspent accounts. The caller accounts for the route itself.
    pub fn projected_event(
        &self,
        id: PrintId,
        proposed_ice: Option<&str>,
        window: EventWindow<'_>,
    ) -> Option<ProjectedEvent> {
        let grip = match window {
            EventWindow::AfterPlay { paid, .. } => self.runner.hand_size.checked_sub(paid.cards)?,
            _ => self.runner.hand_size,
        };
        let quote = self.event_quote(id, proposed_ice, window)?;
        (grip >= quote.cards).then_some(quote)
    }

    /// For searches with hypothetical draws, reserve the quoted cards
    /// at the play step. No current grip size or hidden title is assumed.
    pub fn event_quote(
        &self,
        id: PrintId,
        proposed_ice: Option<&str>,
        window: EventWindow<'_>,
    ) -> Option<ProjectedEvent> {
        use crate::play::{Requirements, current_block};
        let d = definition(id)?;
        let runner = &self.runner;
        let terms = &runner.prices;
        if id.card().kind != Kind::Event
            || current_block(id, || terms.current_lock).is_some()
            || matches!(self.event_requirements(d, window), Requirements::Blocked(_))
        {
            return None;
        }
        let successful = match window {
            EventWindow::AfterRuns(visits) => Some(visits),
            _ => None,
        };
        let discount = printed_reductions(
            id,
            successful.is_some_and(|v| !v.is_empty()),
            || successful.is_some_and(|v| v.servers().iter().any(|s| s == "hq")),
            || runner.link as i16,
            || {
                self.servers
                    .iter()
                    .find(|s| s.id == "hq")
                    .map_or(0, |s| s.ice.len())
                    + usize::from(proposed_ice == Some("hq"))
            },
        );
        let repeated = window.used(id)
            || !terms.fees.is_empty() && runner.discard.iter().any(|card| card.id == Some(id));
        let additional = terms.fees(id, repeated);
        let price = Price {
            ordinary: id.card().cost?.saturating_add(terms.adjustment) - discount.fixed,
            additional,
        };
        let price = i64::from(price.discounted(0));
        let mut remaining = terms.available(window);
        Some(ProjectedEvent {
            print: id,
            price,
            debit: remaining.pay(id, price),
            remaining,
            cards: 1 + d.additional_grip_cost(),
            clicks: crate::state::event_clicks(id, || terms.double_discount),
        })
    }
}

/// A price trace is collected only for a recorded move. Its ordinary
/// surcharge or reduction is signed. A mandatory fee has its own floor.
#[derive(Default)]
pub(super) struct Adjustments(Vec<(Option<Source>, i16)>);

impl Adjustments {
    fn checked(
        mut self,
        p: &Piece,
        base: i16,
        price: &Price,
        reduction: i16,
    ) -> Result<PriceQuote> {
        // The incoming print's own reduction applies before contributions
        // from other cards. Preserve their relative order at the zero floor.
        if let Some(i) = self
            .0
            .iter()
            .position(|(s, n)| *n < 0 && s.is_some_and(|s| s.uid == p.uid))
        {
            self.0[..=i].rotate_right(1);
        }
        let net = i32::from(price.ordinary) - i32::from(base) - i32::from(reduction)
            + i32::from(price.additional);
        let quote = PriceQuote::checked(p.uid, base, net, price.minimum(), self.0)?;
        if quote.paid != price.discounted(reduction) {
            return Err("Runner charge does not match its adjustments");
        }
        Ok(quote)
    }
}

/// The historical checkpoint stores positive reductions. Retain those
/// keys and signs at the save boundary. An increase has a negative reduction.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct InstallCharge {
    pub(super) fee: i16,
    intrinsic: i16,
    grant: i16,
    discounts: Vec<(Source, i16)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    chosen_x: Option<i16>,
}

impl InstallCharge {
    pub(super) fn fixed(g: &Game, p: &Piece) -> Result<Self> {
        if g.activity.is_none() {
            return Ok(Self {
                fee: cost(g, p),
                ..Self::default()
            });
        }
        let mut parts = Adjustments::default();
        let price = price_with(g, p, Some(&mut parts));
        Self::settle(g, p, price, parts, None)
    }

    pub(super) fn variable(g: &Game, p: &Piece, price: runner::PowerPrice, x: i16) -> Result<Self> {
        let fee = price.cost(x);
        if g.activity.is_none() {
            return Ok(Self {
                fee,
                ..Self::default()
            });
        }
        // The saved question owns X's price. An older question may not
        // describe exactly today's modifiers. Never reopen or reprice it.
        let mut parts = Adjustments::default();
        let mut live = price_with(g, p, Some(&mut parts));
        live.ordinary = live.ordinary.saturating_add(x);
        if live.discounted(0) != fee || live.minimum() != price.minimum {
            return Ok(Self {
                fee,
                ..Self::default()
            });
        }
        Self::settle(g, p, live, parts, Some(x))
    }

    fn settle(
        g: &Game,
        p: &Piece,
        price: Price,
        mut parts: Adjustments,
        chosen_x: Option<i16>,
    ) -> Result<Self> {
        let base = chosen_x.unwrap_or_else(|| p.id.card().cost.unwrap_or_default());
        let terms = &g.runner_state.installation;
        let grant = match terms.grant {
            Grant::Waive => p.id.card().cost.unwrap_or_default(),
            Grant::Discount(n) => n,
        };
        if grant != 0 {
            let source = terms.grant_source.filter(|s| s.uid != p.uid);
            parts.0.push((source, -grant));
        }
        parts.0.extend(terms.paid.iter().map(|&(s, n)| (s, -n)));
        let quote = parts.checked(p, base, &price, 0)?;
        let mut charge = Self {
            fee: quote.paid,
            chosen_x,
            ..Self::default()
        };
        for (source, amount) in quote.parts {
            match source {
                Some(s) if s.uid == p.uid && amount < 0 => charge.intrinsic -= amount,
                Some(s) => charge.discounts.push((s, -amount)),
                None => (),
            }
        }
        // In previous saves grant includes reductions from named cards.
        charge.grant = base - charge.fee - charge.intrinsic;
        Ok(charge)
    }

    pub(super) fn record(&self, g: &mut Game, owner: Option<crate::EventRef>, print: PrintId) {
        let base = self
            .chosen_x
            .unwrap_or_else(|| print.card().cost.unwrap_or_default());
        // Historical saves can contain an unclipped allowance or an
        // unpriced swap. Keep the old admission check for those positions.
        if self
            .fee
            .saturating_add(self.grant)
            .saturating_add(self.intrinsic)
            >= base
        {
            g.record_discount(owner, base, self.fee, self.intrinsic, &self.discounts);
        }
    }
}

/// Capture the terms while a play is still in its original pile. An
/// explicit waiver removes only the additional cost. X supplies the base
/// for an amount choice whose legal range belongs to the card.
pub(in crate::runner) fn event_charge(
    g: &Game,
    p: &Piece,
    x: Option<i16>,
    waived: bool,
    reduction: Option<discount::EarnedReduction>,
) -> Result<(i16, Option<discount::EventDiscount>)> {
    let base = x.unwrap_or_else(|| p.id.card().cost.unwrap_or_default());
    let amount = reduction.map_or(0, |r| r.amount);
    let mut parts = Adjustments::default();
    let record = g.activity.is_some().then_some(&mut parts);
    let mut price = if waived {
        Price {
            ordinary: ordinary(g, p, &g.runner_state.installation, record),
            additional: 0,
        }
    } else {
        price_with(g, p, record)
    };
    if let Some(x) = x {
        price.ordinary += x;
    }
    let cost = price.discounted(amount);
    if g.activity.is_none() {
        return Ok((cost, None));
    }
    if let Some(r) = reduction {
        parts.0.push((r.owner(), -amount));
    }
    let quote = parts.checked(p, base, &price, amount)?;
    Ok((quote.paid, discount::EventDiscount::from_quote(quote)))
}
