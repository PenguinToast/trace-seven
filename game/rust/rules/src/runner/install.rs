//! Validate one quote for both menu construction and payment. Unless the
//! player explicitly reviews programs, only an actual shortage interrupts.
mod follow;
mod price;
mod terms;
use super::{Choice, INVALID, Pending, ask, modifiers};
use crate::play::{HandBlock, HandQuote};
use crate::{Action, Game, Kind, Phase, Piece, PrintId, Result, Side::Runner, Uid, definition};
pub(super) use follow::FollowUp;
use price::{InstallCharge, adjusted, contributes, first_install, first_install_amount};
pub use price::{InstallFrom, InstallWindow, ProjectedEvent, RunnerPrices, cost, printed_cost};
pub(super) use price::{Price, event_charge, price, technology};
pub(crate) use price::{event_adjustment, extra_cost};
pub(super) use terms::Grant;
pub use terms::Suspended;
pub(crate) use terms::Terms;
use trace7_cards::{Modifier, selection::GripInstall};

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
    pool::ordinary_capacity(extra, pool::ordinary_penalty(g, rig))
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

/// A play or install from the grip may use another zone without moving
/// the card into the grip. Keep each physical copy in its original zone
/// for payment, reactions and disclosure. Searches and grip costs still
/// inspect the actual hand.
pub(crate) fn grip_sources(g: &Game, offer: Option<GripInstall>) -> impl Iterator<Item = &Piece> {
    let reinstall = matches!(offer, Some(GripInstall::ReinstallProgram));
    let mut factions = Vec::new();
    let mut hosts = Vec::new();
    for (source, modifier) in super::modifier_sources(g) {
        match modifier {
            Modifier::HeapProgramFaction(faction) => factions.push(faction),
            Modifier::HeldAsHand => hosts.push(source.uid),
            _ => {}
        }
    }
    let heap = if (!reinstall && factions.is_empty()) || g.heap_locked() {
        &[]
    } else {
        g.runner.discard.as_slice()
    };
    let programs = heap.iter().filter(move |p| {
        p.id.card().kind == Kind::Program
            && (reinstall || factions.contains(&p.id.card().faction.as_str()))
    });
    let held = g
        .hosted
        .iter()
        .filter(move |p| !p.is_condition() && p.host.is_some_and(|uid| hosts.contains(&uid)));
    g.runner.hand.iter().chain(programs).chain(held)
}

fn blocked(g: &Game, p: &Piece) -> bool {
    let card = p.id.card();
    g.runner_state.turn_effects.install_prohibited == Some(g.serial)
        || g.run.as_ref().is_some_and(|r| r.run_effects().no_install)
        || super::bonuses(g).any(|m| match m {
            Modifier::VirtualResourcesOnly => {
                card.kind == Kind::Resource && !card.has_subtype("virtual")
            }
            Modifier::BlockInstallSubtype(subtype) => card.has_subtype(subtype),
            _ => false,
        })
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
    // The offer has already checked its price. If no removable program
    // can change it or supply credits we only need to check memory.
    if !modifiers(incoming)
        .iter()
        .any(|m| matches!(m, Modifier::IcebreakerDiscount(_)))
        && !g
            .rig
            .iter()
            .any(|p| p.credits > 0 && p.id.card().kind == Kind::Program)
    {
        return fits(g, incoming, removed, candidate);
    }
    pool::with_providers(g, removed, candidate, |removed, providers| {
        program_budget(
            g,
            incoming,
            removed,
            candidate,
            funding,
            providers,
            &g.runner_state.installation,
        )
        .filter(|budget| budget.covered())
    })
    .is_some()
}

fn program_budget(
    g: &Game,
    incoming: &Piece,
    removed: &[Uid],
    candidate: Option<Uid>,
    funding: Funding,
    providers: &[&Piece],
    grant: &Terms,
) -> Option<pool::Budget> {
    let room = free_memory_after_install(g, incoming, removed, candidate, providers)?;
    let rig = pool::retained(g, removed, candidate);
    let terms = price::adjusted_for(g, incoming.id, grant, None);
    let mut available = i32::from(crate::pay::install(g, incoming.id));
    let mut programs = Vec::new();
    for p in g
        .rig
        .iter()
        .filter(|p| p.faceup && p.id.card().kind == Kind::Program)
    {
        let credits = i32::from(crate::pay::install_credit(g, p, incoming.id));
        available -= credits;
        if hosts::leaving(g, p, removed, candidate) {
            continue;
        }
        let discount = if contributes(p) {
            i32::from(terms.per_breaker())
        } else {
            0
        };
        if discount > 0 || credits > 0 {
            programs.push((p, pool::Funding { discount, credits }));
        }
    }
    // The retained programs can supply either credits or breaker
    // discounts against this price. Only credits can meet its minimum.
    let price = Price::for_placement(g, incoming, grant, terms.before_breakers(), None);
    let budget = pool::Budget {
        available,
        required: funding.required(&price),
        minimum: i32::from(price.minimum()) - i32::from(funding.credit_change),
    };
    Some(room.budget(g, rig, incoming, providers, &programs, budget))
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
            .filter(|p| self.accepts_hosted_program(p))
    }
}

pub(super) fn eligible(g: &Game, p: &Piece) -> bool {
    eligible_with(g, p, 0)
}

// Reserve memory for the incoming program and for its host, which cannot
// be removed to make room. The same restriction applies to free installs.
fn free_memory_after_install(
    g: &Game,
    incoming: &Piece,
    removed: &[Uid],
    candidate: Option<Uid>,
    providers: &[&Piece],
) -> Option<pool::Room> {
    if hosts::leaving(g, incoming, removed, candidate) {
        return None;
    }
    let rig = pool::retained(g, removed, candidate);
    pool::Room::for_install(
        g,
        rig.clone(),
        max_with_install(g, incoming, rig),
        incoming,
        providers,
    )
}

fn fits(g: &Game, incoming: &Piece, removed: &[Uid], candidate: Option<Uid>) -> bool {
    incoming.id.card().kind != Kind::Program
        || pool::with_providers(g, removed, candidate, |removed, providers| {
            free_memory_after_install(g, incoming, removed, candidate, providers)
                .map(|_| pool::Budget::default())
        })
        .is_some()
}

fn placements<'a>(g: &'a Game, p: &'a Piece) -> impl Iterator<Item = std::borrow::Cow<'a, Piece>> {
    use std::borrow::Cow;
    let ordinary = (!hosts::requires_breaker(p)).then_some(Cow::Borrowed(p));
    ordinary
        .into_iter()
        .chain(hosts::destinations(g, p).map(|(host, _)| {
            let mut incoming = p.clone();
            incoming.host = Some(host.uid);
            Cow::Owned(incoming)
        }))
}

pub(super) fn eligible_free(g: &Game, p: &Piece) -> bool {
    permitted(g, p) && placements(g, p).any(|incoming| fits(g, &incoming, &[], None))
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
    permitted(g, p) && placements(g, p).any(|incoming| affordable(g, &incoming, funding))
}

pub(super) fn affordable(g: &Game, p: &Piece, funding: Funding) -> bool {
    !blocked(g, p)
        && funding.covers(&price(g, p), crate::pay::install(g, p.id))
        && fundable(g, p, &[], None, funding)
}

impl Terms {
    /// Standing hints use ordinary terms, while granted plays keep the
    /// active terms. Both advertise the price before an optional sacrifice
    /// and test the same minimum balance needed to enter the action.
    pub(super) fn event_quote(&self, g: &Game, p: &Piece) -> HandQuote {
        let price = self.price(g, p, None);
        let funding = Funding::with_terms(g, p, self, 0, 0);
        HandQuote::fixed(
            price.discounted(0),
            crate::bounded_stat(funding.required(&price)),
            crate::pay::event(g, p.id),
        )
    }
}

impl Game {
    /// Compare reachable destinations before filtering them by price.
    /// Each candidate keeps its own memory, discounts and paying accounts.
    pub(crate) fn runner_hand_quote(&self, p: &Piece) -> HandQuote {
        let terms = Terms::default();
        if p.id.card().kind == Kind::Event {
            return terms.event_quote(self, p);
        }
        let funding = Funding::with_terms(self, p, &terms, 0, 0);
        let quote = |incoming: &Piece| {
            let price = terms.price(self, incoming, None);
            let (required, available) = match incoming.id.card().kind {
                Kind::Program => {
                    let budget = pool::with_providers(self, &[], None, |removed, providers| {
                        program_budget(self, incoming, removed, None, funding, providers, &terms)
                    })?;
                    (budget.required, crate::bounded_stat(budget.available))
                }
                _ => (
                    funding.required(&price),
                    crate::pay::install(self, incoming.id),
                ),
            };
            Some(HandQuote::fixed(
                price.discounted(0),
                crate::bounded_stat(required),
                available,
            ))
        };
        let blocker = if hosted(p) && self.ice_hosts_for(p.id).next().is_none() {
            HandBlock::Ice
        } else if let Some(result) = placements(self, p)
            .filter_map(|incoming| quote(&incoming))
            .reduce(HandQuote::alternative)
        {
            return result;
        } else if hosts::requires_breaker(p) && hosts::destinations(self, p).next().is_none() {
            HandBlock::Attachment
        } else {
            HandBlock::Memory
        };
        HandQuote {
            cost: Some(self.runner_hand_cost(p)),
            blocker: Some(blocker),
        }
    }
}

/// Recompute the actual offer after each preceding benefit. Credits
/// reserved for trashing cannot fund an install, but run credits can.
pub(super) fn from_grip(g: &Game) -> impl Iterator<Item = &Piece> {
    discounted_grip(g, 0)
}

/// Preview a potential discount without installing it in the live state.
pub(super) fn discounted_grip(g: &Game, discount: i16) -> impl Iterator<Item = &Piece> {
    grip_sources(g, None).filter(move |p| eligible_with(g, p, discount))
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
        Pending::OverMemory { selected, .. } => {
            let selected = pool::pending(g, selected);
            out.extend(
                g.rig
                    .iter()
                    .filter(|p| pool::valid_trash(g, selected, p))
                    .map(|p| Action::Runner(Choice::Trash(p.uid))),
            );
        }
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
    begin_with(g, incoming, from, None, None)
}

pub(super) fn begin_with(
    g: &mut Game,
    incoming: Piece,
    from: crate::Location,
    sponsor: Option<Uid>,
    follow: Option<FollowUp>,
) -> Result<()> {
    g.runner_state
        .select_install(incoming.uid, from, sponsor, follow);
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
    if matches!(
        from,
        crate::Location::Hand | crate::Location::Discard | crate::Location::Hosted
    ) {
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
            Self::AfterReplacements => commit_fixed(g, incoming),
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
        let host_discount = hosts::discount(self, incoming);
        let programs = self
            .rig
            .iter()
            .filter(|p| removable(p, &[]))
            .map(|p| ProgramContribution {
                piece: p,
                memory: memory_cost(self, p),
                discount: if contributes(p) {
                    terms.per_breaker()
                } else {
                    0
                },
                credits: crate::pay::install_credit(self, p, incoming.id),
            })
            .collect();
        Some(ProgramQuote {
            memory,
            max_memory: max_with_install(self, incoming, self.rig.iter()),
            cost: terms.signed(self) - host_discount + extra_cost(self, incoming),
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
            || adjusted(g, incoming.id).signed(g) >= hosts::discount(g, incoming))
}

// In a sequential review there is no batch plan to signal the last pick.
// Keep explicit consent across those intermediate choices.
fn keep_reviewing(g: &Game, incoming: &Piece, requested: bool) -> bool {
    requested && !additive_review(g, incoming)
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
    /// Check the current offer even for an untargeted review. Only a
    /// direct install can offer a replacement suggestion. Its handle must
    /// still identify one of the copies eligible for this exact program.
    pub fn review_target(
        &self,
        action: &Action,
        handle: Option<&str>,
    ) -> Result<Option<(Uid, Uid)>> {
        const INVALID: &str = "Invalid install plan";
        if self.side != Runner || self.funding.is_some() {
            return Err(INVALID);
        }
        let review = self.program_review(action).ok_or(INVALID)?;
        let Some(handle) = handle else {
            return Ok(None);
        };
        let old = review
            .targets
            .into_iter()
            .find(|&uid| self.uid(uid) == handle)
            .ok_or(INVALID)?;
        Ok(Some((review.incoming, old)))
    }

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

/// A proposal still needs a choice that can change the amount. Once the
/// amount is fixed, a search or replacement can defer collection but
/// cannot turn a free install back into an unpriced proposal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallQuote {
    Proposal {
        estimate: i16,
    },
    Charge {
        print: PrintId,
        credits: i16,
        deferred: bool,
    },
}

impl InstallQuote {
    /// The amount an older recording may have named before final payment.
    pub fn quoted(self) -> i16 {
        match self {
            Self::Proposal { estimate } => estimate,
            Self::Charge { credits, .. } => credits,
        }
    }

    pub fn charge(self) -> Option<(PrintId, i16)> {
        match self {
            Self::Proposal { .. } => None,
            Self::Charge { print, credits, .. } => Some((print, credits)),
        }
    }
}

pub fn install_price(g: &Game, action: &Action) -> Option<(PrintId, i16)> {
    install_quote(g, action)?.charge()
}

/// The same incoming card determines both a host's price adjustment and
/// whether the Runner can review replacements at that destination.
fn placement_pick<'a>(g: &'a Game, action: &Action) -> Option<InstallPick<'a>> {
    match (&g.runner_pending, action) {
        (Some(Pending::Host { incoming }), Action::Runner(Choice::Host(uid))) => {
            let mut selected = incoming.clone();
            selected.host = Some(*uid);
            Some(InstallPick {
                original: incoming,
                proposed: Some(selected),
                search: false,
            })
        }
        (Some(Pending::Host { incoming }), Action::Runner(Choice::Decline)) => {
            Some(InstallPick::new(incoming))
        }
        (Some(Pending::Searched { found, .. }), Action::Runner(Choice::Install(true))) => {
            Some(InstallPick::new(found))
        }
        _ => install_pick(g, action),
    }
}

impl Game {
    /// A button can enter room() without itself offering a replacement,
    /// e.g. confirming an install from the heap or choosing its host.
    /// An open review already consumed the one-shot request.
    pub(crate) fn install_review_consent(
        &self,
        action: &Action,
        offered: bool,
    ) -> Option<crate::terms::InstallReview> {
        use crate::terms::InstallReview;
        if self.side != Runner || self.funding.is_some() {
            return None;
        }
        let requested = self.runner_state.review_programs;
        let stop_when_fits = !self.automation().finish_program_review();
        if offered {
            return Some(InstallReview {
                requested,
                stop_when_fits,
            });
        }
        let picked;
        let incoming = match (&self.runner_pending, action) {
            (
                Some(Pending::Memory {
                    incoming,
                    replacing,
                    requested,
                }),
                Action::Runner(Choice::Replace(uid)),
            ) => {
                if keep_reviewing(self, incoming, *requested) {
                    return None;
                }
                let mut removed = replacing.clone();
                removed.push(*uid);
                return review(self, incoming, &removed).then_some(InstallReview {
                    requested: false,
                    stop_when_fits,
                });
            }
            (
                Some(Pending::DiscountCost(offer)),
                Action::Runner(Choice::Pick(_) | Choice::Pass),
            ) => offer.target(self)?,
            _ => {
                picked = placement_pick(self, action)?;
                picked.for_price()
            }
        };
        if incoming.id.card().kind != Kind::Program {
            return None;
        }
        let can_review = review(self, incoming, &[]);
        (requested || can_review).then_some(InstallReview {
            requested,
            stop_when_fits: can_review && stop_when_fits,
        })
    }
}

/// A host choice or a further replacement review can change the payment.
pub fn install_quote(g: &Game, action: &Action) -> Option<InstallQuote> {
    let picked;
    let mut search = false;
    let mut removed = Vec::new();
    let mut commit = false;
    let mut destination = false;
    let incoming = match (&g.runner_pending, action) {
        (Some(Pending::VariableInstall { incoming, price }), Action::Runner(Choice::Amount(n))) => {
            return Some(InstallQuote::Charge {
                print: incoming.id,
                credits: price.cost(*n),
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
        _ => {
            destination = matches!(g.runner_pending, Some(Pending::Host { .. }));
            picked = placement_pick(g, action)?;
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
                || super::discount::virus(g, incoming, &g.runner_state.installation).is_some())
        || !commit
            && ((choosing && (hosted(incoming) || hosts::choices(g, incoming, 0).next().is_some()))
                || review(g, incoming, &removed))
    {
        let estimate = match action {
            Action::Install { cost, .. } => *cost,
            _ => cost(g, incoming),
        };
        return Some(InstallQuote::Proposal { estimate });
    }
    Some(InstallQuote::Charge {
        print: incoming.id,
        credits: g.install_cost_after_replacements(incoming, &removed),
        deferred: search || !removed.is_empty(),
    })
}

impl Game {
    /// A complete memory plan fixes which discounts survive. A later
    /// choice of X still owns its own price.
    pub fn program_replacement_price(&self, removed: &[Uid]) -> Option<(PrintId, i16)> {
        let incoming = self.program_under_review()?;
        variable_price(self, incoming).is_none().then(|| {
            (
                incoming.id,
                self.install_cost_after_replacements(incoming, removed),
            )
        })
    }

    /// The price of this specific plan, before any of its cards move.
    /// Excess discounts cannot pay mandatory additional costs.
    pub(crate) fn install_cost_after_replacements(&self, incoming: &Piece, removed: &[Uid]) -> i16 {
        let terms = adjusted(self, incoming.id);
        let retained = pool::retained(self, removed, None)
            .filter(|p| contributes(p))
            .count() as i16;
        Price::for_placement(
            self,
            incoming,
            &self.runner_state.installation,
            terms.before_breakers() - terms.per_breaker() * retained,
            None,
        )
        .discounted(0)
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
        ) => {
            selected.truncate(pool::pending(g, &selected).len());
            if !g
                .rig
                .iter()
                .any(|p| p.uid == *uid && pool::valid_trash(g, &selected, p))
            {
                return Err(INVALID);
            }
            selected.push(*uid);
            if !pool::fits(g, &selected) {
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
            let reviewing = keep_reviewing(g, &incoming, requested);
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
    if g.replacing_heap() {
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
        let terms = price(g, &incoming);
        let minimum = terms.minimum();
        let adjustment = terms.ordinary.saturating_add(terms.additional);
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
    commit_fixed(g, incoming)
}

fn commit_fixed(g: &mut Game, incoming: Piece) -> Result<()> {
    let charge = InstallCharge::fixed(g, &incoming)?;
    commit_install(g, incoming, charge, 0)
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
    let charge = InstallCharge::variable(g, &incoming, price, n)?;
    commit_install(
        g,
        incoming,
        charge,
        n.checked_mul(i16::from(price.rate)).ok_or(INVALID)?,
    )
}

/// The copy is out of the grip and the debit is final. An earlier
/// payment reaction can still ask a question before the card is active.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PaidInstall {
    incoming: Piece,
    #[serde(flatten)]
    charge: InstallCharge,
    power: i16,
    from: crate::Location,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sponsor: Option<Uid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    follow_up: Option<FollowUp>,
}

fn commit_install(g: &mut Game, incoming: Piece, charge: InstallCharge, power: i16) -> Result<()> {
    let (from, sponsor, follow_up) =
        std::mem::take(&mut g.runner_state.installation).finish(incoming.uid)?;
    let checkpoint = g.before_cost();
    if charge.fee != 0 {
        crate::pay::install_pay(g, (&incoming).into(), charge.fee)?;
    }
    let paid = PaidInstall {
        incoming,
        charge,
        power,
        from,
        sponsor,
        follow_up,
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
        charge: InstallCharge::default(),
        power: 0,
        from: crate::Location::Hand,
        sponsor: None,
        follow_up: None,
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
            charge,
            power,
            from,
            sponsor,
            follow_up,
        } = self;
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
            Kind::Program => g.runner_state.this_turn.installed_program != Some(g.serial),
            Kind::Hardware => g.runner_state.this_turn.installed_hardware != Some(g.serial),
            _ => false,
        };
        match incoming.id.card().kind {
            Kind::Program => g.runner_state.this_turn.installed_program = Some(g.serial),
            Kind::Hardware => g.runner_state.this_turn.installed_hardware = Some(g.serial),
            Kind::Resource => g.runner_state.installed_resource = Some(g.serial),
            _ => {}
        }
        let kind = incoming.id.card().kind;
        let source = crate::Source::from(&incoming);
        let credits = incoming.credits;
        // Reinstallation is a new object for any earlier turn-long grant.
        g.runner_state
            .turn_effects
            .strength
            .retain(|&(target, _)| target != uid);
        let target = incoming.installation_id();
        g.rig.push(incoming);
        if let Some(follow) = follow_up {
            follow.placed(g, target, sponsor)?;
        }
        let receipt = g.record_install(source, source, from.clone(), None);
        charge.record(g, receipt, source.print);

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
            fee: charge.fee,
            receipt,
        };
        super::reactions::installed(g, installation)?;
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
