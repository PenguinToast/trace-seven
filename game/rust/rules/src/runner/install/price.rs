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
    if terms.from_heap(p.uid) || g.runner.discard.iter().any(|q| q.uid == p.uid) {
        for source in runner::active(g) {
            for &m in modifiers(source) {
                if let Modifier::FromHeapDiscount(n) = m {
                    total.apply(source, -n);
                }
            }
        }
        let identity = &g.runner.identity;
        if !event
            && !g.suppressed(identity.uid)
            && modifiers(identity).contains(&Modifier::HeapInstallTaxPerPower)
        {
            total.apply(identity, identity.power);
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
        if self.per_breaker == 0 {
            return self.fixed;
        }
        let count = g.rig.iter().filter(|p| contributes(p)).count() as i16;
        self.fixed + count * self.per_breaker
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

fn first_discount(g: &Game, id: PrintId) -> i16 {
    if g.suppressed(g.runner.identity.uid) {
        return 0;
    }
    first_install_amount(g, id)
}

pub(super) fn first_install_amount(g: &Game, id: PrintId) -> i16 {
    let source = &g.runner.identity;
    if source.used == Some(g.serial) {
        return 0;
    }
    crate::bonus::printed(source)
        .first_install_discount
        .map_or(0, |amount| amount(id))
}

pub(super) fn first_install(g: &Game) -> bool {
    ![
        g.runner_state.installed_program,
        g.runner_state.installed_hardware,
        g.runner_state.installed_resource,
    ]
    .contains(&Some(g.serial))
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
    for source in runner::active(g) {
        for &m in g.ability_text(source).into_iter().flat_map(|d| d.modifiers) {
            if let Modifier::EventDiscount(n) = m {
                total.apply(source, -n);
            }
        }
    }
}

pub(super) fn adjusted(g: &Game, id: PrintId) -> Adjusted {
    adjusted_for(g, id, &g.runner_state.installation, None)
}

/// Read install discounts before paying or marking a first install. The menu
/// only needs their sum. A recorded payment also needs each physical source.
fn install_discounts(g: &Game, id: PrintId, total: &mut Subtotal<'_>) {
    total.apply(&g.runner.identity, -first_discount(g, id));
    let program = id.card().kind == Kind::Program;
    let first_program = g.runner_state.installed_program != Some(g.serial);
    let first_equipment = first_program && g.runner_state.installed_hardware != Some(g.serial);
    if !(program || id.card().kind == Kind::Hardware && first_equipment) {
        return;
    }
    for source in runner::active(g) {
        for &modifier in modifiers(source) {
            let amount = match modifier {
                Modifier::ProgramDiscount(n) if program => n,
                Modifier::FirstProgramDiscount(n) if program && first_program => n,
                Modifier::FirstHardwareOrProgramDiscount(n) if first_equipment => n,
                _ => continue,
            };
            total.apply(source, -amount);
        }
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
        install_discounts(g, id, &mut price);
        let first = first_install(g);
        for source in g.corp_sources() {
            for &m in modifiers(source) {
                let n = match m {
                    Modifier::TechnologyInstallTax(n) if technology(id) => n,
                    Modifier::FirstInstallPerPower(n) if first => n * source.power,
                    _ => continue,
                };
                price.apply(source, n);
            }
        }
    }
    if card.kind == Kind::Resource {
        for source in g.currents() {
            if let Some(d) = definition(g.ability_print(source)) {
                for &m in d.modifiers {
                    if let Modifier::ResourceInstallTax(n) = m {
                        price.apply(source, n);
                    }
                }
            }
        }
        if !card.has_subtype("virtual") {
            for (source, m) in g.agenda_modifiers() {
                if let Modifier::PhysicalResourceTax(n) = m {
                    price.apply(source, n);
                }
            }
        }
    }
    Adjusted {
        ordinary: price.value,
        printed: printed_discount(g, id),
    }
}

fn printed_discount(g: &Game, id: PrintId) -> PrintedReductions {
    printed_reductions(
        id,
        !g.successful.is_empty(),
        || g.successful.servers().iter().any(|s| s == "hq"),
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
pub struct EventTerms {
    adjustment: i16,
    fees: Vec<Fee>,
    current_lock: Option<PrintId>,
    double_discount: bool,
    ordinary_funds: crate::pay::EventFunds,
    run_funds: crate::pay::EventFunds,
}

impl EventTerms {
    pub(crate) fn policy_adjustment<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_i16(self.adjustment)
    }

    pub(crate) fn observe(g: &Game) -> Self {
        use crate::pay::{EventFunds, Purpose};
        Self {
            adjustment: event_adjustment(g),
            fees: named_taxes(g)
                .chain(repeat_taxes(g))
                .map(|(_, fee)| fee)
                .collect(),
            current_lock: g.current_lock(),
            double_discount: g.double_event_discount(),
            ordinary_funds: EventFunds::observe(g, Purpose::PlayEvent),
            run_funds: EventFunds::observe(g, Purpose::PlayRunEvent),
        }
    }
    pub fn funds(&self, run: bool) -> crate::pay::EventFunds {
        if run {
            self.run_funds
        } else {
            self.ordinary_funds
        }
    }

    /// A run event spends run-only credits first. After a refresh, only
    /// the stored part of the earlier payment remains unavailable.
    fn available(&self, id: PrintId, window: EventWindow<'_>) -> i64 {
        let run = id.card().has_subtype("run");
        let funds = self.funds(run).available(true);
        let EventWindow::AfterPlay { paid, refreshed } = window else {
            return funds;
        };
        let prior = self.funds(paid.print.card().has_subtype("run"));
        let used = paid.price - paid.pool;
        let returned = if refreshed {
            prior.recurring(true)
        } else {
            (prior.available(true) - funds).max(0)
        };
        (funds - (used - returned).max(0)).max(0)
    }
}

/// The price is paid before any credits granted by the event exist.
/// Only the part drawn from the pool reduces later buying power.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProjectedEvent {
    pub print: PrintId,
    pub price: i64,
    pub pool: i64,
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
        use crate::play::{Requirements, current_block};
        let d = definition(id)?;
        let runner = &self.runner;
        let terms = &runner.event_terms;
        if id.card().kind != Kind::Event
            || current_block(id, || terms.current_lock).is_some()
            || matches!(self.event_requirements(d, window), Requirements::Blocked(_))
        {
            return None;
        }
        let damage = d
            .pay_extra
            .iter()
            .filter_map(|e| match e {
                crate::Effect::DamageCost(_, n) => Some(usize::from(*n)),
                _ => None,
            })
            .sum::<usize>();
        if runner.hand_size <= damage + usize::from(matches!(window, EventWindow::AfterPlay { .. }))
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
        let additional = terms
            .fees
            .iter()
            .map(|fee| fee.amount(id, repeated))
            .fold(0, i16::saturating_add);
        let price = Price {
            ordinary: id.card().cost?.saturating_add(terms.adjustment) - discount.fixed,
            additional,
        };
        let price = i64::from(price.discounted(0));
        let funds = terms.available(id, window);
        Some(ProjectedEvent {
            print: id,
            price,
            pool: (price - funds).max(0),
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
            let source = g
                .queue
                .origin()
                .and_then(|o| o.cause.source())
                .filter(|s| s.uid != p.uid);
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
    reduction: Option<discount::Reduction>,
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
        parts.0.push((g.piece(r.source).map(Source::from), -amount));
    }
    let quote = parts.checked(p, base, &price, amount)?;
    Ok((quote.paid, discount::EventDiscount::from_quote(quote)))
}
