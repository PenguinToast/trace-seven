//! Validate one quote for both menu construction and payment. Unless the
//! player explicitly reviews programs, only an actual shortage interrupts.
use super::{Choice, INVALID, Pending, ask, bonuses, modifiers};
use crate::{Action, Game, Kind, Phase, Piece, PrintId, Result, Side::Runner, Uid, definition};
use trace7_cards::Modifier;

use super::{
    memory::{self as pool, Ledger},
    program_hosts as hosts,
};

pub fn memory_cost(g: &Game, p: &Piece) -> i16 {
    Ledger::new(g).cost(g, p)
}

pub fn memory(g: &Game) -> i16 {
    Ledger::new(g).total(g, &[])
}

fn limit(g: &Game, grip: usize) -> i16 {
    let extra: i16 = g.runner_sources(grip).map(|(_, b)| b.memory).sum();
    (4 + extra - pool::ordinary_penalty(g)).max(0)
}

pub fn max_memory(g: &Game) -> i16 {
    limit(g, g.runner.hand.len())
}

fn max_with_install(g: &Game, incoming: &Piece) -> i16 {
    // During a quote the incoming card can still be in the grip. During
    // replacement review it's already in transit and mustn't count twice.
    let from_hand = g.runner.hand.iter().any(|p| p.uid == incoming.uid);
    limit(g, g.runner.hand.len() - usize::from(from_hand))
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
    let mut tax = named_tax(g, p.id);
    if let Some(amount) = super::discount::virus(g, p) {
        tax = tax.saturating_sub(amount);
    }
    if g.runner_state.heap_install == Some(p.uid) || g.runner.discard.iter().any(|q| q.uid == p.uid)
    {
        for modifier in bonuses(g) {
            if let Modifier::FromHeapDiscount(n) = modifier {
                tax = tax.saturating_sub(n);
            }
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
    if p.id.card().kind != Kind::Program {
        return tax;
    }
    tax.saturating_add(heap_tax(g, p))
}

fn heap_tax(g: &Game, p: &Piece) -> i16 {
    let identity = &g.runner.identity;
    if g.suppressed(identity.uid)
        || !modifiers(identity).contains(&Modifier::HeapInstallTaxPerPower)
        || g.runner_state.free_install
    {
        return 0;
    }
    if g.runner_state.heap_install == Some(p.uid) || g.runner.discard.iter().any(|q| q.uid == p.uid)
    {
        identity.power
    } else {
        0
    }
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

pub fn cost(g: &Game, p: &Piece) -> i16 {
    (printed_cost(g, p.id) - hosts::rules(g, p).map_or(0, |r| r.discount))
        .max(0)
        .saturating_add(extra_cost(g, p))
        .max(0)
}

pub fn printed_cost(g: &Game, id: PrintId) -> i16 {
    with_installed_breakers(g, quote(g, id))
}

impl Game {
    /// A standing hand action has ordinary modifiers but no permission or
    /// discount from another card's currently resolving install instruction.
    pub fn runner_hand_cost(&self, id: PrintId) -> i16 {
        with_installed_breakers(self, adjusted_for(self, id, 0))
    }
}

fn with_installed_breakers(g: &Game, (base, discount): (i16, i16)) -> i16 {
    if discount == 0 {
        return base.max(0);
    }
    let count = g.rig.iter().filter(|p| contributes(p)).count() as i16;
    (base - count * discount).max(0)
}

fn contributes(p: &Piece) -> bool {
    p.faceup && p.id.card().has_subtype("icebreaker")
}

/// Keep the unfloored price and discount per installed breaker separate.
/// Trashing a breaker to make room can increase the eventual price.
fn first_discount(g: &Game, id: PrintId) -> i16 {
    let source = &g.runner.identity;
    if source.used == Some(g.serial) || g.suppressed(source.uid) {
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
    if g.runner_state.free_install && id.card().kind != Kind::Event {
        return (0, 0);
    }
    adjusted_for(g, id, g.runner_state.install_discount)
}

fn adjusted_for(g: &Game, id: PrintId, install_discount: i16) -> (i16, i16) {
    let card = id.card();
    // Apply discounts for an event's own text and active effects together.
    let mut value = card.cost.unwrap_or_default();
    if card.kind == Kind::Event {
        value += event_adjustment(g);
    } else {
        value -= install_discount + first_discount(g, id);
        if card.kind == Kind::Program {
            for modifier in bonuses(g) {
                if let Modifier::ProgramDiscount(n) = modifier {
                    value -= n;
                }
            }
        }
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
    value -= reduction;
    if matches!(card.kind, Kind::Program | Kind::Hardware)
        && g.runner_state.installed_program != Some(g.serial)
    {
        for m in bonuses(g) {
            match m {
                Modifier::FirstProgramDiscount(n) if card.kind == Kind::Program => value -= n,
                Modifier::FirstHardwareOrProgramDiscount(n)
                    if g.runner_state.installed_hardware != Some(g.serial) =>
                {
                    value -= n
                }
                _ => {}
            }
        }
    }
    (value, per_breaker)
}

fn printed_discount(g: &Game, id: PrintId) -> (i16, i16) {
    let mut amount = 0;
    let mut per_breaker = 0;
    if let Some(d) = definition(id) {
        for &m in d.modifiers {
            match m {
                Modifier::SuccessfulRunDiscount(n) if !g.successful.is_empty() => amount += n,
                Modifier::DiscountAfterHq(n)
                    if g.successful.servers().iter().any(|s| s == "hq") =>
                {
                    amount += n
                }
                Modifier::LinkDiscount(n) => amount += super::link(g) * n,
                Modifier::HqIceDiscount(n) => {
                    amount += g.server("hq").map_or(0, |s| s.ice.len() as i16 * n)
                }
                Modifier::IcebreakerDiscount(n) => per_breaker += n,
                _ => {}
            }
        }
    }
    (amount, per_breaker)
}

/// Only programs that stay installed can fund or discount an install.
/// A single pass per program finds the highest credit value retainable
/// within the memory left for the current rig.
fn fundable(
    g: &Game,
    incoming: &Piece,
    removed: &[Uid],
    candidate: Option<Uid>,
    extra: i16,
) -> bool {
    if incoming.id.card().kind != Kind::Program {
        return true;
    }
    let host = incoming
        .host
        .and_then(|uid| g.rig.iter().find(|p| p.uid == uid));
    if host.is_some_and(|p| hosts::leaving(g, p, removed, candidate)) {
        return false;
    }
    let available = max_with_install(g, incoming)
        - memory_cost(g, incoming)
        - host.map_or(0, |h| memory_cost(g, h));
    if available < 0 {
        return false;
    }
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
    let budget = crate::pay::install(g, incoming.id)
        .saturating_add(extra)
        .saturating_add(hosts::rules(g, incoming).map_or(0, |r| r.discount));
    let mut shortfall = i32::from(base) + i32::from(extra_cost(g, incoming)) - i32::from(budget);
    let mut programs = Vec::new();
    for p in g
        .rig
        .iter()
        .filter(|p| p.faceup && p.id.card().kind == Kind::Program)
    {
        let credits = i32::from(crate::pay::install_credit(g, p, incoming.id));
        shortfall += credits;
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
            // Memory of the selected host has already been reserved.
            let memory = if Some(p.uid) == incoming.host {
                0
            } else {
                memory_cost(g, p) as usize
            };
            programs.push((memory, value));
        }
    }
    if shortfall <= 0 {
        return true;
    }
    let capacity = usize::min(available as usize, programs.iter().map(|(n, _)| n).sum());
    let mut best = vec![0; capacity + 1];
    for (memory, value) in programs {
        for n in (memory..=capacity).rev() {
            best[n] = best[n].max(best[n - memory] + value);
        }
        if best[capacity] >= shortfall {
            return true;
        }
    }
    false
}

pub fn replacement_options<'a>(
    g: &'a Game,
    incoming: &'a Piece,
    removed: &'a [Uid],
) -> impl Iterator<Item = &'a Piece> {
    g.rig.iter().filter(move |p| {
        removable(p, removed)
            && !hosts::leaving(g, p, removed, None)
            && fundable(g, incoming, removed, Some(p.uid), 0)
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

pub(super) fn eligible_free(g: &Game, p: &Piece) -> bool {
    eligible_with(g, p, i16::MAX)
}

pub(super) fn eligible_with(g: &Game, p: &Piece, extra: i16) -> bool {
    can_pay(g, p, extra.saturating_add(super::discount::funding(g, p)))
}

pub(super) fn can_pay(g: &Game, p: &Piece, extra: i16) -> bool {
    matches!(
        p.id.card().kind,
        Kind::Program | Kind::Hardware | Kind::Resource
    ) && !blocked(g, p)
        && definition(p.id).is_some_and(|d| g.unmet_requirement(d).is_none())
        && (!hosted(p) || g.ice_hosts_for(p.id).next().is_some())
        && ((!hosts::requires_breaker(p) && affordable(g, p, extra))
            || hosts::choices(g, p, extra).next().is_some())
}

pub(super) fn affordable(g: &Game, p: &Piece, extra: i16) -> bool {
    !blocked(g, p)
        && cost(g, p).saturating_sub(extra).max(extra_cost(g, p)) <= crate::pay::install(g, p.id)
        && fundable(g, p, &[], None, extra)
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
    let mut pools = Ledger::new(g);
    let occupied = pools.total(g, replacing);
    occupied + pools.allocate(g, incoming) > max_with_install(g, incoming)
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
            if !hosts::requires_breaker(incoming) && affordable(g, incoming, 0) {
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
    room(g, incoming, Vec::new())
}

pub(super) fn begin(g: &mut Game, incoming: Piece, from: crate::Location) -> Result<()> {
    g.runner_state.install_from = Some(from);
    super::discount::offer(g, incoming, super::discount::Destination::Install)
}

pub(super) fn after_discount(g: &mut Game, incoming: Piece) -> Result<()> {
    if hosted(&incoming) || hosts::choices(g, &incoming, 0).next().is_some() {
        return ask(g, Pending::Host { incoming });
    }
    room(g, incoming, Vec::new())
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
        let offered = install_pick(self, action)?;
        self.review_offer(
            &offered,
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
            targets: if direct {
                options.map(|p| p.uid).collect()
            } else {
                vec![]
            },
        })
    }
}

/// Resolve a pick to the proposed physical installation. Host selection can
/// change both its memory and the set of programs that can be removed.
fn install_pick<'a>(g: &'a Game, action: &Action) -> Option<std::borrow::Cow<'a, Piece>> {
    use super::resource;
    use std::borrow::Cow;
    let uid = match (&g.runner_pending, action) {
        (
            Some(Pending::HostFromPile {
                source,
                area: Some(_),
            }),
            Action::Runner(Choice::Pick(uid)),
        ) => {
            return hosts::proposed(g, *source, g.piece(*uid)?).map(Cow::Owned);
        }
        (
            Some(
                Pending::Stack { .. }
                | Pending::StackInstall { .. }
                | Pending::InstallHeld { .. }
                | Pending::HeapProgram { .. }
                | Pending::HeapBatch { .. }
                | Pending::Grip { .. }
                | Pending::Discount { .. }
                | Pending::Temporary {
                    prompt:
                        super::ProgramPrompt::Grip
                        | super::ProgramPrompt::Heap
                        | super::ProgramPrompt::Stack,
                    ..
                }
                | Pending::ChooseSetAside { .. }
                | Pending::Promote { .. },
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
                Some(crate::Effect::ReplaceBreach(
                    trace7_cards::selection::Instead::HeapProgram
                ))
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
    g.piece(uid).map(Cow::Borrowed)
}

/// Only the action committing the final install owes the quoted credits.
/// A host choice or a further replacement review can change the payment.
pub fn install_price(g: &Game, action: &Action) -> Option<(PrintId, i16)> {
    let picked;
    let mut removed = Vec::new();
    let mut commit = false;
    let mut destination = false;
    let mut selected;
    let incoming = match (&g.runner_pending, action) {
        (Some(Pending::VariableInstall { incoming, price }), Action::Runner(Choice::Amount(n))) => {
            return Some((incoming.id, price.cost(*n)));
        }
        (None, Action::Answer(true))
            if g.prompt
                .is_some_and(|q| matches!(q.effect, crate::Effect::InstallRevealedTop(_))) =>
        {
            g.runner.deck.first()?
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
        (Some(Pending::InstallFromHeap { source, .. }), Action::Runner(Choice::Confirm(true))) => {
            g.piece(*source)?
        }
        (Some(Pending::Searched { found, .. }), Action::Runner(Choice::Install(true))) => found,
        _ => {
            picked = install_pick(g, action)?;
            &*picked
        }
    };
    if !commit
        && ((!destination
            && !matches!(action, Action::Runner(Choice::Replace(_)))
            && (hosted(incoming) || hosts::choices(g, incoming, 0).next().is_some()))
            || review(g, incoming, &removed))
    {
        return None;
    }
    let (fee, per_breaker) = quote(g, incoming.id);
    let retained = g
        .rig
        .iter()
        .filter(|p| contributes(p) && !hosts::leaving(g, p, &removed, None))
        .count() as i16;
    let reduction = hosts::rules(g, incoming).map_or(0, |r| r.discount);
    Some((
        incoming.id,
        (fee - per_breaker * retained - reduction)
            .max(0)
            .saturating_add(extra_cost(g, incoming))
            .max(0),
    ))
}

fn room(g: &mut Game, incoming: Piece, replacing: Vec<Uid>) -> Result<()> {
    let prompt = review(g, &incoming, &replacing);
    // Pin explicit consent to this review. A later timing change must
    // neither consume it for another install nor silently dismiss it.
    let requested = replacing.is_empty()
        && (g.runner_state.review_programs
            || g.runner_state
                .program_target
                .is_some_and(|(uid, _)| uid == incoming.uid));
    if incoming.id.card().kind == Kind::Program {
        g.runner_state.review_programs = false;
    }
    if prompt {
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
            if Ledger::new(g).total(g, &selected) > max_memory(g) {
                return ask(
                    g,
                    Pending::OverMemory {
                        phase,
                        side,
                        selected,
                    },
                );
            }
            for uid in selected {
                g.trash_by(Runner, uid)?;
            }
            g.side = side;
            g.phase = phase;
            Ok(())
        }
        (Pending::Host { incoming }, Choice::Decline)
            if !hosted(&incoming)
                && !hosts::requires_breaker(&incoming)
                && affordable(g, &incoming, 0) =>
        {
            room(g, incoming, Vec::new())
        }
        (Pending::Host { mut incoming }, Choice::Host(uid))
            if if hosted(&incoming) {
                g.ice_hosts_for(incoming.id).any(|p| p.uid == *uid)
            } else {
                hosts::choices(g, &incoming, 0).any(|(p, _)| p.uid == *uid)
            } =>
        {
            incoming.host = Some(*uid);
            room(g, incoming, Vec::new())
        }
        (
            Pending::Memory {
                incoming,
                mut replacing,
                ..
            },
            Choice::Replace(uid),
        ) if replacement_options(g, &incoming, &replacing).any(|p| p.uid == *uid) => {
            clear_target(g, incoming.uid);
            replacing.push(*uid);
            room(g, incoming, replacing)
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
    for uid in replacing {
        if g.rig.iter().any(|p| p.uid == uid) {
            g.trash_unpreventable(Runner, uid)?;
        }
    }
    // Choose X before committing payment. A discount can cover positive
    // values of X and must not be lost by flooring the base price first.
    if !g.runner_state.free_install
        && let Some((rate, draw)) = modifiers(&incoming).iter().find_map(|m| match *m {
            Modifier::BuyPower {
                per_credit,
                prefer_draw,
            } => Some((per_credit, prefer_draw)),
            _ => None,
        })
    {
        let adjustment = adjusted(g, incoming.id)
            .0
            .saturating_sub(hosts::rules(g, &incoming).map_or(0, |r| r.discount))
            .saturating_add(extra_cost(g, &incoming));
        let maximum = crate::pay::install(g, incoming.id)
            .saturating_sub(adjustment)
            .max(0)
            .min(i16::MAX / i16::from(rate.max(1)));
        let price = super::PowerPrice {
            adjustment,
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

fn commit_install(g: &mut Game, mut incoming: Piece, fee: i16, power: i16) -> Result<()> {
    let intrinsic = if !g.runner_state.free_install && g.activity.is_some() {
        printed_discount(g, incoming.id).0
    } else {
        0
    };
    let grant = if g.runner_state.free_install {
        incoming.id.card().cost.unwrap_or_default()
    } else {
        g.runner_state.install_discount
    };
    crate::pay::install_pay(g, incoming.id, fee)?;
    if first_discount(g, incoming.id) > 0 {
        g.runner.identity.used = Some(g.serial);
    }
    g.runner_state.install_discount = 0;
    g.runner_state.virus_offer_resolved = None;
    g.runner_state.free_install = false;
    // Replacing an old console or unique copy never refunds its price.
    let conflicts = conflicts(g, &incoming).map(|p| p.uid).collect::<Vec<_>>();
    for uid in conflicts {
        g.trash_by(Runner, uid)?;
    }
    let uid = incoming.uid;
    incoming.installed = g.serial;
    incoming.faceup = true;
    let previous = incoming.credits;
    if let Some(balance) = crate::bonus::printed(&incoming).recurring {
        incoming.credits = crate::bonus::refill(g, &incoming, balance.amount);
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
    g.rig.push(incoming);
    let from = g
        .runner_state
        .install_from
        .take()
        .unwrap_or(crate::Location::Other);
    let receipt = g.record_install(source, source, from, None);
    if grant > 0 || intrinsic > 0 {
        let base = source.print.card().cost.unwrap_or_default();
        if fee.saturating_add(grant).saturating_add(intrinsic) >= base {
            g.record_discount(receipt, base, fee, intrinsic);
        }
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
    super::reactions::installed(g, uid, first_of_kind, first_install, fee, receipt)?;
    crate::heist::systems::runner_install(g, kind)?;
    super::finish(g)
}

pub fn enforce_memory(g: &mut Game) -> bool {
    if g.runner_pending.is_some() || memory(g) <= max_memory(g) {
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
