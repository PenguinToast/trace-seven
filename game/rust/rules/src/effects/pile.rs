//! A grouped pick records physical copies. Commit the entire group before
//! notifying trash observers. Exposures are separate, ordered events.
use super::*;
use cards::selection::RunnerPile::{self, *};

pub(crate) fn predictions(g: &Game) -> &'static [Kind] {
    use Kind::*;
    const TYPES: [Kind; 10] = [
        Asset, Ice, Operation, Upgrade, Agenda, Event, Program, Hardware, Resource, Identity,
    ];
    if g.pool_version < 6 {
        &TYPES[..5]
    } else {
        &TYPES
    }
}

pub(crate) fn stack_predictions(g: &Game) -> &'static [Kind] {
    use Kind::*;
    if g.pool_version < 6 {
        &[Event, Program, Resource, Hardware]
    } else {
        &[
            Event, Hardware, Program, Resource, Agenda, Asset, Ice, Operation, Upgrade, Identity,
        ]
    }
}

pub(crate) fn event_choices(g: &Game) -> Vec<PrintId> {
    let identity = &g.runner.identity;
    let Some(terms) = definition(identity.id).and_then(|d| d.event_supply) else {
        return Vec::new();
    };
    let Ok(pool) = trace7_catalog::Scope::solo(g.pool_version, &g.formats[0], &g.formats[1]) else {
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
    (g.can_play_with_clicks(p.id, clicks) && price <= crate::pay::event(g, p.id))
        .then_some((clicks, price))
}

fn play_event(g: &mut Game, uid: Uid, free: bool) -> Result<()> {
    let (clicks, price) = g
        .piece(uid)
        .and_then(|p| granted_event(g, p, free))
        .ok_or("Cannot play event")?;
    g.start_source(uid, crate::Cause::Play);
    if clicks > 0 {
        g.spend(Runner, clicks)?;
    }
    let mut card = g.take(uid)?;
    card.host = None;
    crate::pay::event_pay(g, card.id, price)?;
    g.play_with_costs(card, None, free)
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
        VirusOnCorp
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
            | ExposeRemote
            | BlockRemoteRez
            | AdvanceRemote { .. }
            | AccessRoot
    );
    let zone = match rule {
        TrashHardwareToStore(_)
        | ExtraEvent
        | BottomDrawn { .. }
        | BottomAndDraw
        | ShuffleFromGrip
        | TrashCopies(_) => &g.runner.hand[..],
        TakeProgram(n) | OrderPrefix { count: n, .. } | Look(n) => {
            &g.runner.deck[..usize::from(n).min(g.runner.deck.len())]
        }
        TrashOne | TrashGrip(_) | RunToll(_) | TrashPrograms { .. } | TrashToWeakenIce(_) => {
            &g.runner.hand[..]
        }
        Forfeit => &g.runner.scored[..],
        SwapStolen(_) => &g.corp.scored[..],
        AdvanceProject(_) => &g.hosted[..],
        StoreFacedown(_) | StartProject | StoreNonProgram | InstallFacedown | TrashToInstall => {
            &g.runner.hand[..]
        }
        TakeHeld | ShuffleHeld(_) | PlayHeld => &g.hosted[..],
        ExpiringInstall => &g.rig[..],
        TrashAsCost(_)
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
            BottomAndDraw
            | TrashAsCost(_)
            | ShuffleFromGrip
            | TrashCopies(_)
            | OrderPrefix { .. }
            | OfferHeapPair => true,
            OmitStartingCard | CreateEvents => false,
            AdvanceProject(host) => p.host == Some(host) && p.power > 0,
            StoreNonProgram => matches!(p.id.card().kind, Kind::Resource | Kind::Hardware),
            StartProject => matches!(p.id.card().kind, Kind::Hardware | Kind::Program),
            StoreFacedown(_) | InstallFacedown | TrashToInstall => true,
            ReturnUnrezzed(_) => !p.rezzed,
            ExposeOptional => !p.rezzed && !p.faceup,
            SwapStolen(_) => true,
            RecoverFaction => p.id.card().faction == g.runner.identity.id.card().faction,
            TrashHardwareToStore(_) => p.id.card().kind == Kind::Hardware,
            PlayHeld => can_offer_event(g, p),
            ExtraEvent | ReplayEvent { .. } => {
                !p.id.card().has_subtype("priority")
                    && granted_event(g, p, matches!(rule, ReplayEvent { free: true })).is_some()
            }
            TakeHeld | ShuffleHeld(_) => p.host == Some(g.runner.identity.uid) && !p.faceup,
            ExpiringInstall => g.runner_state.expiring_installs.contains(&p.uid),
            RemoveFromPair(pair) => pair.contains(&p.uid),
            Look(_) | RecoverOne | Recycle(_) | Forfeit | TrashOne | TrashGrip(_) | RunToll(_)
            | TrashToWeakenIce(_) => true,
            BottomProgram | TrashPrograms { .. } => p.id.card().kind == Kind::Program,
            TrashForDraw { .. } => true,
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
            RecycleDifferent(_) => !g.selected.iter().any(|&uid| {
                g.piece(uid)
                    .is_some_and(|q| q.id.card().title == p.id.card().title)
            }),
        })
}

pub(super) fn remaining(g: &Game, rule: RunnerPile) -> Option<usize> {
    let max = match rule {
        BottomAndDraw | TrashCopies(_) => {
            return Some(g.runner.hand.len().saturating_sub(g.selected.len()));
        }
        OrderPrefix { count, .. } => count,
        ShuffleHeld(n) | StoreFacedown(n) => n,
        OfferHeapPair => 2,
        RecycleDifferent(n)
        | Recycle(n)
        | TrashAsCost(n)
        | TrashForDraw { limit: n, .. }
        | DerezMany(n)
        | ExposeMany(n)
        | TrashGrip(n)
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
        StoreFacedown(_)
            | SwapStolen(_)
            | TrashHardwareToStore(_)
            | ExtraEvent
            | InstallFacedown
            | ExposeOptional
            | PlayHeld
            | Look(_)
            | BottomAndDraw
            | TrashCopies(_)
            | TakeProgram(_)
            | OfferHeapPair
            | BottomProgram
            | RecycleDifferent(_)
            | TrashPrograms { .. }
            | ExposeMany(_)
            | DerezMany(_)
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
    out.extend(available(g, rule).map(|p| Action::Select(p.uid)));
    if optional(rule) {
        out.push(Action::Answer(false));
    }
}

pub(super) fn begin(g: &mut Game, source: Uid, rule: RunnerPile) -> Result<()> {
    if rule == OmitStartingCard {
        let pool = trace7_catalog::Scope::solo(g.pool_version, &g.formats[0], &g.formats[1])
            .map_err(|_| "Missing starting pool")?;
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
    if rule == PlayHeld {
        g.change_virus(source, 1)?;
    }
    if let TrashGrip(n) | RunToll(n) = rule
        && g.runner.hand.len() < usize::from(n)
    {
        return Err("Not enough cards in the grip");
    }
    // Ordering has no decision once only one physical card remains.
    // finish() already appends that copy after the selected prefix.
    if matches!(rule, OrderPrefix { .. }) && remaining(g, rule) == Some(1) {
        return finish(g, source, rule);
    }
    if available(g, rule).next().is_some() && remaining(g, rule) != Some(0) {
        let owner = g
            .piece(source)
            .ok_or("Missing selection source")?
            .id
            .card()
            .side;
        let actor = if let ReturnUnrezzed(side) = rule {
            side
        } else {
            Runner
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
        StoreFacedown(_) => {
            for uid in std::mem::take(&mut g.selected) {
                g.host_hidden(source, uid)?;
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
        RecycleDifferent(_) | Recycle(_) => {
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
            g.shuffle(Runner);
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
        TrashOne | TrashGrip(_) | RunToll(_) | TrashPrograms { .. } => {
            let selected = std::mem::take(&mut g.selected);
            if let TrashGrip(required) | RunToll(required) = rule
                && selected.len() != usize::from(required)
            {
                return Err("Incomplete trash payment");
            }
            if let TrashPrograms { gain, .. } = rule {
                g.effects(
                    Runner,
                    source,
                    &[Effect::Gain(gain * selected.len() as i16)],
                )?;
            }
            let start = g.runner.discard.len();
            for uid in selected {
                let mut p = g.take(uid)?;
                p.faceup = true;
                g.runner.discard.push(p);
            }
            runner::trashed(g, start)?;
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
            StoreNonProgram | StartProject => {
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
            Forfeit => {
                g.effects(Runner, source, &[Effect::BadPublicity(1)])?;
                g.forfeit(uid)
            }
            PredictExposure { kind, reward } => {
                if g.piece(uid)
                    .is_some_and(|p| p.id.card().kind == kind && g.can_expose(p))
                {
                    g.effects(Runner, source, &[Effect::Gain(reward)])?;
                }
                g.expose(uid)
            }
            Expose | ExposeRoot => g.expose(uid),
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
            ExposeRemote => {
                if g.piece(uid).is_some_and(|p| g.can_expose(p)) {
                    g.trigger_on(source, Event::OwnExposure, Some(uid))?;
                    g.expose(uid)?;
                }
                Ok(())
            }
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
            TrashNewIce | TrashPassedIce => g.trash_by(Runner, uid),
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
                let mut p = g.take(uid)?;
                p.faceup = false;
                g.rotate(&mut p);
                g.runner.deck.push(p);
                if rule == ShuffleFromGrip {
                    g.shuffle(Runner);
                }
                Ok(())
            }
            SwapStolen(agenda) => {
                if g.runner.scored.iter().any(|p| p.uid == agenda) {
                    g.swap_scores(uid, agenda)?;
                }
                Ok(())
            }
            TrashHardwareToStore(n) => {
                g.effects(Runner, source, &[Effect::Load(n)])?;
                g.trash_by(Runner, uid)
            }
            RecoverFaction | RecoverOne | Look(_) | BottomProgram => {
                let mut p = g.take(uid)?;
                p.faceup = false;
                g.rotate(&mut p);
                if matches!(rule, RecoverOne | RecoverFaction) {
                    g.runner.hand.push(p);
                } else {
                    g.runner.deck.push(p);
                }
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
    let mut p = g.take(uid)?;
    let id = p.id;
    g.revealed.push(id);
    g.rotate(&mut p);
    g.runner.hand.push(p);
    Ok(id)
}

pub(super) fn reveal_run(g: &mut Game, source: Uid) -> Result<()> {
    let mut spec = cards::Run::ANY;
    if let Some(uid) = g.runner.deck.first().map(|p| p.uid) {
        spec.credits = reveal_top(g, uid)?.card().cost.unwrap_or(0);
        g.piece_mut(source).ok_or("Missing run event")?.credits = spec.credits;
    }
    runner::choose_run(g, source, spec)
}
