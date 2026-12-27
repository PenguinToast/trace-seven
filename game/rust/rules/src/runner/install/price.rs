//! The offer and the debit visit the same modifiers. A dry run only
//! needs the total. At commitment, freeze the contributing sources before
//! a credit reaction can change them. Attribution is by copy, disclosure
//! by viewer when the installation or play is recorded.
use super::Grant;
use crate::runner::{self, discount, modifiers, program_hosts as hosts};
use crate::{Game, Kind, Piece, PrintId, Result, definition};
use crate::{Source, terms::PriceQuote};
use serde::{Deserialize, Serialize};
use trace7_cards::Modifier;

pub(crate) fn extra_cost(g: &Game, p: &Piece) -> i16 {
    additional(g, p, |_, _| {})
}

fn additional(g: &Game, p: &Piece, mut observe: impl FnMut(&Piece, i16)) -> i16 {
    let event = p.id.card().kind == Kind::Event;
    // A grant that covers all install costs also waives the additional fees.
    if !event && g.runner_state.free_install() {
        return 0;
    }
    let mut total = 0i16;
    let mut add = |source: &Piece, amount: i16| {
        total = total.saturating_add(amount);
        observe(source, amount);
    };
    for source in g
        .named_cards
        .iter()
        .filter(|(_, named)| *named == p.id)
        .filter_map(|(uid, _)| g.corp.scored.iter().find(|p| p.uid == *uid))
    {
        for &m in modifiers(source) {
            if let Modifier::NamedRunnerTax(n) = m {
                add(source, n);
            }
        }
    }
    if g.runner_state.installation.from_heap(p.uid)
        || g.runner.discard.iter().any(|q| q.uid == p.uid)
    {
        for source in runner::active(g) {
            for &m in modifiers(source) {
                if let Modifier::FromHeapDiscount(n) = m {
                    add(source, -n);
                }
            }
        }
        let identity = &g.runner.identity;
        if !event
            && !g.suppressed(identity.uid)
            && modifiers(identity).contains(&Modifier::HeapInstallTaxPerPower)
        {
            add(identity, identity.power);
        }
    }
    if event
        && g.runner
            .discard
            .iter()
            .any(|card| card.id == p.id && card.uid != p.uid)
    {
        for source in g.corp_sources() {
            for &m in modifiers(source) {
                if let Modifier::RepeatEventTax(n) = m {
                    add(source, n);
                }
            }
        }
    }
    total
}

/// A discount can take the ordinary cost to zero. Additional costs
/// are applied afterwards. Keep the signed values for X and the receipt.
pub(in crate::runner) struct Price {
    pub(super) ordinary: i16,
    pub(super) additional: i16,
}

impl Price {
    pub(super) fn for_placement(
        g: &Game,
        p: &Piece,
        ordinary: i16,
        mut observe: impl FnMut(&Piece, i16),
    ) -> Self {
        let host = hosts::discount(g, p, |piece, n| observe(piece, -n));
        // Before a virus decision this is only a preview. An accepted
        // payment becomes a grant and a declined one contributes nothing.
        let virus = discount::virus(g, p).unwrap_or(0);
        Self {
            ordinary: ordinary - host - virus,
            additional: additional(g, p, observe),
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
    price_with(g, p, |_, _| {})
}

fn ordinary(g: &Game, p: &Piece, mut observe: impl FnMut(&Piece, i16)) -> i16 {
    let terms = adjusted_with(g, p.id, &mut observe);
    let reduction = terms.printed.total(g);
    if reduction != 0 {
        observe(p, -reduction);
    }
    terms.ordinary - reduction
}

fn price_with(g: &Game, p: &Piece, mut observe: impl FnMut(&Piece, i16)) -> Price {
    Price::for_placement(g, p, ordinary(g, p, &mut observe), observe)
}

pub fn cost(g: &Game, p: &Piece) -> i16 {
    price(g, p).discounted(0)
}

pub fn printed_cost(g: &Game, id: PrintId) -> i16 {
    adjusted(g, id).signed(g).max(0)
}

pub struct HandDestinations {
    pub unhosted: i16,
    pub minimum: i16,
}

impl Game {
    /// Quote all legal destinations before filtering by funds. The cheapest
    /// host determines whether lack of credits is a blocker, but it is not
    /// the destination the player has chosen.
    pub fn hand_destinations(&self, p: &Piece) -> HandDestinations {
        let unhosted = self.runner_hand_cost(p.id);
        let minimum = hosts::destinations(self, p).fold(unhosted, |best, (_, host)| {
            best.min(unhosted.saturating_sub(host.discount).max(0))
        });
        HandDestinations { unhosted, minimum }
    }

    /// A standing hand action has ordinary modifiers but no permission or
    /// discount from another card's currently resolving install instruction.
    pub fn runner_hand_cost(&self, id: PrintId) -> i16 {
        adjusted_for(self, id, 0, |_, _| {}).signed(self).max(0)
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
    event_adjustment_with(g, |_, _| {})
}

fn event_adjustment_with(g: &Game, mut observe: impl FnMut(&Piece, i16)) -> i16 {
    let mut total = 0;
    for (source, amount) in g.play_tax_sources() {
        total += amount;
        observe(source, amount);
    }
    for source in runner::active(g) {
        for &m in modifiers(source) {
            if let Modifier::EventDiscount(n) = m {
                total -= n;
                observe(source, -n);
            }
        }
    }
    total
}

pub(super) fn adjusted(g: &Game, id: PrintId) -> Adjusted {
    adjusted_with(g, id, |_, _| {})
}

fn adjusted_with(g: &Game, id: PrintId, observe: impl FnMut(&Piece, i16)) -> Adjusted {
    if g.runner_state.free_install() && id.card().kind != Kind::Event {
        return Adjusted::default();
    }
    adjusted_for(g, id, g.runner_state.install_discount(), observe)
}

/// Read install discounts before paying or marking a first install. The menu
/// only needs their sum. A recorded payment also needs each physical source.
fn install_discounts(g: &Game, id: PrintId, mut observe: impl FnMut(&Piece, i16)) -> i16 {
    let mut total = first_discount(g, id);
    if total > 0 {
        observe(&g.runner.identity, total);
    }
    let program = id.card().kind == Kind::Program;
    let first_program = g.runner_state.installed_program != Some(g.serial);
    let first_equipment = first_program && g.runner_state.installed_hardware != Some(g.serial);
    if !(program || id.card().kind == Kind::Hardware && first_equipment) {
        return total;
    }
    for source in runner::active(g) {
        for &modifier in modifiers(source) {
            let amount = match modifier {
                Modifier::ProgramDiscount(n) if program => n,
                Modifier::FirstProgramDiscount(n) if program && first_program => n,
                Modifier::FirstHardwareOrProgramDiscount(n) if first_equipment => n,
                _ => continue,
            };
            observe(source, amount);
            total += amount;
        }
    }
    total
}

fn adjusted_for(
    g: &Game,
    id: PrintId,
    install_discount: i16,
    mut observe: impl FnMut(&Piece, i16),
) -> Adjusted {
    let card = id.card();
    // Apply discounts for an event's own text and active effects together.
    let mut value = card.cost.unwrap_or_default();
    if card.kind == Kind::Event {
        value += event_adjustment_with(g, &mut observe);
    } else {
        value -= install_discount + install_discounts(g, id, |piece, n| observe(piece, -n));
        let first = first_install(g);
        for source in g.corp_sources() {
            for &m in modifiers(source) {
                let n = match m {
                    Modifier::TechnologyInstallTax(n) if technology(id) => n,
                    Modifier::FirstInstallPerPower(n) if first => n * source.power,
                    _ => continue,
                };
                value += n;
                observe(source, n);
            }
        }
    }
    if card.kind == Kind::Resource {
        for source in g.currents() {
            if let Some(d) = definition(g.ability_print(source)) {
                for &m in d.modifiers {
                    if let Modifier::ResourceInstallTax(n) = m {
                        value += n;
                        observe(source, n);
                    }
                }
            }
        }
        if !card.has_subtype("virtual") {
            for source in &g.corp.scored {
                for &m in modifiers(source) {
                    if let Modifier::PhysicalResourceTax(n) = m {
                        value += n;
                        observe(source, n);
                    }
                }
            }
        }
    }
    Adjusted {
        ordinary: value,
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

impl crate::observation::Observation {
    /// Forecast a run event from grip at the start of a turn with the public
    /// board held fixed. The Corp can propose one installation before then.
    /// Unknown prerequisites remain possible. A lethal additional cost is
    /// legal, but cannot lead to an access.
    pub fn opening_run_price(&self, id: PrintId, proposed_ice: Option<&str>) -> Option<i64> {
        use crate::play::{PlayForecast, Requirements};
        let d = definition(id)?;
        let runner = &self.runner;
        if id.card().kind != Kind::Event
            || matches!(
                PlayForecast::after_tags(runner, runner.tags).requirements(d),
                Requirements::Blocked(_)
            )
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
        if runner.hand_size <= damage {
            return None;
        }
        let discount = printed_reductions(
            id,
            false,
            || false,
            || runner.link as i16,
            || {
                self.servers
                    .iter()
                    .find(|s| s.id == "hq")
                    .map_or(0, |s| s.ice.len())
                    + usize::from(proposed_ice == Some("hq"))
            },
        );
        Some(i64::from(
            (id.card().cost? + runner.event_adjustment - discount.fixed).max(0),
        ))
    }
}

/// A price trace is collected only for a recorded move. Its ordinary
/// surcharge or reduction is signed. A mandatory fee has its own floor.
#[derive(Default)]
struct Adjustments(Vec<(Option<Source>, i16)>);

impl Adjustments {
    fn observe(&mut self, source: &Piece, amount: i16) {
        if amount != 0 {
            self.0.push((Some(source.into()), amount));
        }
    }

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
        let quote = PriceQuote::checked(p.uid, base, net, price.additional.max(0), self.0)?;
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
        let price = price_with(g, p, |source, n| parts.observe(source, n));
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
        let mut live = price_with(g, p, |source, n| parts.observe(source, n));
        live.ordinary = live.ordinary.saturating_add(x);
        if live.discounted(0) != fee || live.additional.max(0) != price.minimum {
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
    let observe = |source: &Piece, n| {
        if g.activity.is_some() {
            parts.observe(source, n);
        }
    };
    let mut price = if waived {
        Price {
            ordinary: ordinary(g, p, observe),
            additional: 0,
        }
    } else {
        price_with(g, p, observe)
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
