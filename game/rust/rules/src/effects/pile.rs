//! A grouped pick records physical copies. Commit the entire group before
//! notifying trash observers. Exposures are separate, ordered events.
use super::*;
use cards::selection::RunnerPile::{self, *};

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
    let price = if free { 0 } else { runner::cost(g, p) };
    (g.can_play_with_clicks(p.id, clicks)
        && price <= crate::pay::event(g, p.id).saturating_add(runner::discount::funding(g, p)))
    .then_some((clicks, price))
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
    let mut card = g.take(uid)?;
    card.host = None;
    if free {
        return g.play_with_costs(card, None, true, from);
    }
    runner::discount::offer(
        g,
        card,
        runner::discount::Destination::Event { basic: false, from },
    )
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
            | PredictExposure { .. }
            | ExposeMany(_)
            | DerezIce
            | DerezMany(_)
            | TrashNewIce
            | TrashPassedIce
            | AddPrimarySubtypes
            | WatchRez
            | ForceRez
            | ExposeIce
            | ExposeRemote
            | BlockRemoteRez
            | AdvanceRemote { .. }
            | AccessRoot
    );
    let zone = match rule {
        TrashEquipmentForDraw { .. }
        | TrashHardwareToStore(_)
        | ExtraEvent
        | BottomDrawn { .. }
        | BottomAndDraw
        | ShuffleFromGrip
        | TrashCopies(_) => &g.runner.hand[..],
        TrashPrefix(n) | TakeProgram(n) | OrderPrefix { count: n, .. } | Look(n) => {
            &g.runner.deck[..usize::from(n).min(g.runner.deck.len())]
        }
        TrashOne
        | TrashGrip(_)
        | TrashBeforeRun(_)
        | RunToll(_)
        | TrashPrograms { .. }
        | TrashToWeakenIce(_) => &g.runner.hand[..],
        ReserveProgram(_) | ReserveInstall { .. } | ReserveRecycle { .. } => {
            &g.runner.resolving[..]
        }
        ChallengeIce { site, .. } => g.servers.get(site).map_or(&[][..], |s| &s.ice[..]),
        CounterForfeit(_) => &g.corp.scored[..],
        ForfeitForPoints(_) | Forfeit => &g.runner.scored[..],
        SwapStolen(_) => &g.corp.scored[..],
        ReturnHostedHq { .. } | RetrieveHosted(_) | AdvanceProject(_) => &g.hosted[..],
        ScrapEquipment => &g.runner.hand[..],
        AgendaOrPeek(_) => &g.corp.hand[..],
        RevealSubtype(_) | InstallProgramFree(_) => &g.runner.hand[..],
        HostOnResource | ReturnInstalled(_) => &g.rig[..],
        HostFromStack => &g.runner.deck[..],
        HostEquipment | HostPrograms | StoreFacedown(_) | StartProject | StoreNonProgram
        | InstallFacedown | TrashToInstall => &g.runner.hand[..],
        TakeHeld | ShuffleHeld(_) | PlayHeld => &g.hosted[..],
        ExpiringInstall => &g.rig[..],
        TrashOtherForAccess(_)
        | TrashConnection
        | TrashAsCost(_)
        | TrashForPrice(_)
        | TrashForDraw { .. }
        | VirusOnEmpty(_)
        | VirusOnGains(_) => &g.rig[..],
        _ if board => &[],
        _ if g.heap_locked() => &[],
        _ => &g.runner.discard[..],
    };
    zone.iter()
        .chain(board.then(|| g.corp_targets()).into_iter().flatten())
        .filter(move |p| !g.selected.contains(&p.uid))
        .filter(move |p| match rule {
            BottomDrawn { first, count } => (first..first + u64::from(count)).contains(&p.handle),
            TakeProgram(_) => p.id.card().kind == Kind::Program,
            TrashPrefix(_)
            | TrashCorp(_)
            | BottomAndDraw
            | TrashAsCost(_)
            | ShuffleFromGrip
            | TrashCopies(_)
            | OrderPrefix { .. }
            | OfferHeapPair => true,
            OmitStartingCard | CreateEvents => false,
            AdvanceProject(host) => p.host == Some(host) && p.power > 0,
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
            CounterForfeit(_) | ForfeitForPoints(_) => p.forfeitable(),
            CorpDerez => {
                p.rezzed
                    && !definition(p.id)
                        .is_some_and(|d| d.modifiers.contains(&cards::Modifier::FixedInstallation))
            }
            CorpRez => !p.faceup && g.discounted_rez_cost(p, i16::MAX).is_some(),
            ReturnHostedHq { host, .. } | RetrieveHosted(host) | ReturnInstalled(host) => {
                p.host == Some(host) && p.faceup
            }
            InstallProgramFree(host) => {
                p.id.card().kind == Kind::Program
                    && g.piece(host)
                        .and_then(|q| definition(q.id)?.program_host)
                        .is_some_and(|rule| (rule.accepts)(p.id))
                    && runner::eligible_free(g, p)
            }
            HostFromStack => {
                (p.id.card().has_subtype("virus") || p.id.card().has_subtype("weapon"))
                    && !g
                        .selected
                        .iter()
                        .any(|uid| g.piece(*uid).is_some_and(|q| q.id == p.id))
            }
            StoreNonProgram => matches!(p.id.card().kind, Kind::Resource | Kind::Hardware),
            HostPrograms => p.id.card().kind == Kind::Program,
            HostEquipment | StartProject => {
                matches!(p.id.card().kind, Kind::Hardware | Kind::Program)
            }
            StoreFacedown(_) | InstallFacedown | TrashToInstall => true,
            ReturnUnrezzed(_) => !p.rezzed,
            ExposeOptional => !p.rezzed && !p.faceup,
            SwapStolen(_) => true,
            RecoverFaction => p.id.card().faction == g.runner.identity.id.card().faction,
            TrashEquipmentForDraw { .. } => {
                matches!(p.id.card().kind, Kind::Hardware | Kind::Program)
            }
            TrashOtherForAccess(_) => g.prompt.is_none_or(|q| p.uid != q.source),
            TrashHardwareToStore(_) => p.id.card().kind == Kind::Hardware,
            PlayHeld => can_offer_event(g, p),
            ExtraEvent | ReplayEvent { .. } => {
                !p.id.card().has_subtype("priority")
                    && granted_event(g, p, matches!(rule, ReplayEvent { free: true })).is_some()
            }
            TakeHeld | ShuffleHeld(_) => p.host == Some(g.runner.identity.uid) && !p.faceup,
            ExpiringInstall => g.runner_state.expiring_installs.contains(&p.uid),
            RemoveFromPair(pair) => pair.contains(&p.uid),
            Look(_) | RecoverOne | Recycle(_) | Forfeit | TrashOne | TrashGrip(_)
            | TrashBeforeRun(_) | RunToll(_) | TrashToWeakenIce(_) => true,
            BottomProgram | TrashPrograms { .. } => p.id.card().kind == Kind::Program,
            TrashForDraw { .. } => true,
            SwapUnrezzedIce => !p.rezzed && p.id.card().kind == Kind::Ice,
            ScrapEquipment => matches!(p.id.card().kind, Kind::Hardware | Kind::Program),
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
                    && !p.fixed_installation()
                    && !g.runner_state.no_access.contains(&p.uid)
            }
            AdvanceRemote { .. } => {
                !p.rezzed
                    && g.servers
                        .iter()
                        .any(|s| !run::central(&s.id) && s.root.iter().any(|q| q.uid == p.uid))
            }
            ExposeIce => g.can_expose(p) && p.id.card().kind == Kind::Ice,
            ExposeRemote => {
                g.can_expose(p)
                    && g.servers
                        .iter()
                        .any(|s| !run::central(&s.id) && s.root.iter().any(|q| q.uid == p.uid))
            }
            BlockRemoteRez => g.servers.iter().any(|s| {
                !run::central(&s.id) && s.root.iter().chain(&s.ice).any(|q| q.uid == p.uid)
            }),
            VirusOnGains(_) => g.runner_state.gained_virus.contains(&p.uid),
            VirusOnCorp => true,
            VirusOnEmpty(_) => g.viruses(p) == 0,
            TrashArchivedCopy => {
                p.rezzed
                    && !g.runner_trash_blocked(p)
                    && usize::from(g.trash_grip(p)) <= g.runner.hand.len()
                    && g.run
                        .as_ref()
                        .and_then(|r| r.archived_copies.as_ref())
                        .is_some_and(|seen| seen.contains(&p.id))
            }
            TrashNewIce => {
                p.id.card().kind == Kind::Ice
                    && g.run
                        .as_ref()
                        .is_some_and(|r| r.rezzed_ice.contains(&p.uid))
            }
            TrashPassedIce => {
                p.id.card().kind == Kind::Ice
                    && !p.rezzed
                    && g.runner_state.last_passed.contains(&p.uid)
            }
            DerezIce | DerezMany(_) => p.rezzed && p.id.card().kind == Kind::Ice,
            Expose | ExposeRoot => {
                g.can_expose(p) && (rule != ExposeRoot || p.id.card().kind != Kind::Ice)
            }
            PredictExposure { .. } => {
                !p.rezzed
                    && !p.faceup
                    && g.servers
                        .iter()
                        .any(|s| !run::central(&s.id) && s.root.iter().any(|q| q.uid == p.uid))
            }
            ExposeMany(_) => p.id.card().side == Corp && !p.rezzed && !p.faceup,
            RecycleTrash(_) => p.id.card().text.lines().any(|line| {
                line.split_once(':')
                    .is_some_and(|(cost, _)| cost.contains("[trash]"))
            }),
            RecycleDifferent(_) => !g.selected.iter().any(|&uid| {
                g.piece(uid)
                    .is_some_and(|q| q.id.card().title == p.id.card().title)
            }),
        })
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
        ScrapEquipment | RevealSubtype(_) => return Some(available(g, rule).count()),
        HostPrograms => {
            return Some(
                g.runner
                    .hand
                    .iter()
                    .filter(|p| p.id.card().kind == Kind::Program)
                    .count(),
            );
        }
        BottomAndDraw | TrashCopies(_) => {
            return Some(g.runner.hand.len().saturating_sub(g.selected.len()));
        }
        ReserveRecycle { keep, .. } => keep,
        TrashPrefix(count) | OrderPrefix { count, .. } => count,
        ShuffleHeld(n) | StoreFacedown(n) => n,
        ReturnHostedHq { count, .. } => count,
        HostFromStack | OfferHeapPair => 2,
        RecycleDifferent(n)
        | Recycle(n)
        | TrashAsCost(n)
        | TrashForDraw { limit: n, .. }
        | DerezMany(n)
        | TrashCorp(n)
        | ExposeMany(n)
        | TrashGrip(n)
        | TrashBeforeRun(n)
        | RunToll(n)
        | TrashPrograms { limit: n, .. } => n,
        _ => return None,
    };
    let n = usize::from(max).checked_sub(g.selected.len())?;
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
        TrashEquipmentForDraw { .. }
            | TrashOtherForAccess(_)
            | ReserveProgram(_)
            | ReserveInstall { .. }
            | ChallengeIce { .. }
            | RecycleTrash(_)
            | CounterForfeit(_)
            | CorpRez
            | RetrieveHosted(_)
            | HostFromStack
            | HostPrograms
            | StoreFacedown(_)
            | SwapStolen(_)
            | TrashHardwareToStore(_)
            | ExtraEvent
            | InstallFacedown
            | ExposeOptional
            | PlayHeld
            | Look(_)
            | BottomAndDraw
            | TrashCopies(_)
            | ScrapEquipment
            | AgendaOrPeek(_)
            | RevealSubtype(_)
            | TrashPrefix(_)
            | TakeProgram(_)
            | OfferHeapPair
            | BottomProgram
            | RecycleDifferent(_)
            | TrashPrograms { .. }
            | ExposeMany(_)
            | DerezMany(_)
            | TrashArchivedCopy
            | TrashForDraw { .. }
            | TrashToWeakenIce(_)
    )
}

pub(super) fn options(g: &Game, rule: RunnerPile, out: &mut Vec<Action>) {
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
        out.extend(available(g, rule).map(|p| Action::Select(p.uid)));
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
        extra_access: trace7_cards::Access::Extra(extra),
        ..trace7_cards::Run::ANY
    };
    g.effects(Runner, source, &[Effect::StartRun(spec)])?;
    if n > 0 {
        begin(g, source, TrashBeforeRun(n))?;
    }
    Ok(())
}

pub(super) fn begin(g: &mut Game, source: Uid, rule: RunnerPile) -> Result<()> {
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
        let supply = definition(g.runner.identity.id)
            .and_then(|d| d.event_supply)
            .ok_or("Missing event supply")?;
        if g.hosted.iter().filter(|p| p.host == Some(source)).count() < usize::from(supply.count)
            && !event_choices(g).is_empty()
        {
            return g.ask(Runner, Runner, source, Effect::RunnerPile(rule));
        }
        return Ok(());
    }
    if matches!(rule, TrashOtherForAccess(_)) && !g.rig.iter().any(|p| p.uid != source) {
        return Ok(());
    }
    if rule == PlayHeld {
        g.change_virus(source, 1)?;
    }
    if let TrashGrip(n) | TrashBeforeRun(n) | RunToll(n) = rule
        && g.runner.hand.len() < usize::from(n)
    {
        return Err("Not enough cards in the grip");
    }
    // Ordering has no decision once only one physical card remains.
    // finish() already appends that copy after the selected prefix.
    if matches!(rule, OrderPrefix { .. }) && remaining(g, rule) == Some(1) {
        let last = available(g, rule).next().map(|p| p.id);
        if g.automation().smart(Runner)
            && let Some(id) = last
        {
            g.record_reminder(crate::Occurrence::ForcedChoice {
                side: Runner,
                id,
                prompt: crate::ForcedPrompt::OrderHand,
            });
        }
        return finish(g, source, rule);
    }
    if available(g, rule).next().is_some() && remaining(g, rule) != Some(0) {
        let owner = g
            .piece(source)
            .ok_or("Missing selection source")?
            .id
            .card()
            .side;
        let actor = match rule {
            AgendaOrPeek(_) => Corp,
            ReturnHostedHq { .. } => g.active,
            ReturnUnrezzed(side) => side,
            ChallengeIce { .. } | CounterForfeit(_) | CorpDerez | CorpRez => Corp,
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
                let mut card = g.take(uid)?;
                card.host = None;
                card.faceup = false;
                card.runner_seen = false;
                g.rotate(&mut card);
                g.corp.hand.push(card);
            }
            g.ask(Runner, Runner, source, Effect::OptionalRandomHqAccess)?;
        }
        HostFromStack => {
            for uid in std::mem::take(&mut g.selected) {
                let card = g.take(uid)?;
                g.host_card(card, source, true)?;
            }
            g.shuffle(Runner);
        }
        RetrieveHosted(host) => {
            if !g.hosted.iter().any(|p| p.host == Some(host)) {
                g.trash_by(Runner, host)?;
            }
        }
        ReserveInstall { host, keep } => {
            g.runner_state.install_discount = 0;
            return begin(g, source, ReserveRecycle { host, keep });
        }
        ReserveRecycle { host, .. } => return runner::set_aside::recycle(g, host),
        ChallengeIce { bonus, .. } => {
            g.runner_state
                .next_main_access
                .retain(|&(_, turn, _)| turn == g.serial);
            g.runner_state
                .next_main_access
                .push((source, g.serial, bonus));
        }
        CounterForfeit(points) => {
            if g.rig.iter().any(|p| p.uid == source) {
                let mut card = g.detach(source)?;
                card.score_value = Some(points);
                g.add_to_score_area(card, Runner, false)?;
            }
        }
        HostPrograms => g.selected.clear(),
        StoreFacedown(_) => {
            for uid in std::mem::take(&mut g.selected) {
                g.host_hidden(source, uid)?;
            }
        }
        SwapUnrezzedIce => {
            let group = std::mem::take(&mut g.selected);
            if let [a, b] = group[..] {
                runner::exchange(g, a, b)?;
            }
        }
        ScrapEquipment => {
            let group = std::mem::take(&mut g.selected);
            let amount = group
                .iter()
                .filter_map(|&uid| g.piece(uid)?.id.card().cost)
                .try_fold(0i16, i16::checked_add)
                .ok_or("Install discount overflow")?;
            let search = cards::selection::StackChoice::Equipment(amount);
            g.effects(
                Runner,
                source,
                &[Effect::Runner(cards::RunnerEffect::SearchStack(search))],
            )?;
            for uid in group {
                g.trash_by(Runner, uid)?;
            }
        }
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
                g.runner.deck.rotate_left(count as usize);
            }
        }
        ShuffleHeld(_) => {
            for uid in std::mem::take(&mut g.selected) {
                let mut p = g.take(uid)?;
                p.host = None;
                g.runner.deck.insert(0, p);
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
        RecycleTrash(_) | RecycleDifferent(_) | Recycle(_) => {
            let count = g.selected.len();
            let mut titles = Vec::new();
            for uid in std::mem::take(&mut g.selected) {
                let mut p = g.take(uid)?;
                if matches!(rule, RecycleDifferent(_)) {
                    let title = p.id.card().title.as_str();
                    if titles.contains(&title) {
                        return Err("Choose one copy per title");
                    }
                    titles.push(title);
                }
                p.faceup = false;
                g.rotate(&mut p);
                g.runner.deck.insert(0, p);
            }
            if matches!(rule, RecycleDifferent(_) | RecycleTrash(_)) {
                g.shuffle_batch(Runner, crate::ShuffleBatch::Discard(count));
            } else {
                g.shuffle(Runner);
            }
        }
        BottomAndDraw => {
            let cards = std::mem::take(&mut g.selected);
            let draws = cards.len();
            for uid in cards {
                let mut p = g.take(uid)?;
                if p.created {
                    g.runner.removed.push(p);
                } else {
                    p.faceup = false;
                    g.rotate(&mut p);
                    g.runner.deck.push(p);
                }
            }
            if draws > 0 {
                g.draw(Runner, draws)?;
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
        TrashCopies(multiplier) => {
            let selected = std::mem::take(&mut g.selected);
            let mut group = Vec::with_capacity(selected.len());
            for uid in selected {
                group.push(g.take(uid)?);
            }
            let copies = group
                .iter()
                .filter(|p| g.rig.iter().any(|q| q.faceup && p.id == q.id))
                .count();
            let n = u8::try_from(copies * multiplier as usize).map_err(|_| "Draw limit")?;
            if n > 0 {
                g.effects(Runner, source, &[Effect::Draw(n)])?;
            }
            if !group.is_empty() {
                g.trash_hand_batch(Runner, group)?;
            }
        }
        TrashOne | TrashGrip(_) | TrashBeforeRun(_) | RunToll(_) | TrashPrograms { .. } => {
            let selected = std::mem::take(&mut g.selected);
            if let TrashGrip(required) | TrashBeforeRun(required) | RunToll(required) = rule
                && selected.len() != usize::from(required)
            {
                return Err("Incomplete trash payment");
            }
            if let TrashPrograms {
                base, per_program, ..
            } = rule
            {
                // One gain after all trash reactions, including the optional zero-card choice.
                let amount = base + per_program * selected.len() as i16;
                if amount > 0 {
                    g.effects(Runner, source, &[Effect::Gain(amount)])?;
                }
            }
            let start = g.runner.discard.len();
            for uid in selected {
                let mut p = g.take(uid)?;
                p.faceup = true;
                g.runner.discard.push(p);
            }
            g.heap_batch(start, crate::Location::Hand, Runner)?;
        }
        TrashForDraw { double_for, .. } => {
            // Snapshot subtypes before the first card (or its host) moves.
            let chosen: Vec<_> = std::mem::take(&mut g.selected)
                .into_iter()
                .map(|uid| {
                    let bonus = g
                        .piece(uid)
                        .is_some_and(|p| p.faceup && p.id.card().has_subtype(double_for.subtype()));
                    (uid, bonus)
                })
                .collect();
            g.queue.push(Task::DrawForMoved(chosen.clone()));
            for (uid, _) in chosen {
                if g.rig.iter().any(|p| p.uid == uid) {
                    g.trash_by(Runner, uid)?;
                }
            }
        }
        TrashCorp(_) => {
            for uid in std::mem::take(&mut g.selected) {
                if g.installed().any(|p| p.uid == uid) {
                    g.trash_by(Runner, uid)?;
                }
            }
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
    match action {
        Action::Name(id) if rule == OmitStartingCard && g.starting_cards().any(|p| p == id) => {
            g.runner_state.omitted_start = Some(id);
            Ok(())
        }
        Action::Name(id) if rule == CreateEvents && event_choices(g).contains(&id) => {
            let uid = g.create_event(id)?;
            g.host_hidden(source, uid)?;
            begin(g, source, rule)
        }
        Action::Answer(false) if optional(rule) => finish(g, source, rule),
        Action::Select(uid) if available(g, rule).any(|p| p.uid == uid) => match rule {
            PlayHeld => {
                g.clear_viruses(source)?;
                play_event(g, uid, false)
            }
            ExtraEvent => play_event(g, uid, false),
            ReplayEvent { free } => play_event(g, uid, free),
            OmitStartingCard => Err("Expected a directive"),
            ExposeOptional => g.expose(uid),
            ReturnUnrezzed(_) => g.return_to_hand(uid).map(|_| ()),
            TrashToInstall => {
                g.effects(
                    Runner,
                    source,
                    &[
                        Effect::TrashSourceAsCost,
                        Effect::Runner(trace7_cards::RunnerEffect::InstallProgramFromHeap),
                    ],
                )?;
                g.trash_as_cost(uid)
            }
            HostPrograms => {
                let card = g.take(uid)?;
                g.host_card(card, source, true)?;
                g.selected.push(uid);
                begin(g, source, rule)
            }
            HostEquipment | StoreNonProgram | StartProject => {
                let card = g.take(uid)?;
                let cost = card.id.card().cost.unwrap_or(0);
                g.host_card(card, source, true)?;
                if rule == StartProject {
                    if cost > 0 {
                        g.add_power(uid, cost)?
                    } else {
                        runner::holding::complete_project(g, uid)?
                    }
                }
                Ok(())
            }
            AdvanceProject(_) => {
                g.spend_power(uid, 1)?;
                if g.piece(uid).is_some_and(|p| p.power == 0) {
                    runner::holding::complete_project(g, uid)?;
                }
                Ok(())
            }
            InstallFacedown => g.install_facedown(uid),
            CreateEvents => Err("Expected a new print"),
            InstallProgramFree(host) => runner::install_on_source(g, host, uid),
            CorpDerez => g.derez(uid),
            CorpRez => g.rez(uid, 0),
            ReturnInstalled(_) => {
                if let Some(mut card) = g.leave_play(uid)? {
                    card.host = None;
                    card.faceup = false;
                    g.rotate(&mut card);
                    g.runner.hand.push(card);
                }
                Ok(())
            }
            RetrieveHosted(_) => {
                let mut card = g.take(uid)?;
                card.host = None;
                card.faceup = false;
                g.rotate(&mut card);
                g.runner.hand.push(card);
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
            ChallengeIce { .. } => g.trash_by(Corp, uid),
            ForfeitForPoints(points) => {
                g.effects(
                    Runner,
                    source,
                    &[Effect::RunnerPile(CounterForfeit(points))],
                )?;
                g.forfeit(uid)
            }
            CounterForfeit(_) => {
                g.effects(Runner, source, &[Effect::RemoveFromRig])?;
                g.forfeit(uid)
            }
            Forfeit => {
                g.effects(Runner, source, &[Effect::BadPublicity(1)])?;
                g.forfeit(uid)
            }
            PredictExposure { kind, reward } => {
                let follow = if g.piece(uid).is_some_and(|p| p.id.card().kind == kind) {
                    crate::runner::Exposure::Reward(source, reward)
                } else {
                    crate::runner::Exposure::None
                };
                g.attempt_exposure(uid, follow)
            }
            ExposeIce | Expose | ExposeRoot => g.expose(uid),
            AccessRoot => run::access_root(g, uid),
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
                g.runner_state.no_rez.push(uid);
                Ok(())
            }
            WatchRez => {
                g.runner_state.rez_observers.push((source, uid));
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
                g.host_card(card, uid, true)
            }
            TrashConnection => g.trash_as_cost(uid),
            TrashForPrice(_) => {
                let price = g
                    .piece(uid)
                    .ok_or("Missing trash cost")?
                    .id
                    .card()
                    .cost
                    .unwrap_or(0);
                g.runner_state.scrap.push((source, price));
                g.trash_as_cost(uid)
            }
            AddPrimarySubtypes => {
                if !g.runner_state.primary_types.contains(&uid) {
                    g.runner_state.primary_types.push(uid);
                }
                Ok(())
            }
            VirusOnCorp => g.change_virus(uid, 1),
            VirusOnEmpty(n) | VirusOnGains(n) => g.change_virus(uid, n),
            TrashNewIce | TrashPassedIce | TrashArchivedCopy => g.trash_by(Runner, uid),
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
                let mut p = g.take(uid)?;
                p.faceup = false;
                g.rotate(&mut p);
                g.runner.hand.push(p);
                begin(
                    g,
                    source,
                    OrderPrefix {
                        count: count - 1,
                        bottom: true,
                    },
                )
            }
            BottomDrawn { .. } | ShuffleFromGrip => {
                g.hand_to_deck(uid, true)?;
                if rule == ShuffleFromGrip {
                    g.shuffle(Runner);
                } else {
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
            TrashOtherForAccess(n) => {
                if uid == source {
                    return Err("Choose another installed card");
                }
                g.effects(
                    Runner,
                    source,
                    &[Effect::Runner(cards::RunnerEffect::ExtraAccess(n))],
                )?;
                g.trash_as_cost(uid)
            }
            TrashEquipmentForDraw { cards, credits } => {
                g.effects(
                    Runner,
                    source,
                    &[Effect::Draw(cards), Effect::Gain(credits)],
                )?;
                g.trash_grip_cost(&[uid])
            }
            TrashHardwareToStore(n) => {
                g.effects(Runner, source, &[Effect::Load(n)])?;
                g.trash_by(Runner, uid)
            }
            RecoverFaction | RecoverOne => {
                let p = g.take(uid)?;
                g.give_to_hand(p, crate::Location::Discard);
                Ok(())
            }
            Look(_) | BottomProgram => {
                let mut p = g.take(uid)?;
                let public = if rule == BottomProgram {
                    g.record_occurrence(crate::Occurrence::DiscardToDeck(Runner));
                    Some(p.id)
                } else {
                    None
                };
                p.faceup = false;
                g.rotate(&mut p);
                g.runner.deck.push(p);
                g.ordered_placement(Runner, Runner, true, public);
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

pub(super) fn reveal_top(g: &mut Game, uid: Uid) -> Result<crate::PrintId> {
    let p = g.take(uid)?;
    let id = p.id;
    let reveal = g.reveal_one(Runner, id, Some(crate::Location::Deck));
    g.give_revealed_to_hand(p, crate::Location::Deck, reveal);
    Ok(id)
}

pub(super) fn reveal_run(g: &mut Game, source: Uid) -> Result<()> {
    let mut spec = cards::Run::ANY;
    if let Some(uid) = g.runner.deck.first().map(|p| p.uid) {
        spec.credits = reveal_top(g, uid)?.card().cost.unwrap_or(0);
        g.add_hosted_credits(source, spec.credits)?;
    }
    runner::choose_run(g, source, spec)
}
