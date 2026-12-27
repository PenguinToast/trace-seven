//! Validate one quote for both menu construction and payment. Unless the
//! player explicitly reviews programs, only an actual shortage interrupts.
mod follow;
mod terms;
use super::{Choice, INVALID, Pending, ask, bonuses, modifiers};
use crate::{Action, Game, Kind, Phase, Piece, PrintId, Result, Side::Runner, Uid, definition};
pub(super) use follow::FollowUp;
pub(super) use terms::Grant;
pub use terms::Suspended;
pub(crate) use terms::Terms;
use trace7_cards::Modifier;

use super::{discount::Funding, memory as pool, program_hosts as hosts};

pub fn memory_cost(g: &Game, p: &Piece) -> i16 {
    pool::cost_in(g, p, g.rig.iter())
}

pub fn memory(g: &Game) -> i16 {
    pool::used_after_removing(g, &[])
}

pub(super) fn limit_in<'a>(
    g: &'a Game,
    grip: usize,
    rig: impl Iterator<Item = &'a Piece> + Clone,
    mut observe: impl FnMut(&Piece, i16),
) -> i16 {
    let extra: i16 = g
        .runner_sources_in(grip, rig.clone())
        .map(|(p, b)| {
            if b.memory != 0 {
                observe(p, b.memory);
            }
            b.memory
        })
        .sum();
    (4 + extra - pool::ordinary_penalty(g, rig)).max(0)
}

pub fn max_memory(g: &Game) -> i16 {
    limit_in(g, g.runner.hand.len(), g.rig.iter(), |_, _| {})
}

fn max_with_install<'a>(
    g: &'a Game,
    incoming: &Piece,
    rig: impl Iterator<Item = &'a Piece> + Clone,
) -> i16 {
    // During a quote the incoming card can still be in the grip. During
    // replacement review it's already in transit and mustn't count twice.
    let from_hand = g.runner.hand.iter().any(|p| p.uid == incoming.uid);
    limit_in(
        g,
        g.runner.hand.len() - usize::from(from_hand),
        rig,
        |_, _| {},
    )
}

/// A physical heap copy can be installed as an action while the heap is
/// unlocked. Cards in the grip with the same print pay no heap surcharge.
pub(super) fn heap_action(g: &Game, p: &Piece) -> bool {
    p.id.card().kind == Kind::Program
        && !g.suppressed(g.runner.identity.uid)
        && modifiers(&g.runner.identity).iter().any(|m| {
            matches!(*m, Modifier::HeapProgramFaction(faction) if p.id.card().faction == faction)
        })
        && !g.heap_locked()
}

fn named_tax(g: &Game, id: PrintId) -> i16 {
    g.named_cards
        .iter()
        .filter(|(_, named)| *named == id)
        .filter_map(|(uid, _)| g.corp.scored.iter().find(|p| p.uid == *uid))
        .flat_map(modifiers)
        .filter_map(|m| match m {
            Modifier::NamedRunnerTax(n) => Some(*n),
            _ => None,
        })
        .sum()
}

pub(crate) fn extra_cost(g: &Game, p: &Piece) -> i16 {
    // A grant that covers all install costs differs from a discount on
    // the card's price. The latter still owes mandatory additional costs.
    if g.runner_state.free_install() && p.id.card().kind != Kind::Event {
        return 0;
    }
    let mut tax = named_tax(g, p.id);
    if g.runner_state.installation.from_heap(p.uid)
        || g.runner.discard.iter().any(|q| q.uid == p.uid)
    {
        for modifier in bonuses(g) {
            if let Modifier::FromHeapDiscount(n) = modifier {
                tax = tax.saturating_sub(n);
            }
        }
        // The permission to play programs from the heap and the extra
        // cost of installing a card from there are independent effects.
        let identity = &g.runner.identity;
        if p.id.card().kind != Kind::Event
            && !g.suppressed(identity.uid)
            && modifiers(identity).contains(&Modifier::HeapInstallTaxPerPower)
        {
            tax = tax.saturating_add(identity.power);
        }
    }
    if p.id.card().kind == Kind::Event {
        if !g
            .runner
            .discard
            .iter()
            .any(|card| card.id == p.id && card.uid != p.uid)
        {
            return tax;
        }
        return g.corp_sources().fold(tax, |total, source| {
            modifiers(source)
                .iter()
                .fold(total, |n, modifier| match modifier {
                    Modifier::RepeatEventTax(amount) => n.saturating_add(*amount),
                    _ => n,
                })
        });
    }
    tax
}

fn blocked(g: &Game, p: &Piece) -> bool {
    if p.id.card().kind == Kind::Resource
        && !p.id.card().has_subtype("virtual")
        && !g.suppressed(g.runner.identity.uid)
        && modifiers(&g.runner.identity).contains(&Modifier::VirtualResourcesOnly)
    {
        return true;
    }
    g.runner_state.install_prohibited==Some(g.serial) || g.run.as_ref().is_some_and(|r| r.no_install) || !g.suppressed(g.runner.identity.uid) && modifiers(&g.runner.identity).iter().any(|m| {
        matches!(*m, Modifier::BlockInstallSubtype(subtype) if p.id.card().has_subtype(subtype))
    })
}

/// Discounts apply to a card's adjusted price. An additional play cost
/// survives even when that price has already been reduced to zero.
pub(super) struct Price {
    base: i16,
    additional: i16,
}

impl Price {
    fn for_placement(g: &Game, p: &Piece, base: i16) -> Self {
        // A virus choice previews the cheapest ordinary price. Once
        // answered, only an accepted reduction remains in install_discount.
        let host = hosts::discount(g, p, |_, _| {});
        let virus = super::discount::virus(g, p).unwrap_or(0);
        Self {
            base: (base - host - virus).max(0),
            additional: extra_cost(g, p),
        }
    }

    pub(super) fn discounted(&self, amount: i16) -> i16 {
        self.base
            .saturating_sub(amount)
            .max(0)
            .saturating_add(self.additional)
            .max(0)
    }
}

pub(super) fn price(g: &Game, p: &Piece) -> Price {
    Price::for_placement(g, p, printed_cost(g, p.id))
}

pub fn cost(g: &Game, p: &Piece) -> i16 {
    price(g, p).discounted(0)
}

pub fn printed_cost(g: &Game, id: PrintId) -> i16 {
    with_installed_breakers(g, quote(g, id))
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
        with_installed_breakers(self, adjusted_for(self, id, 0))
    }
}

fn with_installed_breakers(g: &Game, terms: (i16, i16)) -> i16 {
    signed_price(g, terms).max(0)
}

fn signed_price(g: &Game, (base, discount): (i16, i16)) -> i16 {
    if discount == 0 {
        return base;
    }
    let count = g.rig.iter().filter(|p| contributes(p)).count() as i16;
    base - count * discount
}

fn contributes(p: &Piece) -> bool {
    p.faceup && p.id.card().has_subtype("icebreaker")
}

/// Keep the unfloored price and discount per installed breaker separate.
/// Trashing a breaker to make room can increase the eventual price.
fn first_discount(g: &Game, id: PrintId) -> i16 {
    if g.suppressed(g.runner.identity.uid) {
        return 0;
    }
    first_install_amount(g, id)
}

fn first_install_amount(g: &Game, id: PrintId) -> i16 {
    let source = &g.runner.identity;
    if source.used == Some(g.serial) {
        return 0;
    }
    crate::bonus::printed(source)
        .first_install_discount
        .map_or(0, |amount| amount(id))
}

fn first_install(g: &Game) -> bool {
    ![
        g.runner_state.installed_program,
        g.runner_state.installed_hardware,
        g.runner_state.installed_resource,
    ]
    .contains(&Some(g.serial))
}

pub(super) fn technology(id: PrintId) -> bool {
    let p = id.card();
    matches!(p.kind, Kind::Program | Kind::Hardware)
        || (p.kind == Kind::Resource && p.has_subtype("virtual"))
}

pub(super) fn event_discounts(g: &Game) -> impl Iterator<Item = (&Piece, i16)> {
    super::active(g).flat_map(|p| {
        modifiers(p).iter().filter_map(move |&m| match m {
            Modifier::EventDiscount(n) => Some((p, n)),
            _ => None,
        })
    })
}

pub(crate) fn event_adjustment(g: &Game) -> i16 {
    g.play_tax() - event_discounts(g).map(|(_, n)| n).sum::<i16>()
}

fn quote(g: &Game, id: PrintId) -> (i16, i16) {
    let (base, per_breaker) = adjusted(g, id);
    (base.max(0), per_breaker)
}

fn adjusted(g: &Game, id: PrintId) -> (i16, i16) {
    if g.runner_state.free_install() && id.card().kind != Kind::Event {
        return (0, 0);
    }
    adjusted_for(g, id, g.runner_state.install_discount())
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
    for source in super::active(g) {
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

fn adjusted_for(g: &Game, id: PrintId, install_discount: i16) -> (i16, i16) {
    let card = id.card();
    // Apply discounts for an event's own text and active effects together.
    let mut value = card.cost.unwrap_or_default();
    if card.kind == Kind::Event {
        value += event_adjustment(g);
    } else {
        value -= install_discount + install_discounts(g, id, |_, _| {});
        let first = first_install(g);
        for source in g.corp_sources() {
            for &m in modifiers(source) {
                match m {
                    Modifier::TechnologyInstallTax(n) if technology(id) => value += n,
                    Modifier::FirstInstallPerPower(n) if first => value += n * source.power,
                    _ => (),
                }
            }
        }
    }
    if card.kind == Kind::Resource {
        for m in g.current_modifiers() {
            if let Modifier::ResourceInstallTax(n) = m {
                value += n;
            }
        }
    }
    if card.kind == Kind::Resource && !card.has_subtype("virtual") {
        for modifier in g.corp.scored.iter().flat_map(modifiers) {
            if let Modifier::PhysicalResourceTax(n) = modifier {
                value += *n;
            }
        }
    }
    let (reduction, per_breaker) = printed_discount(g, id);
    (value - reduction, per_breaker)
}

fn printed_discount(g: &Game, id: PrintId) -> (i16, i16) {
    printed_reductions(
        id,
        !g.successful.is_empty(),
        || g.successful.servers().iter().any(|s| s == "hq"),
        || super::link(g),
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
) -> (i16, i16) {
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
    (amount, per_breaker)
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
        let (discount, _) = printed_reductions(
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
            (id.card().cost? + runner.event_adjustment - discount).max(0),
        ))
    }
}

/// Only programs that stay installed can fund or discount an install.
fn fundable(
    g: &Game,
    incoming: &Piece,
    removed: &[Uid],
    candidate: Option<Uid>,
    funding: Funding,
) -> bool {
    if incoming.id.card().kind != Kind::Program {
        return true;
    }
    pool::with_providers(g, removed, candidate, |removed, providers| {
        fits_with_funding(g, incoming, removed, candidate, funding, providers)
    })
}

fn fits_with_funding(
    g: &Game,
    incoming: &Piece,
    removed: &[Uid],
    candidate: Option<Uid>,
    funding: Funding,
    providers: &[&Piece],
) -> bool {
    let host = incoming
        .host
        .and_then(|uid| g.rig.iter().find(|p| p.uid == uid));
    if host.is_some_and(|p| hosts::leaving(g, p, removed, candidate)) {
        return false;
    }
    let rig = pool::retained(g, removed, candidate);
    let Some(available) = free_memory_after_install(g, incoming, rig.clone(), providers) else {
        return false;
    };
    let discounting = modifiers(incoming)
        .iter()
        .any(|m| matches!(m, Modifier::IcebreakerDiscount(_)));
    if !discounting
        && !g
            .rig
            .iter()
            .any(|p| p.credits > 0 && p.id.card().kind == Kind::Program)
    {
        return true;
    }
    let (base, discount) = quote(g, incoming.id);
    let mut budget =
        i32::from(crate::pay::install(g, incoming.id)) + i32::from(funding.credit_change);
    let mut programs = Vec::new();
    for p in g
        .rig
        .iter()
        .filter(|p| p.faceup && p.id.card().kind == Kind::Program)
    {
        let credits = i32::from(crate::pay::install_credit(g, p, incoming.id));
        budget -= credits;
        if hosts::leaving(g, p, removed, candidate) {
            continue;
        }
        let value = credits
            + if contributes(p) {
                i32::from(discount)
            } else {
                0
            };
        if value > 0 {
            programs.push((p, pool::Funding { value, credits }));
        }
    }
    // The retained programs can supply either credits or breaker
    // discounts against this price. Only credits can meet its minimum.
    let price = Price::for_placement(g, incoming, base);
    let shortfall = pool::Funding {
        value: i32::from(price.discounted(funding.reduction)) - budget,
        credits: (i32::from(price.additional.max(0)) - budget).max(0),
    };
    available.supports(g, rig, incoming, providers, &programs, shortfall)
}

pub fn replacement_options<'a>(
    g: &'a Game,
    incoming: &'a Piece,
    removed: &'a [Uid],
) -> impl Iterator<Item = &'a Piece> {
    // Replacements are chosen before anything leaves play. A child can
    // still be chosen after its host. The funding check excludes both
    // from payment and protects the incoming program's own host.
    g.rig.iter().filter(move |p| {
        removable(p, removed) && fundable(g, incoming, removed, Some(p.uid), Funding::default())
    })
}

fn hosted(p: &Piece) -> bool {
    modifiers(p).contains(&Modifier::HostIce)
}
impl Game {
    pub fn ice_hosts_for(&self, incoming: PrintId) -> impl Iterator<Item = &Piece> {
        let rezzed_only =
            definition(incoming).is_some_and(|d| d.modifiers.contains(&Modifier::HostRezzedIce));
        self.ice_hosts().filter(move |p| !rezzed_only || p.rezzed)
    }

    pub fn ice_hosts(&self) -> impl Iterator<Item = &Piece> {
        // An unrezzed card cannot restrict hosting or leak its printed text.
        self.servers
            .iter()
            .flat_map(|s| &s.ice)
            .filter(|p| !p.rezzed || !modifiers(p).contains(&Modifier::CannotHost))
    }
}

pub(super) fn eligible(g: &Game, p: &Piece) -> bool {
    eligible_with(g, p, 0)
}

// Reserve memory for the incoming program and for its host, which cannot
// be removed to make room. The same restriction applies to free installs.
fn free_memory_after_install<'a>(
    g: &'a Game,
    incoming: &Piece,
    rig: impl Iterator<Item = &'a Piece> + Clone,
    providers: &[&Piece],
) -> Option<pool::Room> {
    pool::Room::for_install(
        g,
        rig.clone(),
        max_with_install(g, incoming, rig),
        incoming,
        providers,
    )
}

pub(super) fn eligible_free(g: &Game, p: &Piece) -> bool {
    if !permitted(g, p) {
        return false;
    }
    let fits = |incoming: &Piece| {
        incoming.id.card().kind != Kind::Program
            || pool::with_providers(g, &[], None, |removed, providers| {
                !hosts::leaving(g, incoming, removed, None)
                    && free_memory_after_install(
                        g,
                        incoming,
                        pool::retained(g, removed, None),
                        providers,
                    )
                    .is_some()
            })
    };
    if !hosts::requires_breaker(p) && fits(p) {
        return true;
    }
    hosts::destinations(g, p).any(|(host, _)| {
        let mut incoming = p.clone();
        incoming.host = Some(host.uid);
        fits(&incoming)
    })
}

pub(super) fn eligible_with(g: &Game, p: &Piece, discount: i16) -> bool {
    can_pay(g, p, Funding::preview(g, p, discount, 0))
}

pub(super) fn permitted(g: &Game, p: &Piece) -> bool {
    matches!(
        p.id.card().kind,
        Kind::Program | Kind::Hardware | Kind::Resource
    ) && !blocked(g, p)
        && definition(p.id).is_some_and(|d| g.unmet_requirement(d).is_none())
        && (!hosted(p) || g.ice_hosts_for(p.id).next().is_some())
}

pub(super) fn can_pay(g: &Game, p: &Piece, funding: Funding) -> bool {
    permitted(g, p)
        && ((!hosts::requires_breaker(p) && affordable(g, p, funding))
            || hosts::funded_choices(g, p, funding).next().is_some())
}

pub(super) fn affordable(g: &Game, p: &Piece, funding: Funding) -> bool {
    !blocked(g, p)
        && funding.covers(&price(g, p), crate::pay::install(g, p.id))
        && fundable(g, p, &[], None, funding)
}

/// Recompute the actual offer after each preceding benefit. Credits
/// reserved for trashing cannot fund an install, but run credits can.
pub(super) fn from_grip(g: &Game) -> impl Iterator<Item = &Piece> {
    discounted_grip(g, 0)
}

/// Preview a potential discount without installing it in the live state.
pub(super) fn discounted_grip(g: &Game, discount: i16) -> impl Iterator<Item = &Piece> {
    g.runner
        .hand
        .iter()
        .filter(move |p| eligible_with(g, p, discount))
}

pub(super) fn removable(p: &Piece, removed: &[Uid]) -> bool {
    p.faceup && p.id.card().kind == Kind::Program && !removed.contains(&p.uid)
}

pub fn needs_memory(g: &Game, incoming: &Piece, replacing: &[Uid]) -> bool {
    // Only programs need room before placement. Leaving the grip can
    // shrink the limit, but new hardware can also restore it. Check the
    // resulting rig in enforce_memory after the install resolves.
    if incoming.id.card().kind != Kind::Program {
        return false;
    }
    let rig = pool::retained(g, replacing, None);
    pool::usage(g, rig.clone(), Some(incoming)) > max_with_install(g, incoming, rig)
}

pub(super) fn options(g: &Game, pending: &Pending, out: &mut Vec<Action>) {
    match pending {
        Pending::OverMemory { selected, .. } => out.extend(
            g.rig
                .iter()
                .filter(|p| pool::valid_trash(g, selected, p))
                .map(|p| Action::Runner(Choice::Trash(p.uid))),
        ),
        Pending::Host { incoming } if !hosted(incoming) => {
            out.extend(
                hosts::choices(g, incoming, 0).map(|(p, _)| Action::Runner(Choice::Host(p.uid))),
            );
            if !hosts::requires_breaker(incoming) && affordable(g, incoming, Funding::default()) {
                out.push(Action::Runner(Choice::Decline));
            }
        }
        Pending::Host { incoming } => out.extend(
            g.ice_hosts_for(incoming.id)
                .map(|p| Action::Runner(Choice::Host(p.uid))),
        ),
        Pending::Memory {
            incoming,
            replacing,
            ..
        } => {
            out.extend(
                replacement_options(g, incoming, replacing)
                    .map(|p| Action::Runner(Choice::Replace(p.uid))),
            );
            if !needs_memory(g, incoming, replacing) {
                out.push(Action::Runner(Choice::Keep));
            }
        }
        _ => {}
    }
}

pub(super) fn install_on_source(g: &mut Game, incoming: Piece) -> Result<()> {
    if hosted(&incoming) {
        return ask(g, Pending::Host { incoming });
    }
    room(g, incoming)
}

pub(super) fn begin(g: &mut Game, incoming: Piece, from: crate::Location) -> Result<()> {
    begin_with(g, incoming, from, None)
}

pub(super) fn begin_with(
    g: &mut Game,
    incoming: Piece,
    from: crate::Location,
    follow: Option<FollowUp>,
) -> Result<()> {
    g.runner_state
        .select_install(incoming.uid, from, None, follow);
    super::discount::detached_install(g, incoming)
}

/// An install selected from the grip or heap remains there while the
/// Runner decides whether to pay a discount's additional cost.
pub(super) fn from_pile(g: &mut Game, uid: Uid, from: crate::Location) -> Result<()> {
    g.runner_state.select_install(uid, from.clone(), None, None);
    super::discount::from_pile(g, uid, from, super::discount::Destination::Install)
}

pub(super) fn granted(
    g: &mut Game,
    uid: Uid,
    sponsor: Option<Uid>,
    follow: Option<FollowUp>,
) -> Result<()> {
    let from = g.location_before_move(uid);
    g.runner_state
        .select_install(uid, from.clone(), sponsor, follow);
    if matches!(from, crate::Location::Hand | crate::Location::Discard) {
        return super::discount::from_pile(g, uid, from, super::discount::Destination::Install);
    }
    let mut incoming = g.take(uid)?;
    incoming.faceup = true;
    super::discount::detached_install(g, incoming)
}

pub(super) fn after_discount(g: &mut Game, incoming: Piece, deferred: bool) -> Result<()> {
    if hosted(&incoming) || hosts::choices(g, &incoming, 0).next().is_some() {
        return ask(g, Pending::Host { incoming });
    }
    // Host, replacement and X choices carry their own final price. With
    // no further choice, the resolved discount itself must offer funding.
    if deferred && final_price_known(g, &incoming) {
        return crate::pay::deferred_install(g, incoming, InstallStage::AfterDiscount);
    }
    room(g, incoming)
}

fn final_price_known(g: &Game, incoming: &Piece) -> bool {
    variable_price(g, incoming).is_none() && !review(g, incoming, &[])
}

pub(crate) enum InstallStage {
    AfterDiscount,
    AfterReplacements,
}

impl InstallStage {
    /// A deferred discount cannot bypass a new host or review question.
    /// After replacement the destination and the review are already final.
    pub(crate) fn ready(&self, g: &Game, incoming: &Piece) -> bool {
        if g.runner_pending.is_some() || needs_memory(g, incoming, &[]) {
            return false;
        }
        match self {
            Self::AfterDiscount => {
                !hosted(incoming)
                    && hosts::choices(g, incoming, 0).next().is_none()
                    && final_price_known(g, incoming)
            }
            Self::AfterReplacements => {
                incoming.id.card().kind == Kind::Program
                    && variable_price(g, incoming).is_none()
                    && match incoming.host {
                        None => !hosted(incoming) && !hosts::requires_breaker(incoming),
                        Some(uid) if hosted(incoming) => {
                            g.ice_hosts_for(incoming.id).any(|p| p.uid == uid)
                        }
                        Some(uid) => g
                            .rig
                            .iter()
                            .find(|p| p.uid == uid)
                            .is_some_and(|host| hosts::placement(g, incoming, host).is_some()),
                    }
            }
        }
    }

    pub(crate) fn finish(self, g: &mut Game, incoming: Piece) -> Result<()> {
        match self {
            Self::AfterDiscount => room(g, incoming),
            Self::AfterReplacements => {
                let fee = cost(g, &incoming);
                commit_install(g, incoming, fee, 0)
            }
        }
    }
}

/// Present the signed price before clamping. Each removed program takes
/// its own eligible funds and discounts with it, including programs leaving
/// with their host. The engine rechecks the whole selection at commit.
pub struct ProgramQuote<'a> {
    pub memory: i16,
    pub max_memory: i16,
    pub cost: i16,
    pub credits: i16,
    pub programs: Vec<ProgramContribution<'a>>,
}

pub struct ProgramContribution<'a> {
    pub piece: &'a Piece,
    pub memory: i16,
    pub discount: i16,
    pub credits: i16,
}

impl Game {
    /// Physical program awaiting the Runner's memory decision. A replay
    /// needs the original copy even if the legal removals have changed.
    pub fn program_under_review(&self) -> Option<&Piece> {
        match self.runner_pending.as_ref()? {
            Pending::Memory { incoming, .. } => Some(incoming),
            _ => None,
        }
    }

    pub fn program_quote(&self, incoming: &Piece) -> Option<ProgramQuote<'_>> {
        if !additive_review(self, incoming) {
            return None;
        }
        let terms = adjusted(self, incoming.id);
        let memory = pool::usage(self, self.rig.iter(), Some(incoming));
        let host_discount = hosts::discount(self, incoming, |_, _| {});
        let programs = self
            .rig
            .iter()
            .filter(|p| removable(p, &[]))
            .map(|p| ProgramContribution {
                piece: p,
                memory: memory_cost(self, p),
                discount: if contributes(p) { terms.1 } else { 0 },
                credits: crate::pay::install_credit(self, p, incoming.id),
            })
            .collect();
        Some(ProgramQuote {
            memory,
            max_memory: max_with_install(self, incoming, self.rig.iter()),
            cost: signed_price(self, terms) - host_discount + extra_cost(self, incoming),
            credits: crate::pay::install(self, incoming.id),
            programs,
        })
    }
}

/// Batch review adds each lost discount to a signed price before clamping
/// the total. A mandatory fee must instead be added after the price floors
/// at zero. Use individual decisions when those totals would disagree.
fn additive_review(g: &Game, incoming: &Piece) -> bool {
    pool::additive(g, incoming)
        && (extra_cost(g, incoming) <= 0
            || signed_price(g, adjusted(g, incoming.id)) >= hosts::discount(g, incoming, |_, _| {}))
}

fn review(g: &Game, incoming: &Piece, replacing: &[Uid]) -> bool {
    incoming.id.card().kind == Kind::Program
        && replacement_options(g, incoming, replacing).next().is_some()
}

/// A proposed replacement is a suggestion for a direct install. Effect
/// selections may open a review, but cannot choose a replacement ahead of it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ProgramReview {
    pub incoming: Uid,
    pub required: bool,
    pub targets: Vec<Uid>,
}

impl Game {
    pub fn program_review(&self, action: &Action) -> Option<ProgramReview> {
        let offered = selectable_install(self, action)?;
        self.review_offer(
            offered.for_price(),
            matches!(action, Action::Install { server: None, .. }),
        )
    }

    pub(crate) fn review_offer(&self, incoming: &Piece, direct: bool) -> Option<ProgramReview> {
        if incoming.id.card().kind != Kind::Program {
            return None;
        }
        let required = needs_memory(self, incoming, &[]);
        let mut options = replacement_options(self, incoming, &[]).peekable();
        if !required && options.peek().is_none() {
            return None;
        }
        Some(ProgramReview {
            incoming: incoming.uid,
            required,
            targets: if direct && additive_review(self, incoming) {
                options.map(|p| p.uid).collect()
            } else {
                vec![]
            },
        })
    }
}

/// A pile search can establish a destination before removing the card.
/// Price that placement, but keep its original copy for payment and visibility.
pub(crate) struct InstallPick<'a> {
    pub original: &'a Piece,
    proposed: Option<Piece>,
    search: bool,
}

impl<'a> InstallPick<'a> {
    fn new(original: &'a Piece) -> Self {
        Self {
            original,
            proposed: None,
            search: false,
        }
    }

    pub(super) fn for_price(&self) -> &Piece {
        self.proposed.as_ref().unwrap_or(self.original)
    }

    pub fn destination(&self) -> Option<Uid> {
        self.proposed.as_ref()?.host
    }
}

/// A confirmation can name the incoming card in the pending question.
pub(crate) fn install_pick<'a>(g: &'a Game, action: &Action) -> Option<InstallPick<'a>> {
    let piece = match (&g.runner_pending, action) {
        (Some(Pending::InstallFromHeap { source, .. }), Action::Runner(Choice::Confirm(true))) => {
            g.runner.discard.iter().find(|p| p.uid == *source)?
        }
        (None, Action::Answer(true)) => {
            let crate::Effect::InstallRevealedTop(uid) = g.prompt?.effect else {
                return None;
            };
            g.runner.deck.first().filter(|p| p.uid == uid)?
        }
        _ => return selectable_install(g, action),
    };
    Some(InstallPick::new(piece))
}

/// Only a card pick or direct install can open an optional program review.
/// Host selection can change both memory use and replacement targets.
fn selectable_install<'a>(g: &'a Game, action: &Action) -> Option<InstallPick<'a>> {
    use super::resource;
    use trace7_cards::selection::ProgramArea;
    let uid = match (&g.runner_pending, action) {
        (
            Some(Pending::HostFromPile {
                source,
                area: Some(area),
            }),
            Action::Runner(Choice::Pick(uid)),
        ) => {
            let original = g.piece(*uid)?;
            return Some(InstallPick {
                original,
                proposed: Some(hosts::proposed(g, *source, original)?),
                search: *area == ProgramArea::Stack,
            });
        }
        // A search commits a physical copy and shuffles before funding
        // (CR 8.7.2–3). Inspecting just the top cards is not a search.
        (
            Some(
                Pending::StackInstall { .. }
                | Pending::Temporary {
                    prompt: super::ProgramPrompt::Stack,
                    ..
                }
                | Pending::Stack { .. },
            ),
            Action::Runner(Choice::Pick(uid)),
        ) => {
            let original = g.runner.deck.iter().find(|p| p.uid == *uid)?;
            let search = match &g.runner_pending {
                Some(Pending::Stack { search, .. }) => {
                    super::stack::inspection_count(*search).is_none()
                }
                _ => true,
            };
            return Some(InstallPick {
                search,
                ..InstallPick::new(original)
            });
        }
        (
            Some(
                Pending::InstallHeld { .. }
                | Pending::HeapProgram { .. }
                | Pending::HeapBatch { .. }
                | Pending::Grip { .. }
                | Pending::Discount { .. }
                | Pending::Temporary {
                    prompt: super::ProgramPrompt::Grip | super::ProgramPrompt::Heap,
                    ..
                }
                | Pending::ChooseSetAside { .. }
                | Pending::InstallOtherProgram { .. },
            ),
            Action::Runner(Choice::Pick(uid)),
        ) => *uid,
        (
            Some(Pending::Resource(pending)),
            Action::Runner(Choice::Resource(resource::Choice::Card(uid))),
        ) if matches!(pending.question, resource::Question::Install) => *uid,
        (None, Action::Select(uid))
            if matches!(
                g.prompt.map(|p| p.effect),
                Some(
                    crate::Effect::ReplaceBreach(trace7_cards::selection::Instead::HeapProgram)
                        | crate::Effect::RunnerPile(
                            trace7_cards::selection::RunnerPile::ReserveInstall { .. }
                                | trace7_cards::selection::RunnerPile::ReserveProgram(_)
                        )
                )
            ) =>
        {
            *uid
        }
        (
            None,
            Action::Install {
                uid, server: None, ..
            },
        ) => *uid,
        _ => return None,
    };
    g.piece(uid).map(InstallPick::new)
}

/// A quote is also used for consent and for validating an existing split.
/// New allocations must wait for any prerequisite movements to finish.
pub(crate) struct InstallQuote {
    pub price: (PrintId, i16),
    pub deferred: bool,
}

pub fn install_price(g: &Game, action: &Action) -> Option<(PrintId, i16)> {
    Some(install_quote(g, action)?.price)
}

/// A host choice or a further replacement review can change the payment.
pub(crate) fn install_quote(g: &Game, action: &Action) -> Option<InstallQuote> {
    let picked;
    let mut search = false;
    let mut removed = Vec::new();
    let mut commit = false;
    let mut destination = false;
    let mut selected;
    let incoming = match (&g.runner_pending, action) {
        (Some(Pending::VariableInstall { incoming, price }), Action::Runner(Choice::Amount(n))) => {
            return Some(InstallQuote {
                price: (incoming.id, price.cost(*n)),
                deferred: false,
            });
        }
        (
            Some(Pending::Memory {
                incoming,
                replacing,
                ..
            }),
            Action::Runner(Choice::Keep),
        ) => {
            removed.clone_from(replacing);
            commit = true;
            incoming
        }
        (
            Some(Pending::Memory {
                incoming,
                replacing,
                ..
            }),
            Action::Runner(Choice::Replace(uid)),
        ) => {
            removed.clone_from(replacing);
            removed.push(*uid);
            incoming
        }
        (Some(Pending::Host { incoming }), Action::Runner(Choice::Host(uid))) => {
            destination = true;
            selected = incoming.clone();
            selected.host = Some(*uid);
            &selected
        }
        (Some(Pending::Host { incoming }), Action::Runner(Choice::Decline)) => {
            destination = true;
            incoming
        }
        (Some(Pending::Searched { found, .. }), Action::Runner(Choice::Install(true))) => found,
        _ => {
            picked = install_pick(g, action)?;
            search = picked.search;
            picked.for_price()
        }
    };
    // A direct install and a pick from a search or set-aside pile all
    // enter the same cost sequence. Even declining an optional discount
    // consumes a separate choice before this copy has a payable price.
    let choosing = !commit && !destination && !matches!(action, Action::Runner(Choice::Replace(_)));
    if variable_price(g, incoming).is_some()
        || choosing
            && (super::discount::available(g, incoming).is_some()
                || super::discount::virus(g, incoming).is_some())
    {
        return None;
    }
    if !commit
        && ((choosing && (hosted(incoming) || hosts::choices(g, incoming, 0).next().is_some()))
            || review(g, incoming, &removed))
    {
        return None;
    }
    Some(InstallQuote {
        price: (
            incoming.id,
            g.install_cost_after_replacements(incoming, &removed),
        ),
        deferred: search || !removed.is_empty(),
    })
}

impl Game {
    /// The price of this specific plan, before any of its cards move.
    /// Excess discounts cannot pay mandatory additional costs.
    pub(crate) fn install_cost_after_replacements(&self, incoming: &Piece, removed: &[Uid]) -> i16 {
        let (fee, per_breaker) = quote(self, incoming.id);
        let retained = pool::retained(self, removed, None)
            .filter(|p| contributes(p))
            .count() as i16;
        Price::for_placement(self, incoming, fee - per_breaker * retained).discounted(0)
    }
}

pub(crate) fn room(g: &mut Game, incoming: Piece) -> Result<()> {
    // Pin explicit consent to this review. A later timing change must
    // neither consume it for another install nor silently dismiss it.
    let requested = g.runner_state.review_programs
        || g.runner_state
            .program_target
            .is_some_and(|(uid, _)| uid == incoming.uid);
    if incoming.id.card().kind == Kind::Program {
        g.runner_state.review_programs = false;
    }
    continue_review(g, incoming, Vec::new(), requested)
}

fn continue_review(
    g: &mut Game,
    incoming: Piece,
    replacing: Vec<Uid>,
    requested: bool,
) -> Result<()> {
    if review(g, &incoming, &replacing) {
        return ask(
            g,
            Pending::Memory {
                incoming,
                replacing,
                requested,
            },
        );
    }
    place(g, incoming, replacing)
}

pub(super) fn resume(g: &mut Game, pending: Pending, choice: &Choice) -> Result<()> {
    match (pending, choice) {
        (
            Pending::OverMemory {
                phase,
                side,
                mut selected,
            },
            Choice::Trash(uid),
        ) if g
            .rig
            .iter()
            .any(|p| p.uid == *uid && pool::valid_trash(g, &selected, p)) =>
        {
            selected.push(*uid);
            let rig = pool::retained(g, &selected, None);
            if pool::usage(g, rig.clone(), None) > limit_in(g, g.runner.hand.len(), rig, |_, _| {})
            {
                return ask(
                    g,
                    Pending::OverMemory {
                        phase,
                        side,
                        selected,
                    },
                );
            }
            // Rule enforcement after a memory limit change is distinct
            // from the Runner paying to free memory for a new install.
            for uid in selected {
                g.trash(uid)?;
            }
            g.side = side;
            g.phase = phase;
            Ok(())
        }
        (Pending::Host { incoming }, Choice::Decline)
            if !hosted(&incoming)
                && !hosts::requires_breaker(&incoming)
                && affordable(g, &incoming, Funding::default()) =>
        {
            room(g, incoming)
        }
        (Pending::Host { mut incoming }, Choice::Host(uid))
            if if hosted(&incoming) {
                g.ice_hosts_for(incoming.id).any(|p| p.uid == *uid)
            } else {
                hosts::choices(g, &incoming, 0).any(|(p, _)| p.uid == *uid)
            } =>
        {
            incoming.host = Some(*uid);
            room(g, incoming)
        }
        (
            Pending::Memory {
                incoming,
                mut replacing,
                requested,
            },
            Choice::Replace(uid),
        ) if replacement_options(g, &incoming, &replacing).any(|p| p.uid == *uid) => {
            clear_target(g, incoming.uid);
            replacing.push(*uid);
            // In a sequential review there is no batch plan to signal the
            // last pick. Keep explicit consent across those intermediate
            // choices. An ordinary shortage still ends when the program fits.
            let reviewing = requested && !additive_review(g, &incoming);
            continue_review(g, incoming, replacing, reviewing)
        }
        (
            Pending::Memory {
                incoming,
                replacing,
                ..
            },
            Choice::Keep,
        ) => place(g, incoming, replacing),
        _ => Err(INVALID),
    }
}

pub fn conflicts<'a>(g: &'a Game, incoming: &'a Piece) -> impl Iterator<Item = &'a Piece> {
    let card = incoming.id.card();
    g.rig.iter().filter(move |old| {
        old.faceup
            && old.uid != incoming.uid
            && ((card.unique && old.id == incoming.id)
                || (card.has_subtype("console") && old.id.card().has_subtype("console")))
    })
}

fn clear_target(g: &mut Game, uid: Uid) {
    if g.runner_state
        .program_target
        .is_some_and(|(id, _)| id == uid)
    {
        g.runner_state.program_target = None;
    }
}

fn place(g: &mut Game, incoming: Piece, replacing: Vec<Uid>) -> Result<()> {
    clear_target(g, incoming.uid);
    if hosts::leaving(g, &incoming, &replacing, None) {
        return Err(INVALID);
    }
    if needs_memory(g, &incoming, &replacing) {
        return Err("Free memory before installing this program");
    }
    g.replace_programs(&replacing)?;
    // The trash is a prerequisite for this installation. Its destination
    // may be a Corp choice. Preserve an already selected split payment,
    // but don't spend it or activate the incoming copy during that choice.
    if !g.runner_state.heap_targets.is_empty() {
        // Only older saves can still have a fully reserved debit here.
        // That reservation keeps its own review open for validation.
        let install = g
            .funding
            .is_none()
            .then(|| Box::new(Suspended::take(&mut g.runner_state)));
        g.queue.push(crate::effects::Task::AfterProgramTrash {
            install,
            incoming: Box::new(incoming),
            funding: g.funding.take(),
        });
        return Ok(());
    }
    if replacing.is_empty() {
        return finish_review(g, incoming);
    }
    after_program_trash(g, incoming)
}

fn variable_price(g: &Game, incoming: &Piece) -> Option<(u8, bool)> {
    if g.runner_state.free_install() {
        return None;
    }
    modifiers(incoming).iter().find_map(|m| match *m {
        Modifier::BuyPower {
            per_credit,
            prefer_draw,
        } => Some((per_credit, prefer_draw)),
        _ => None,
    })
}

pub(crate) fn after_program_trash(g: &mut Game, incoming: Piece) -> Result<()> {
    // A saved allocation made before the trash remains binding. New
    // installs reserve payment here, after the destination was resolved.
    if g.funding.is_none() && variable_price(g, &incoming).is_none() {
        return crate::pay::deferred_install(g, incoming, InstallStage::AfterReplacements);
    }
    finish_review(g, incoming)
}

fn finish_review(g: &mut Game, incoming: Piece) -> Result<()> {
    // Choose X before committing payment. A discount can cover positive
    // values of X and must not be lost by flooring the base price first.
    if let Some((rate, draw)) = variable_price(g, &incoming) {
        let additional = extra_cost(g, &incoming);
        let minimum = additional.max(0);
        let adjustment = adjusted(g, incoming.id)
            .0
            .saturating_sub(hosts::discount(g, &incoming, |_, _| {}))
            .saturating_add(additional);
        let available = crate::pay::install(g, incoming.id);
        if available < minimum.max(adjustment) {
            return Err(INVALID);
        }
        let maximum = available
            .saturating_sub(adjustment)
            .min(i16::MAX / i16::from(rate.max(1)));
        let price = super::PowerPrice {
            adjustment,
            minimum,
            maximum,
            rate,
            draw,
        };
        return ask(g, Pending::VariableInstall { incoming, price });
    }
    let fee = cost(g, &incoming);
    commit_install(g, incoming, fee, 0)
}

pub(super) fn buy_power(
    g: &mut Game,
    incoming: Piece,
    price: super::PowerPrice,
    n: i16,
) -> Result<()> {
    if !(0..=price.maximum).contains(&n) {
        return Err(INVALID);
    }
    commit_install(
        g,
        incoming,
        price.cost(n),
        n.checked_mul(i16::from(price.rate)).ok_or(INVALID)?,
    )
}

/// The copy is out of the grip and the debit is final. An earlier
/// payment reaction can still ask a question before the card is active.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PaidInstall {
    incoming: Piece,
    fee: i16,
    power: i16,
    from: crate::Location,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sponsor: Option<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    follow_up: Option<FollowUp>,
    intrinsic: i16,
    grant: i16,
    discounts: Vec<(crate::Source, i16)>,
}

fn commit_install(g: &mut Game, incoming: Piece, fee: i16, power: i16) -> Result<()> {
    let base = incoming.id.card().cost.unwrap_or_default();
    let mut discounts = Vec::new();
    let mut intrinsic = 0;
    let mut grant = 0;
    if g.activity.is_some() && fee < base {
        if g.runner_state.free_install() {
            grant = base;
        } else {
            intrinsic = printed_discount(g, incoming.id).0;
            let mut record = |source: &Piece, amount| {
                discounts.push((crate::Source::from(source), amount));
            };
            let standing = install_discounts(g, incoming.id, &mut record);
            let host = hosts::discount(g, &incoming, record);
            grant = g
                .runner_state
                .install_discount()
                .saturating_add(standing)
                .saturating_add(host);
        }
    }
    let (from, sponsor, follow_up) =
        std::mem::take(&mut g.runner_state.installation).finish(incoming.uid)?;
    let checkpoint = g.before_cost();
    if fee != 0 {
        crate::pay::install_pay(g, (&incoming).into(), fee)?;
    }
    let paid = PaidInstall {
        incoming,
        fee,
        power,
        from,
        sponsor,
        follow_up,
        intrinsic,
        grant,
        discounts,
    };
    checkpoint.finish(g, paid, PaidInstall::place, |paid| {
        crate::effects::Task::PaidRunnerInstall(Box::new(paid))
    })?;
    super::finish(g)
}

/// CR 8.8.4b. The incoming program takes the same slot and receives
/// installation reactions. No host choice, voluntary trash or install bill.
pub(super) fn swap(g: &mut Game, old: crate::InstallationId, target: Uid) -> Result<()> {
    let host = old.in_rig(g).ok_or(INVALID)?.host;
    g.return_to_hand(old.uid)?;
    let mut incoming = g.take(target)?;
    incoming.host = host;
    PaidInstall {
        incoming,
        fee: 0,
        power: 0,
        from: crate::Location::Hand,
        sponsor: None,
        follow_up: None,
        intrinsic: 0,
        grant: 0,
        discounts: vec![],
    }
    .place(g)
}

impl PaidInstall {
    pub(crate) fn incoming(&self) -> &Piece {
        &self.incoming
    }

    pub(crate) fn place(self, g: &mut Game) -> Result<()> {
        let Self {
            mut incoming,
            fee,
            power,
            from,
            sponsor,
            follow_up,
            intrinsic,
            grant,
            discounts,
        } = self;
        let base = incoming.id.card().cost.unwrap_or_default();
        let conflicts = conflicts(g, &incoming).map(|p| p.uid).collect::<Vec<_>>();
        let uid = incoming.uid;
        let sponsor = sponsor.or(g.runner_state.installation.take_legacy_sponsor(uid));
        incoming.installed = g.serial;
        incoming.faceup = true;
        let previous = incoming.credits;
        if let Some(balance) = crate::bonus::printed(&incoming).recurring {
            incoming.credits = crate::bonus::refill(g, &incoming, balance.amount);
        }
        // A blanked identity cannot resolve its normal installation
        // instruction, but its first opportunity still passes.
        if g.suppressed(g.runner.identity.uid) && first_install_amount(g, incoming.id) > 0 {
            g.runner.identity.used = Some(g.serial);
        }
        let first_install = first_install(g);
        let first_of_kind = match incoming.id.card().kind {
            Kind::Program => g.runner_state.installed_program != Some(g.serial),
            Kind::Hardware => g.runner_state.installed_hardware != Some(g.serial),
            _ => false,
        };
        match incoming.id.card().kind {
            Kind::Program => g.runner_state.installed_program = Some(g.serial),
            Kind::Hardware => g.runner_state.installed_hardware = Some(g.serial),
            Kind::Resource => g.runner_state.installed_resource = Some(g.serial),
            _ => {}
        }
        let kind = incoming.id.card().kind;
        let source = crate::Source::from(&incoming);
        let credits = incoming.credits;
        // Reinstallation is a new object for any earlier turn-long grant.
        g.runner_state
            .turn_strength
            .retain(|&(target, _)| target != uid);
        let target = incoming.installation_id();
        g.rig.push(incoming);
        if let Some(follow) = follow_up {
            follow.placed(g, target)?;
        }
        let receipt = g.record_install(source, source, from.clone(), None);
        if fee < base && fee.saturating_add(grant).saturating_add(intrinsic) >= base {
            g.record_discount(receipt, base, fee, intrinsic, &discounts);
        }

        if power > 0 {
            g.during_event(receipt, |g| g.add_power(uid, power))?;
        }
        if credits != previous {
            g.record_counter_on(
                receipt,
                source,
                crate::CounterKind::Credits,
                credits - previous,
                credits,
            );
        }
        g.named_runner_card(uid)?;
        g.trigger_current(crate::Side::Corp, crate::Event::RunnerCardInstalled)?;
        if first_install {
            g.trigger_current(crate::Side::Corp, crate::Event::FirstRunnerInstall)?;
        }
        let installation = super::reactions::Installation {
            uid,
            from,
            sponsor,
            first_of_kind,
            first_install,
            fee,
            receipt,
        };
        super::reactions::installed(g, installation, &conflicts)?;
        crate::heist::systems::runner_install(g, kind)?;
        // CR 10.3.1 and 9.2.4e. Match install reactions with the new copy
        // active. Rule removals and any losses of hosted cards then resolve
        // above those reactions, with the install as their cause.
        for conflict in conflicts {
            g.during_event(receipt, |g| g.trash(conflict))?;
        }
        Ok(())
    }
}

pub(super) fn over_memory(g: &Game) -> bool {
    memory(g) > max_memory(g)
}

pub fn enforce_memory(g: &mut Game) -> bool {
    if g.runner_pending.is_some() || !over_memory(g) {
        return false;
    }
    g.runner_pending = Some(Pending::OverMemory {
        side: g.side,
        phase: g.phase,
        selected: Vec::new(),
    });
    g.side = Runner;
    g.phase = Phase::Runner;
    true
}

#[cfg(test)]
mod grant_tests {
    use super::*;
    use crate::test_support::{install, table};
    #[test]
    fn granted_plays_waive_only_the_base_click_and_install_discounts_stack_with_host_choices() {
        let mut g = table();
        g.corp.clicks = 1;
        let double = crate::id("corporate_hospitality").unwrap();
        let price = g.play_clicks(double);
        assert_eq!(price, 2);
        assert!(!g.can_play(double));
        assert!(g.can_play_with_clicks(double, price - 1));
        g.runner.clicks = 1;
        g.runner.credits = 2;
        install(&mut g, "hackerspace");
        g.runner.hand[0].id = crate::id("the_artist").unwrap();
        let card = &g.runner.hand[0];
        assert!(!eligible(&g, card));
        assert!(eligible_with(&g, card, 1));
    }
}
