//! A grouped pick records physical copies. Commit the entire group before
//! notifying trash observers. Exposures are separate, ordered events.
use super::*;
use cards::orders::RezWaiver;
use cards::selection::RunnerPile::{self, *};
pub(super) mod batch;

/// Exposure predictions list the Corp installable types first.
pub const PREDICTIONS: &[Kind] = {
    use Kind::*;
    &[
        Asset, Ice, Operation, Upgrade, Agenda, Event, Program, Hardware, Resource, Identity,
    ]
};

pub fn event_choices(g: &Game) -> Vec<PrintId> {
    let identity = &g.runner.identity;
    let Some(terms) = definition(identity.id).and_then(|d| d.event_supply) else {
        return Vec::new();
    };
    let Ok(pool) = g.pool_scope() else {
        return Vec::new();
    };
    pool.all()
        .iter()
        .copied()
        .filter(|id| {
            let c = id.card();
            c.kind == Kind::Event
                && c.has_subtype(terms.subtype)
                && !g
                    .hosted
                    .iter()
                    .any(|p| p.host == Some(identity.uid) && p.id == *id)
        })
        .collect()
}

/// Match the private pre-deal picker to a single identity's still-unfilled
/// supply. Declining a partial selection is never an answer to this prompt.
pub fn event_slots(g: &Game, host: Uid, available: usize) -> Option<usize> {
    let identity = &g.runner.identity;
    let supply = definition(identity.id)?.event_supply?;
    if host != identity.uid {
        return None;
    }
    let assigned = g.hosted.iter().filter(|p| p.host == Some(host)).count();
    Some(
        usize::from(supply.count)
            .saturating_sub(assigned)
            .min(available),
    )
}

/// Validate all names against the same offer, before creating any copies.
/// The first name is the ordinary submitted action, followed by this suffix.
pub(crate) fn event_batch(g: &Game, selected: &[Action]) -> Option<Vec<PrintId>> {
    let prompt = g.prompt?;
    if g.side != Runner || prompt.effect != Effect::RunnerPile(CreateEvents) {
        return None;
    }
    let mut available = event_choices(g);
    if selected.is_empty() || selected.len() != event_slots(g, prompt.source, available.len())? {
        return None;
    }
    let mut names = Vec::with_capacity(selected.len() - 1);
    for (i, action) in selected.iter().enumerate() {
        let Action::Name(id) = action else {
            return None;
        };
        let index = available.iter().position(|p| p == id)?;
        available.swap_remove(index);
        if i > 0 {
            names.push(*id);
        }
    }
    Some(names)
}

/// Card effects waive the basic play action. Additional clicks and
/// payments still apply unless the granting text explicitly waives them.
fn granted_event(g: &Game, p: &Piece, free: bool) -> Option<(u8, i16)> {
    if p.id.card().kind != Kind::Event {
        return None;
    }
    let clicks = if free {
        0
    } else {
        g.play_clicks(p.id).saturating_sub(1)
    };
    if !g.can_play_with_costs(p, clicks, free) {
        return None;
    }
    let price = if free {
        0
    } else {
        runner::discount::event_offer(g, p)?
    };
    Some((clicks, price))
}

fn play_event(g: &mut Game, uid: Uid, free: bool) -> Result<()> {
    let (clicks, _) = g
        .piece(uid)
        .and_then(|p| granted_event(g, p, free))
        .ok_or("Cannot play event")?;
    g.start_granted_play(uid);
    if clicks > 0 {
        g.spend(Runner, clicks)?;
    }
    let from = g.location_before_move(uid);
    if free {
        let mut card = g.take(uid)?;
        card.host = None;
        return g.play_with_costs(card, None, true, from);
    }
    runner::discount::PlayTerms::Normal { basic: false, from }.begin(g, uid)
}

pub(crate) fn recoverable_faction(g: &Game) -> bool {
    available(g, RecoverFaction).next().is_some()
}

pub(crate) fn has_event_to_replay(g: &Game) -> bool {
    available(g, ReplayEvent { free: true }).next().is_some()
}

fn can_offer_event(g: &Game, p: &Piece) -> bool {
    let host = &g.runner.identity;
    p.host == Some(host.uid)
        && p.id.card().kind == Kind::Event
        && definition(host.id)
            .and_then(|d| d.event_supply)
            .is_some_and(|s| host.virus >= s.viruses)
        && granted_event(g, p, false).is_some()
}

fn available(g: &Game, rule: RunnerPile) -> impl Iterator<Item = &Piece> {
    let grip = matches!(rule, ExtraEvent | InstallProgramFree(_) | InstallFacedown);
    let remote = matches!(
        rule,
        AdvanceRemote { .. } | ExposeRemote | PredictExposure { .. }
    );
    let board = matches!(
        rule,
        SwapUnrezzedIce
            | CorpDerez
            | CorpRez
            | TrashCorp(_)
            | TrashArchivedCopy
            | VirusOnCorp
            | ReturnUnrezzed(_)
            | ExposeOptional
            | Expose
            | ExposeRoot
            | ExposeMany(_)
            | DerezIce
            | DerezMany(_)
            | TrashNewIce
            | TrashPassedIce
            | AddPrimarySubtypes
            | WatchRez
            | ForceRez
            | ExposeIce
            | BlockRemoteRez
            | AccessRoot
    );
    let zone = match rule {
        MoveCards {
            movement: cards::selection::batch::Movement::TrashInstalled,
            ..
        } => &g.rig[..],
        MoveCards { .. } | BottomDrawn { .. } | ShuffleFromGrip => &g.runner.hand[..],
        TrashPrefix(n) | TakeProgram(n) | OrderPrefix { count: n, .. } | Look(n) => {
            &g.runner.deck[..usize::from(n).min(g.runner.deck.len())]
        }
        TrashOne | TrashGrip(_) | TrashBeforeRun(_) | RunToll(_) | TrashToWeakenIce(_) => {
            &g.runner.hand[..]
        }
        ReserveProgram(_) | ReserveInstall { .. } | ReserveRecycle { .. } => {
            &g.runner.resolving[..]
        }
        ChallengeIce { site, .. } => g.servers.get(site).map_or(&[][..], |s| &s.ice[..]),
        SwapStolen(_) => &g.corp.scored[..],
        ReturnHostedHq { .. } | RetrieveHosted(_) => &g.hosted[..],
        AgendaOrPeek(_) => &g.corp.hand[..],
        RevealSubtype(_) | StoreGrip(_) => &g.runner.hand[..],
        HostOnResource | ReturnInstalled(_) => &g.rig[..],
        TakeHeld | ShuffleHeld(_) | PlayHeld => &g.hosted[..],
        ExpiringInstall => &g.rig[..],
        TrashConnection | TrashAsCost(_) | TrashForPrice(_) | VirusOnEmpty(_) | VirusOnGains(_) => {
            &g.rig[..]
        }
        _ if grip || board || remote => &[],
        _ if g.heap_locked() => &[],
        _ => &g.runner.discard[..],
    };
    zone.iter()
        .chain(
            grip.then(|| runner::grip_sources(g, None))
                .into_iter()
                .flatten(),
        )
        .chain(board.then(|| g.corp_targets()).into_iter().flatten())
        .chain(remote.then(|| g.remote_roots()).into_iter().flatten())
        .filter(move |p| !g.selected.contains(&p.uid))
        .filter(move |p| match rule {
            BottomDrawn { first, count } => (first..first + u64::from(count)).contains(&p.handle),
            TakeProgram(_) => p.id.card().kind == Kind::Program,
            TrashPrefix(_)
            | TrashCorp(_)
            | TrashAsCost(_)
            | ShuffleFromGrip
            | OrderPrefix { .. }
            | OfferHeapPair => true,
            OmitStartingCard | CreateEvents => false,
            ReserveProgram(host) => {
                p.id.card().kind == Kind::Program
                    && g.runner_state.reserved.contains(&(host, p.uid))
                    && runner::set_aside::installable(g, p)
            }
            ReserveInstall { host, .. } => {
                g.runner_state.reserved.contains(&(host, p.uid))
                    && runner::set_aside::installable(g, p)
            }
            ReserveRecycle { host, .. } => g.runner_state.reserved.contains(&(host, p.uid)),
            ChallengeIce { .. } => true,
            CorpDerez => p.rezzed && !g.fixed_installation(p),
            CorpRez => !p.faceup && g.waived_rez(p, RezWaiver::RezCost).is_some(),
            ReturnHostedHq { host, .. } | RetrieveHosted(host) => {
                p.host == Some(host) && p.faceup && !p.is_condition()
            }
            ReturnInstalled(host) => p.host == Some(host) && p.faceup,
            InstallProgramFree(host) => {
                p.id.card().kind == Kind::Program
                    && g.piece(host)
                        .and_then(|q| definition(q.id)?.program_host)
                        .is_some_and(|rule| (rule.accepts)(p.id))
                    && runner::eligible_free(g, p)
            }
            // Storage choices use the source's own zone and candidate filter.
            Storage(_) | Trade => false,
            StoreGrip(_) | InstallFacedown => true,
            ReturnUnrezzed(_) => !p.rezzed,
            ExposeOptional => !p.rezzed && !p.faceup,
            SwapStolen(_) => true,
            RecoverFaction => p.id.card().faction == g.runner.identity.id.card().faction,
            PlayHeld => can_offer_event(g, p),
            ExtraEvent | ReplayEvent { .. } => {
                !p.id.card().has_subtype("priority")
                    && granted_event(g, p, matches!(rule, ReplayEvent { free: true })).is_some()
            }
            TakeHeld | ShuffleHeld(_) => p.host == Some(g.runner.identity.uid) && !p.faceup,
            ExpiringInstall => g.runner_state.expiring_installs.contains(&p.uid),
            RemoveFromPair(pair) => pair.contains(&p.uid),
            Look(_) | RecoverOne | Recycle(_) | TrashOne | TrashGrip(_) | TrashBeforeRun(_)
            | RunToll(_) | TrashToWeakenIce(_) => true,
            BottomProgram => p.id.card().kind == Kind::Program,
            MoveCards { movement, .. } => movement.accepts(p.id.card().kind),
            SwapUnrezzedIce => g.unrezzed_swap_target(p, g.selected.first().copied()),
            AgendaOrPeek(_) => p.id.card().kind == Kind::Agenda,
            RevealSubtype(kind) => p.id.card().has_subtype(kind.name()),
            HostOnResource => p.faceup && p.id.card().kind == Kind::Resource,
            TrashConnection => {
                p.faceup
                    && p.id.card().kind == Kind::Resource
                    && p.id.card().has_subtype("connection")
            }
            TrashForPrice(kind) => p.faceup && p.id.card().kind == kind,
            AddPrimarySubtypes => p.id.card().kind == Kind::Ice,
            WatchRez | ForceRez => !p.rezzed && p.id.card().kind == Kind::Ice,
            AccessRoot => {
                p.id.card().kind != Kind::Ice
                    && !g.fixed_installation(p)
                    && !g.runner_state.turn_effects.no_access.contains(&p.uid)
            }
            AdvanceRemote { .. } => !p.rezzed,
            ExposeIce => g.can_expose(p) && p.id.card().kind == Kind::Ice,
            ExposeRemote => g.can_expose(p),
            BlockRemoteRez => matches!(
                g.place(p.uid),
                Some(crate::state::Place::Server(site, _)) if !run::central(&site.id)
            ),
            VirusOnGains(_) => g.runner_state.this_turn.gained_virus.contains(&p.uid),
            VirusOnCorp => true,
            VirusOnEmpty(_) => g.viruses(p) == 0,
            TrashArchivedCopy => {
                p.rezzed
                    && !g.runner_trash_blocked(p)
                    && usize::from(g.trash_grip(p)) <= g.runner.hand.len()
                    && g.run
                        .as_ref()
                        .and_then(|r| r.run_effects().archived_copies.as_ref())
                        .is_some_and(|seen| seen.contains(&p.id))
            }
            TrashNewIce => {
                p.id.card().kind == Kind::Ice
                    && g.run
                        .as_ref()
                        .is_some_and(|r| r.run_effects().rezzed_ice.contains(&p.uid))
            }
            TrashPassedIce => {
                p.id.card().kind == Kind::Ice
                    && !p.rezzed
                    && g.runner_state.this_turn.last_passed.contains(&p.uid)
            }
            DerezIce | DerezMany(_) => p.rezzed && p.id.card().kind == Kind::Ice,
            Expose | ExposeRoot => {
                g.can_expose(p) && (rule != ExposeRoot || p.id.card().kind != Kind::Ice)
            }
            PredictExposure { .. } => !p.rezzed && !p.faceup,
            ExposeMany(_) => p.id.card().side == Corp && !p.rezzed && !p.faceup,
            RecycleTrash(_) => p.id.card().has_trash_cost,
            RecycleDifferent(_) => !g.selected.iter().any(|&uid| {
                g.piece(uid)
                    .is_some_and(|q| q.id.card().title == p.id.card().title)
            }),
        })
}

fn grip_payment(rule: RunnerPile) -> Option<usize> {
    match rule {
        TrashGrip(n) | TrashBeforeRun(n) => Some(usize::from(n)),
        RunToll(n) => Some(n),
        _ => None,
    }
}

impl Game {
    /// Older Reshape prompts could name ice with no legal partner. A
    /// staged pick has not swapped anything. Keep a viable prefix, or
    /// reopen the original decision without replaying the event cost.
    pub(crate) fn bind_ice_exchange(&mut self, binding: crate::state::Binding) -> Result<()> {
        if !self
            .ordinary_prompt()
            .is_some_and(|p| p.effect == Effect::RunnerPile(SwapUnrezzedIce))
        {
            return Ok(());
        }
        if self.selected.len() > 1 {
            return Err("Invalid pending ice exchange");
        }
        if available(self, SwapUnrezzedIce).next().is_some() {
            return Ok(());
        }
        self.selected.clear();
        if available(self, SwapUnrezzedIce).next().is_none() {
            self.finish_empty_prompt(binding)?;
        }
        Ok(())
    }
}

pub(super) fn remaining(g: &Game, rule: RunnerPile) -> Option<usize> {
    let max = match rule {
        RecycleTrash(n) => {
            return Some(
                available(g, rule)
                    .take(usize::from(n).saturating_sub(g.selected.len()))
                    .count(),
            );
        }
        SwapUnrezzedIce => 2,
        RevealSubtype(_) | MoveCards { limit: None, .. } => {
            return Some(available(g, rule).count());
        }
        MoveCards { limit: Some(n), .. }
        | ReserveRecycle { keep: n, .. }
        | TrashPrefix(n)
        | OrderPrefix { count: n, .. }
        | ShuffleHeld(n)
        | StoreGrip(n)
        | ReturnHostedHq { count: n, .. }
        | RecycleDifferent(n)
        | Recycle(n)
        | TrashAsCost(n)
        | DerezMany(n)
        | TrashCorp(n)
        | ExposeMany(n) => usize::from(n),
        OfferHeapPair => 2,
        _ => grip_payment(rule)?,
    };
    let n = max.checked_sub(g.selected.len())?;
    if !matches!(rule, RecycleDifferent(_)) || n == 0 {
        return Some(available(g, rule).take(n).count());
    }
    let mut titles = Vec::with_capacity(n);
    for p in available(g, rule) {
        let title = p.id.card().title.as_str();
        if !titles.contains(&title) {
            titles.push(title);
            if titles.len() == n {
                break;
            }
        }
    }
    Some(titles.len())
}

fn optional(rule: RunnerPile) -> bool {
    matches!(
        rule,
        ReserveProgram(_)
            | ReserveInstall { .. }
            | ChallengeIce { .. }
            | RecycleTrash(_)
            | CorpRez
            | RetrieveHosted(_)
            | StoreGrip(_)
            | SwapStolen(_)
            | ExtraEvent
            | InstallFacedown
            | ExposeOptional
            | PlayHeld
            | Look(_)
            | MoveCards { .. }
            | AgendaOrPeek(_)
            | RevealSubtype(_)
            | TrashPrefix(_)
            | TakeProgram(_)
            | OfferHeapPair
            | BottomProgram
            | RecycleDifferent(_)
            | ExposeMany(_)
            | DerezMany(_)
            | TrashArchivedCopy
            | TrashToWeakenIce(_)
    )
}

/// A temporary-program instruction belongs to its own activations, even
/// when another copy grants the same text before the turn ends.
fn offered(g: &Game, source: Uid, rule: RunnerPile) -> impl Iterator<Item = &Piece> {
    available(g, rule).filter(move |p| {
        rule != ExpiringInstall || g.removal_owner(p.uid).is_none_or(|uid| uid == source)
    })
}

pub(crate) fn options(g: &Game, source: Uid, rule: RunnerPile, out: &mut Vec<Action>) {
    if rule == Trade {
        out.extend(g.trade_targets(source).map(|p| Action::Select(p.uid)));
        if g.trade(source).is_some_and(|t| t.optional) {
            out.push(Action::Answer(false));
        }
        return;
    }
    if let Storage(step) = rule {
        out.extend(g.storage_targets(source, step).map(Action::Select));
        if g.storage_choice(source, step)
            .is_some_and(|c| c.repeat.is_some())
        {
            out.push(Action::Answer(false));
        }
        return;
    }
    if rule == OmitStartingCard {
        out.extend(g.starting_cards().map(Action::Name));
        return;
    }
    if rule == CreateEvents {
        out.extend(event_choices(g).into_iter().map(Action::Name));
        return;
    }
    if let RemoveFromPair(pair) = rule {
        out.extend(pair.into_iter().map(Action::Select));
        return;
    }
    if matches!(rule, TrashPrefix(_) | OrderPrefix { .. } | TakeProgram(_)) {
        // Stack picks use stable design order. Carry the physical copy
        // separately from its title so the caller can still show position.
        let mut cards = available(g, rule).collect::<Vec<_>>();
        cards.sort_by_key(|p| p.id.name());
        out.extend(cards.into_iter().map(|p| Action::Select(p.uid)));
    } else {
        out.extend(offered(g, source, rule).map(|p| Action::Select(p.uid)));
    }
    if optional(rule) {
        out.push(Action::Answer(false));
    }
}

/// Queue the run below the grip trash. Its reactions can draw cards or
/// change the available servers, but the paid quantity is already fixed.
pub(super) fn run_after_trash(
    g: &mut Game,
    source: Uid,
    target: trace7_cards::Target,
    n: u8,
    per_access: u8,
) -> Result<()> {
    let extra = n.checked_div(per_access).ok_or("Invalid access rate")?;
    let spec = trace7_cards::Run {
        target,
        extra_access: trace7_cards::Access::EachBreach(extra),
        ..trace7_cards::Run::ANY
    };
    g.effects(Runner, source, &[Effect::StartRun(spec)])?;
    if n > 0 {
        begin(g, source, TrashBeforeRun(n))?;
    }
    Ok(())
}

pub(super) fn begin(g: &mut Game, source: Uid, rule: RunnerPile) -> Result<()> {
    if rule == Trade {
        if g.trade_targets(source).next().is_some() {
            g.ask(Runner, Runner, source, Effect::RunnerPile(rule))?;
        }
        return Ok(());
    }
    if let Storage(step) = rule {
        if g.storage_targets(source, step).next().is_some() {
            g.ask(Runner, Runner, source, Effect::RunnerPile(rule))?;
        } else if g
            .storage_choice(source, step)
            .is_some_and(|c| c.repeat.is_some())
        {
            g.selected.clear();
        }
        return Ok(());
    }
    if let Look(count) = rule {
        g.look_at_top(Runner, Runner, count.into(), true);
    }
    if rule == OmitStartingCard {
        let pool = g.pool_scope().map_err(|_| "Missing starting pool")?;
        let omitted = g.starting_cards().find(|&id| !pool.has(id));
        if let Some(print) = omitted {
            g.runner_state.omitted_start = Some(print);
            return Ok(());
        }
        return g.ask(Runner, Runner, source, Effect::RunnerPile(rule));
    }
    if rule == CreateEvents {
        if event_slots(g, source, event_choices(g).len()).ok_or("Missing event supply")? > 0 {
            return g.ask(Runner, Runner, source, Effect::RunnerPile(rule));
        }
        return Ok(());
    }
    if rule == PlayHeld {
        g.change_virus(source, 1)?;
    }
    if grip_payment(rule).is_some_and(|n| g.runner.hand.len() < n) {
        return Err("Not enough cards in the grip");
    }
    if offered(g, source, rule).next().is_some() && remaining(g, rule) != Some(0) {
        // The removal belongs to the original grant, even after a
        // change of identity. Older installs only have a live source.
        let owner = match rule {
            ExpiringInstall => g.removal_source(source).map(|s| s.print),
            _ => None,
        }
        .or_else(|| g.piece(source).map(|p| p.id))
        .ok_or("Missing selection source")?
        .card()
        .side;
        let actor = match rule {
            AgendaOrPeek(_) => Corp,
            ReturnHostedHq { .. } => g.active,
            ReturnUnrezzed(side) => side,
            ChallengeIce { .. } | CorpDerez | CorpRez => Corp,
            _ => Runner,
        };
        g.ask(actor, owner, source, Effect::RunnerPile(rule))
    } else {
        finish(g, source, rule)
    }
}

/// Commit the entire group before any derez trigger can observe it.
pub(super) fn derez(g: &mut Game, group: Vec<Uid>) -> Result<()> {
    for &uid in &group {
        g.mark_derezzed(crate::Side::Runner, uid)?;
    }
    g.queue
        .extend(group.into_iter().rev().map(Task::DerezReaction));
    Ok(())
}

fn finish(g: &mut Game, source: Uid, rule: RunnerPile) -> Result<()> {
    match rule {
        ReturnHostedHq { count, .. } => {
            if g.selected.len() != usize::from(count) {
                return Err("Missing hosted cards");
            }
            for uid in std::mem::take(&mut g.selected) {
                g.return_held(uid)?;
            }
            g.ask(Runner, Runner, source, Effect::OptionalRandomHqAccess)?;
        }
        RetrieveHosted(host) => {
            if g.stored_cards(host).next().is_none() {
                g.trash_by(Runner, host)?;
            }
        }
        ReserveInstall { host, keep } => {
            g.runner_state.cancel_install();
            return begin(g, source, ReserveRecycle { host, keep });
        }
        ReserveRecycle { host, .. } => return runner::set_aside::recycle(g, host),
        ChallengeIce { bonus, .. } => {
            g.runner_state
                .turn_effects
                .next_main_access
                .retain(|&(_, turn, _)| turn == g.serial);
            g.runner_state
                .turn_effects
                .next_main_access
                .push((source, g.serial, bonus));
        }
        StoreGrip(_) => {
            for uid in std::mem::take(&mut g.selected) {
                g.store_runner_card(source, uid)?;
            }
        }
        SwapUnrezzedIce => {
            let group = std::mem::take(&mut g.selected);
            if let [a, b] = group[..] {
                runner::swap_ice(g, crate::Side::Runner, a, b)?;
            }
        }
        MoveCards { movement, .. } => batch::commit(g, source, movement)?,
        AgendaOrPeek(count) => {
            g.inspect_prefix(Runner, Corp, count.into(), true, true);
        }
        RevealSubtype(_) => {
            let cards = std::mem::take(&mut g.selected);
            let n = i16::try_from(cards.len()).map_err(|_| "Too many revealed cards")?;
            let ids = cards
                .into_iter()
                .map(|uid| g.piece(uid).map(|p| p.id).ok_or("Missing revealed card"))
                .collect::<Result<Vec<_>>>()?;
            g.reveal_group(Runner, ids, Some(crate::Location::Hand), false);
            g.card_gain(source, Runner, n)?;
        }
        TrashPrefix(count) => {
            let group = std::mem::take(&mut g.selected);
            let remaining = g
                .runner
                .deck
                .iter()
                .take(usize::from(count))
                .filter(|p| !group.contains(&p.uid))
                .map(|p| p.uid)
                .collect();
            g.queue.push(Task::OrderAfterTrash {
                source,
                remaining,
                runner: true,
            });
            for uid in group {
                g.trash_by(Runner, uid)?;
            }
        }
        TakeProgram(count) => {
            return begin(
                g,
                source,
                OrderPrefix {
                    count,
                    bottom: true,
                },
            );
        }
        OrderPrefix { count, bottom } => {
            g.runner_state.stack.changed();
            let cards = g
                .runner
                .deck
                .get_mut(..usize::from(count))
                .ok_or("Missing inspected cards")?;
            for (i, uid) in g.selected.drain(..).enumerate() {
                let slot = cards
                    .iter()
                    .position(|p| p.uid == uid)
                    .ok_or("Missing inspected card")?;
                cards.swap(slot, i);
            }
            if bottom {
                g.reorder_deck(crate::Side::Runner)
                    .rotate_left(count as usize);
            }
        }
        ShuffleHeld(_) => {
            for uid in std::mem::take(&mut g.selected) {
                let mut p = g.take(uid)?;
                p.host = None;
                g.return_for_shuffle(p);
            }
            g.shuffle(Runner);
        }
        OfferHeapPair => {
            let offered = std::mem::take(&mut g.selected);
            if let Ok(pair) = <[Uid; 2]>::try_from(offered) {
                return g.ask(
                    Corp,
                    Runner,
                    source,
                    Effect::RunnerPile(RemoveFromPair(pair)),
                );
            }
        }
        RecycleTrash(_) => {
            // Each return was committed at selection time. Retain only the
            // batch membership for the limit and the public shuffle count.
            let count = g.selected.len();
            g.selected.clear();
            g.shuffle_batch(Runner, crate::ShuffleBatch::Discard(count));
        }
        RecycleDifferent(_) | Recycle(_) => {
            let count = g.selected.len();
            let mut titles = Vec::new();
            for uid in std::mem::take(&mut g.selected) {
                let p = g.take(uid)?;
                if matches!(rule, RecycleDifferent(_)) {
                    let title = p.id.card().title.as_str();
                    if titles.contains(&title) {
                        return Err("Choose one copy per title");
                    }
                    titles.push(title);
                }
                g.return_for_shuffle(p);
            }
            if matches!(rule, RecycleDifferent(_)) {
                g.shuffle_batch(Runner, crate::ShuffleBatch::Discard(count));
            } else {
                g.shuffle(Runner);
            }
        }
        TrashAsCost(n) => {
            let cards = std::mem::take(&mut g.selected);
            if cards.len() != usize::from(n) {
                return Err("Incomplete trash payment");
            }
            for uid in cards {
                if g.rig.iter().any(|p| p.uid == uid) {
                    g.trash_as_cost(uid)?;
                }
            }
        }
        TrashOne | TrashGrip(_) | TrashBeforeRun(_) | RunToll(_) => {
            let selected = std::mem::take(&mut g.selected);
            if grip_payment(rule).is_some_and(|required| selected.len() != required) {
                return Err("Incomplete trash payment");
            }
            let cards = selected
                .into_iter()
                .map(|uid| g.take(uid))
                .collect::<Result<Vec<_>>>()?;
            g.trash_grip_batch(cards)?;
        }
        TrashCorp(_) => {
            let targets = std::mem::take(&mut g.selected);
            g.trash_corp_group(Runner, targets, false)?;
        }
        DerezMany(_) => {
            let group = std::mem::take(&mut g.selected);
            derez(g, group)?;
        }
        ExposeMany(_) => g.queue.extend(
            std::mem::take(&mut g.selected)
                .into_iter()
                .rev()
                .map(Task::Expose),
        ),
        _ => {}
    }
    Ok(())
}

pub(super) fn resolve(g: &mut Game, source: Uid, rule: RunnerPile, action: Action) -> Result<()> {
    if rule == Trade {
        return match action {
            Action::Answer(false) if g.trade(source).is_some_and(|t| t.optional) => Ok(()),
            Action::Select(uid) => g
                .trade_terms(source, uid)
                .ok_or("Invalid trade")?
                .resolve(g),
            _ => Err("Invalid trade selection"),
        };
    }
    if let Storage(step) = rule {
        return match action {
            Action::Select(uid) => {
                g.resolve_storage(source, step, uid)?;
                if g.storage_choice(source, step)
                    .is_some_and(|c| c.repeat.is_some())
                {
                    g.selected.push(uid);
                    begin(g, source, rule)?;
                }
                Ok(())
            }
            Action::Answer(false)
                if g.storage_choice(source, step)
                    .is_some_and(|c| c.repeat.is_some()) =>
            {
                g.selected.clear();
                Ok(())
            }
            _ => Err("Invalid storage choice"),
        };
    }
    match action {
        Action::Name(id) if rule == OmitStartingCard && g.starting_cards().any(|p| p == id) => {
            g.runner_state.omitted_start = Some(id);
            Ok(())
        }
        Action::Name(id) if rule == CreateEvents && event_choices(g).contains(&id) => {
            let card = g.created_event(id)?;
            g.host_card(card, source, false)?;
            begin(g, source, rule)
        }
        Action::Answer(false) if optional(rule) => finish(g, source, rule),
        Action::Select(uid) if offered(g, source, rule).any(|p| p.uid == uid) => match rule {
            PlayHeld => {
                g.clear_viruses(source)?;
                play_event(g, uid, false)
            }
            ExtraEvent => play_event(g, uid, false),
            ReplayEvent { free } => play_event(g, uid, free),
            OmitStartingCard => Err("Expected a directive"),
            ExposeOptional => g.expose(uid),
            ReturnUnrezzed(_) => g.return_to_hand(uid).map(|_| ()),
            Storage(_) => Err("Invalid storage choice"),
            InstallFacedown => g.install_facedown(uid),
            CreateEvents => Err("Expected a new print"),
            InstallProgramFree(host) => runner::install_on_source(g, host, uid),
            CorpDerez => g.derez(uid),
            CorpRez => {
                let offer = g
                    .piece(uid)
                    .and_then(|p| g.waived_rez(p, RezWaiver::RezCost))
                    .ok_or("Cannot rez")?;
                g.begin_rez(uid, offer.cost)
            }
            ReturnInstalled(_) => g.return_to_hand(uid).map(|_| ()),
            RetrieveHosted(_) => {
                g.return_held(uid)?;
                finish(g, source, rule)
            }
            TakeHeld => g.collect_hidden(source, uid, Runner),
            ExpiringInstall => {
                if let Some(card) = g.leave_play(uid)? {
                    g.runner.removed.push(card);
                }
                begin(g, source, rule)
            }
            RemoveFromPair(pair) => {
                let other = pair
                    .into_iter()
                    .find(|&id| id != uid)
                    .ok_or("Missing offered copy")?;
                let removed = g.take(uid)?;
                g.runner.removed.push(removed);
                let mut recovered = g.take(other)?;
                recovered.faceup = false;
                g.rotate(&mut recovered);
                g.runner.hand.push(recovered);
                Ok(())
            }
            ReserveProgram(host) => runner::set_aside::take_install(g, host, uid, None),
            ReserveInstall { host, keep } => {
                runner::set_aside::take_install(g, host, uid, Some(keep))
            }
            ChallengeIce { .. } => g.trash_installed(Some(Corp), uid),
            PredictExposure { kind, reward } => {
                let follow = if g.piece(uid).is_some_and(|p| p.id.card().kind == kind) {
                    crate::runner::Exposure::Reward(source, reward)
                } else {
                    crate::runner::Exposure::None
                };
                g.attempt_exposure(uid, follow)
            }
            ExposeIce | Expose | ExposeRoot => g.expose(uid),
            // This selection covers installed non-ice, including hosted cards.
            AccessRoot => run::access_installed(g, uid),
            AdvanceRemote { limit, reward } => g.ask(
                Runner,
                Runner,
                source,
                Effect::AdvanceForCredits {
                    target: uid,
                    limit,
                    reward,
                },
            ),
            ExposeRemote => g.attempt_exposure(uid, crate::runner::Exposure::Trigger(source)),
            BlockRemoteRez => {
                g.runner_state.turn_effects.no_rez.push(uid);
                Ok(())
            }
            WatchRez => {
                g.runner_state
                    .turn_effects
                    .rez_observers
                    .push((source, uid));
                Ok(())
            }
            ForceRez => {
                if let Some(cost) = g.piece(uid).and_then(|p| g.discounted_rez_cost(p, 0)) {
                    g.ask(Corp, Corp, uid, Effect::RezOrTrash(cost))
                } else {
                    g.trash_installed(Some(Corp), uid)
                }
            }
            AgendaOrPeek(_) => {
                let id = g.piece(uid).ok_or("Missing revealed agenda")?.id;
                g.reveal_by_corp(id);
                g.effects(Runner, source, &[Effect::GainClicks(1), Effect::Draw(1)])
            }
            HostOnResource => {
                let card = g.take(source)?;
                g.attach_condition(card, uid)
            }
            TrashConnection => g.trash_as_cost(uid),
            TrashForPrice(_) => {
                g.capture_play_payment(source, uid)?;
                g.trash_as_cost(uid)
            }
            AddPrimarySubtypes => {
                if !g.runner_state.turn_effects.primary_types.contains(&uid) {
                    g.runner_state.turn_effects.primary_types.push(uid);
                }
                Ok(())
            }
            VirusOnCorp => g.change_virus(uid, 1),
            VirusOnEmpty(n) | VirusOnGains(n) => g.change_virus(uid, n),
            TrashNewIce | TrashPassedIce | TrashArchivedCopy => {
                g.trash_installed(Some(Runner), uid)
            }
            DerezIce => g.derez_by(crate::Side::Runner, uid),
            TrashToWeakenIce(strength) => {
                let serial = g.serial;
                let run = g.run.as_mut().ok_or("Missing run")?;
                let ice = run.ice.ok_or("Missing encountered ice")?;
                run.strengthen(ice, -strength);
                g.piece_mut(source).ok_or("Missing source")?.used = Some(serial);
                g.trash_as_cost(uid)
            }
            TrashOne => {
                g.selected.push(uid);
                finish(g, source, rule)
            }
            TakeProgram(count) => {
                let p = g.take(uid)?;
                g.give_to_hand(p, crate::Location::Deck);
                begin(
                    g,
                    source,
                    OrderPrefix {
                        count: count - 1,
                        bottom: true,
                    },
                )
            }
            ShuffleFromGrip => {
                // Preserve the private hand movement and the input order of
                // the seeded shuffle. The card enters on top of the stack.
                g.place_hand_on_deck(uid)?;
                g.shuffle(Runner);
                Ok(())
            }
            BottomDrawn { .. } => {
                if g.hand_to_deck(uid, true)? {
                    g.ordered_placement(Runner, Runner, true, None);
                }
                Ok(())
            }
            SwapStolen(agenda) => {
                if g.runner.scored.iter().any(|p| p.uid == agenda) {
                    g.swap_scores(uid, agenda)?;
                }
                Ok(())
            }
            RecoverFaction | RecoverOne => {
                let p = g.take(uid)?;
                g.give_to_hand(p, crate::Location::Discard);
                Ok(())
            }
            RecycleTrash(_) => {
                let p = g.take(uid)?;
                g.return_for_shuffle(p);
                g.selected.push(uid);
                begin(g, source, rule)
            }
            BottomProgram => g.place_discard_on_deck(Runner, uid, true),
            Look(_) => {
                let p = g.take(uid)?;
                g.place_in_deck(p, true);
                g.ordered_placement(Runner, Runner, true, None);
                Ok(())
            }
            _ => {
                g.selected.push(uid);
                begin(g, source, rule)
            }
        },
        _ => Err("Invalid selection"),
    }
}

/// Move exactly the public copy that was offered, linking both facts to the
/// same reveal even when the Runner had to answer a prompt first.
pub(crate) fn reveal_to_grip(g: &mut Game, uid: Uid) -> Result<crate::PrintId> {
    if g.runner.deck.first().map(|p| p.uid) != Some(uid) {
        return Err("The top of the stack changed");
    }
    let p = g.take(uid)?;
    let id = p.id;
    let reveal = g.reveal_one(Runner, id, Some(crate::Location::Deck));
    g.give_revealed_to_hand(p, crate::Location::Deck, reveal);
    Ok(id)
}
