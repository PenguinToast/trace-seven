//! Validate one quote for both menu construction and payment. Unless the
//! player explicitly reviews programs, only an actual shortage interrupts.
use super::{Choice, INVALID, Pending, ask, bonuses, modifiers};
use crate::{Action, Game, Kind, Phase, Piece, PrintId, Result, Side::Runner, Uid, definition};
use trace7_cards::Modifier;

pub(crate) fn memory_cost(g: &Game, p: &Piece) -> i16 {
    if modifiers(p)
        .iter()
        .any(|m| matches!(m, Modifier::MemoryWaivedAtLink(min) if super::link(g) >= *min))
    {
        return 0;
    }
    let mut memory = p.id.card().memory.unwrap_or_default();
    for modifier in modifiers(p) {
        if let Modifier::MemoryPerPower(n) = modifier {
            memory += p.power * n;
        }
    }
    memory
}

pub fn memory(g: &Game) -> i16 {
    g.rig
        .iter()
        .filter(|p| p.faceup)
        .map(|p| memory_cost(g, p))
        .sum()
}

fn limit(g: &Game, grip: usize) -> i16 {
    let extra: i16 = g.runner_sources(grip).map(|(_, b)| b.memory).sum();
    (4 + extra).max(0)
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

pub fn cost(g: &Game, p: &Piece) -> i16 {
    printed_cost(g, p.id)
}

pub fn printed_cost(g: &Game, id: PrintId) -> i16 {
    let (base, discount) = quote(g, id);
    if discount == 0 {
        return base;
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
    if source.used == Some(g.serial) {
        return 0;
    }
    crate::bonus::printed(source)
        .first_install_discount
        .map_or(0, |amount| amount(id))
}

fn quote(g: &Game, id: PrintId) -> (i16, i16) {
    let card = id.card();
    // Apply discounts for an event's own text and active effects together.
    if g.runner_state.free_install && card.kind != Kind::Event {
        return (0, 0);
    }
    let mut value = card.cost.unwrap_or_default();
    if card.kind == Kind::Event {
        value -= bonuses(g)
            .filter_map(|m| match m {
                Modifier::EventDiscount(n) => Some(n),
                _ => None,
            })
            .sum::<i16>();
    } else {
        value -= g.runner_state.install_discount + first_discount(g, id);
    }
    if card.kind == Kind::Resource && !card.has_subtype("virtual") {
        for modifier in g.corp.scored.iter().flat_map(modifiers) {
            if let Modifier::PhysicalResourceTax(n) = modifier {
                value += *n;
            }
        }
    }
    let mut per_breaker = 0;
    if let Some(d) = definition(id) {
        for &m in d.modifiers {
            match m {
                Modifier::SuccessfulRunDiscount(n) if !g.successful.is_empty() => value -= n,
                Modifier::DiscountAfterHq(n)
                    if g.successful.servers().iter().any(|s| s == "hq") =>
                {
                    value -= n
                }
                Modifier::HqIceDiscount(n) => {
                    value -= g.server("hq").map_or(0, |s| s.ice.len() as i16 * n)
                }
                Modifier::IcebreakerDiscount(n) => per_breaker += n,
                _ => {}
            }
        }
    }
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
    (value.max(0), per_breaker)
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
    let budget = crate::pay::install(g, incoming.id).saturating_add(extra);
    let mut shortfall = i32::from(base) - i32::from(budget);
    let mut programs = Vec::new();
    for p in g
        .rig
        .iter()
        .filter(|p| p.faceup && p.id.card().kind == Kind::Program)
    {
        let credits = i32::from(crate::pay::install_credit(g, p, incoming.id));
        shortfall += credits;
        if removed.contains(&p.uid) || Some(p.uid) == candidate {
            continue;
        }
        let value = credits
            + if contributes(p) {
                i32::from(discount)
            } else {
                0
            };
        if value > 0 {
            programs.push((memory_cost(g, p) as usize, value));
        }
    }
    if shortfall <= 0 {
        return true;
    }
    let remaining = max_with_install(g, incoming) - memory_cost(g, incoming);
    if remaining < 0 {
        return false;
    }
    let capacity = usize::min(remaining as usize, programs.iter().map(|(n, _)| n).sum());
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
    g.rig
        .iter()
        .filter(move |p| removable(p, removed) && fundable(g, incoming, removed, Some(p.uid), 0))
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

fn eligible_with(g: &Game, p: &Piece, extra: i16) -> bool {
    matches!(
        p.id.card().kind,
        Kind::Program | Kind::Hardware | Kind::Resource
    ) && definition(p.id).is_some_and(|d| g.unmet_requirement(d).is_none())
        && memory_cost(g, p) <= max_with_install(g, p)
        && fundable(g, p, &[], None, extra)
        && (!hosted(p) || g.ice_hosts_for(p.id).next().is_some())
}

/// Recompute the actual offer after each preceding benefit. Credits
/// reserved for trashing cannot fund an install, but run credits can.
pub(super) fn from_grip(g: &Game) -> impl Iterator<Item = &Piece> {
    discounted_grip(g, 0)
}

/// Preview a potential discount without installing it in the live state.
pub(super) fn discounted_grip(g: &Game, discount: i16) -> impl Iterator<Item = &Piece> {
    g.runner.hand.iter().filter(move |p| {
        eligible_with(g, p, discount)
            && cost(g, p) <= crate::pay::install(g, p.id).saturating_add(discount)
    })
}

fn removable(p: &Piece, removed: &[Uid]) -> bool {
    p.faceup && p.id.card().kind == Kind::Program && !removed.contains(&p.uid)
}

pub fn needs_memory(g: &Game, incoming: &Piece, replacing: &[Uid]) -> bool {
    let freed: i16 = g
        .rig
        .iter()
        .filter(|p| replacing.contains(&p.uid))
        .map(|p| memory_cost(g, p))
        .sum();
    memory(g) - freed + memory_cost(g, incoming) > max_with_install(g, incoming)
}

pub(super) fn options(g: &Game, pending: &Pending, out: &mut Vec<Action>) {
    match pending {
        Pending::OverMemory { selected, .. } => out.extend(
            g.rig
                .iter()
                .filter(|p| valid_trash(g, selected, p))
                .map(|p| Action::Runner(Choice::Trash(p.uid))),
        ),
        Pending::Host { incoming } => out.extend(
            g.ice_hosts_for(incoming.id)
                .map(|p| Action::Runner(Choice::Host(p.uid))),
        ),
        Pending::Memory {
            incoming,
            replacing,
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

pub(super) fn begin(g: &mut Game, incoming: Piece) -> Result<()> {
    if hosted(&incoming) {
        return ask(g, Pending::Host { incoming });
    }
    room(g, incoming, Vec::new())
}

fn review(g: &Game, incoming: &Piece, replacing: &[Uid]) -> bool {
    let requested = replacing.is_empty()
        && (g.runner_state.review_programs
            || g.runner_state
                .program_target
                .is_some_and(|(uid, _)| uid == incoming.uid));
    incoming.id.card().kind == Kind::Program
        && (requested
            || needs_memory(g, incoming, replacing)
            || g.runner_state.always_review_programs
            || g.manual_windows[Runner as usize])
        && replacement_options(g, incoming, replacing).next().is_some()
}

/// Only the action committing the final install owes the quoted credits.
/// A host choice or a further replacement review can change the payment.
pub fn install_price(g: &Game, action: &Action) -> Option<(PrintId, i16)> {
    use super::resource;
    let mut removed = Vec::new();
    let mut commit = false;
    let incoming = match (&g.runner_pending, action) {
        (
            Some(Pending::Memory {
                incoming,
                replacing,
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
            }),
            Action::Runner(Choice::Replace(uid)),
        ) => {
            removed.clone_from(replacing);
            removed.push(*uid);
            incoming
        }
        (Some(Pending::Host { incoming }), Action::Runner(Choice::Host(_))) => incoming,
        (Some(Pending::Searched { found, .. }), Action::Runner(Choice::Install(true))) => found,
        (
            Some(
                Pending::ProgramSearch { .. }
                | Pending::HeapProgram { .. }
                | Pending::HeapBatch { .. }
                | Pending::Grip { .. }
                | Pending::Discount { .. },
            ),
            Action::Runner(Choice::Pick(uid)),
        ) => g.piece(*uid)?,
        (
            Some(Pending::Resource(pending)),
            Action::Runner(Choice::Resource(resource::Choice::Card(uid))),
        ) if matches!(pending.question, resource::Question::Install) => g.piece(*uid)?,
        (
            None,
            Action::Install {
                uid, server: None, ..
            },
        ) => g.piece(*uid)?,
        _ => return None,
    };
    if !commit
        && ((hosted(incoming)
            && !matches!(action, Action::Runner(Choice::Host(_) | Choice::Replace(_))))
            || review(g, incoming, &removed))
    {
        return None;
    }
    let (fee, per_breaker) = quote(g, incoming.id);
    let retained = g
        .rig
        .iter()
        .filter(|p| contributes(p) && !removed.contains(&p.uid))
        .count() as i16;
    Some((incoming.id, (fee - per_breaker * retained).max(0)))
}

fn room(g: &mut Game, incoming: Piece, replacing: Vec<Uid>) -> Result<()> {
    let prompt = review(g, &incoming, &replacing);
    if incoming.id.card().kind == Kind::Program {
        g.runner_state.review_programs = false;
    }
    if prompt {
        return ask(
            g,
            Pending::Memory {
                incoming,
                replacing,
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
            .any(|p| p.uid == *uid && valid_trash(g, &selected, p)) =>
        {
            selected.push(*uid);
            if selected_memory(g, &selected) < memory(g) - max_memory(g) {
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
        (Pending::Host { mut incoming }, Choice::Host(uid))
            if g.ice_hosts_for(incoming.id).any(|p| p.uid == *uid) =>
        {
            incoming.host = Some(*uid);
            room(g, incoming, Vec::new())
        }
        (
            Pending::Memory {
                incoming,
                mut replacing,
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

fn place(g: &mut Game, mut incoming: Piece, replacing: Vec<Uid>) -> Result<()> {
    clear_target(g, incoming.uid);
    if needs_memory(g, &incoming, &replacing) {
        return Err("Free memory before installing this program");
    }
    for uid in replacing {
        g.trash_by(Runner, uid)?;
    }
    let fee = cost(g, &incoming);
    crate::pay::install_pay(g, incoming.id, fee)?;
    if first_discount(g, incoming.id) > 0 {
        g.runner.identity.used = Some(g.serial);
    }
    g.runner_state.install_discount = 0;
    g.runner_state.free_install = false;
    // Replacing an old console or unique copy never refunds its price.
    let conflicts = conflicts(g, &incoming).map(|p| p.uid).collect::<Vec<_>>();
    for uid in conflicts {
        g.trash_by(Runner, uid)?;
    }
    let uid = incoming.uid;
    incoming.installed = g.serial;
    incoming.faceup = true;
    if let Some(balance) = crate::bonus::printed(&incoming).recurring {
        incoming.credits = crate::bonus::refill(g, &incoming, balance.amount);
    }
    let first_program = incoming.id.card().kind == Kind::Program
        && g.runner_state.installed_program != Some(g.serial);
    match incoming.id.card().kind {
        Kind::Program => g.runner_state.installed_program = Some(g.serial),
        Kind::Hardware => g.runner_state.installed_hardware = Some(g.serial),
        Kind::Resource => g.runner_state.installed_resource = Some(g.serial),
        _ => {}
    }
    let kind = incoming.id.card().kind;
    g.rig.push(incoming);
    g.record_occurrence(crate::Occurrence::Installed(Runner));
    super::reactions::installed(g, uid, first_program)?;
    crate::heist::systems::runner_install(g, kind)?;
    super::finish(g)
}

fn selected_memory(g: &Game, selected: &[Uid]) -> i16 {
    g.rig
        .iter()
        .filter(|p| selected.contains(&p.uid))
        .map(|p| memory_cost(g, p))
        .sum()
}

/// After the loss of a memory modifier the rules require a minimal set.
/// For each reachable total below the deficit keep the largest possible
/// smallest program. A final selection is legal exactly when subtracting
/// that smallest program would again leave the rig over its limit.
fn valid_trash(g: &Game, selected: &[Uid], candidate: &Piece) -> bool {
    if !removable(candidate, selected) || memory_cost(g, candidate) <= 0 {
        return false;
    }
    let need = memory(g) - max_memory(g);
    let mut total = memory_cost(g, candidate);
    let mut smallest = total;
    for p in g.rig.iter().filter(|p| selected.contains(&p.uid)) {
        total += memory_cost(g, p);
        smallest = smallest.min(memory_cost(g, p));
    }
    if total >= need {
        return total - smallest < need;
    }
    let mut totals = vec![0; need as usize];
    totals[total as usize] = smallest;
    for p in g
        .rig
        .iter()
        .filter(|p| p.uid != candidate.uid && removable(p, selected))
    {
        let mu = memory_cost(g, p);
        if mu <= 0 {
            continue;
        }
        for n in (total..need).rev() {
            let least = totals[n as usize].min(mu);
            if least == 0 {
                continue;
            }
            let added = n + mu;
            if added >= need {
                if added - least < need {
                    return true;
                }
            } else {
                totals[added as usize] = totals[added as usize].max(least);
            }
        }
    }
    false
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
