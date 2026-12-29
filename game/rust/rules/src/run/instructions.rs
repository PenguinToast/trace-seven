//! Run events pay staged costs before moving the target. An Archives
//! replacement consumes a slot without recording an access, whereas HQ
//! replacements leave the root alone.
use super::{active, current, strength};
use crate::Side::Corp;
use crate::installation::CardBinding;
use crate::{Action, Effect, Event, Game, Kind, Result, Side::Runner, Uid};
use trace7_cards::selection::RunInstruction::{self as Rule, *};

pub(crate) fn in_reach(g: &Game, uid: Uid) -> Option<usize> {
    if g.run.as_ref()?.claimed_pass || !g.piece(uid)?.rezzed {
        return None;
    }
    let n = strength(g, uid)?.max(0) as usize;
    (n <= g.rig.len()).then_some(n)
}

fn matches(g: &Game, uid: Uid) -> impl Iterator<Item = Uid> + '_ {
    let print = g
        .corp
        .discard
        .iter()
        .find(|p| p.uid == uid && p.faceup && p.id.card().kind == Kind::Ice)
        .map(|p| p.id);
    g.servers
        .iter()
        .flat_map(|s| &s.ice)
        .filter(move |p| p.rezzed && Some(p.id) == print)
        .map(|p| p.uid)
}

pub(super) fn matching_offer(g: &Game, target: Uid) -> Option<Uid> {
    let r = g.run.as_ref()?;
    let source = r.source?;
    if r.single_access
        || !r.successful
        || r.breach_server() != "archives"
        || r.visited(target, super::breach::Area::Discard)
        || r.archive_uses.contains(&CardBinding::Copy(source))
        || g.declined_in_archives(source, target)
    {
        return None;
    }
    let event = g.runner.resolving.iter().find(|p| p.uid == source)?;
    (g.matches_trigger(event, Event::BeforeArchivesAccess) && matches(g, target).next().is_some())
        .then_some(source)
}

fn derez_targets(g: &Game, limit: i16) -> impl Iterator<Item = Uid> + '_ {
    g.servers
        .iter()
        .flat_map(|s| &s.ice)
        .filter(move |p| p.rezzed && p.id.card().cost.unwrap_or_default() <= limit)
        .map(|p| p.uid)
}

pub(crate) fn protectors(g: &Game) -> impl Iterator<Item = Uid> + '_ {
    g.run
        .as_ref()
        .and_then(|r| g.server(&r.server))
        .into_iter()
        .flat_map(|s| &s.ice)
        .filter(|p| p.rezzed)
        .map(|p| p.uid)
}

pub fn restore_ice(g: &Game) -> Option<&crate::Piece> {
    let uid = g.run.as_ref()?.restore_ice?;
    g.servers
        .iter()
        .flat_map(|s| &s.ice)
        .find(|p| p.uid == uid && !p.rezzed)
}

fn mark_ice(g: &mut Game, uid: Uid) -> Result<()> {
    current(g)?.restore_ice = Some(uid);
    g.derez_by(Runner, uid)
}

fn ask(g: &mut Game, source: Uid, rule: Rule) -> Result<()> {
    g.ask(Runner, Runner, source, Effect::RunInstruction(rule))
}

pub(crate) fn start(g: &mut Game, source: Uid, rule: Rule) -> Result<()> {
    match rule {
        DerezProtector if protectors(g).next().is_some() => return ask(g, source, rule),
        RestoreIce if restore_ice(g).is_some() => {
            return g.ask(Corp, Runner, source, Effect::RunInstruction(rule));
        }
        SourceTag(n) => return g.tag_from(source, n.into()),
        AllModesAtThreat(n) => return crate::runner::threat_modes(g, source, n),
        InstallFacedown(_) if !g.heap_locked() && !g.runner.discard.is_empty() => {
            return ask(g, source, rule);
        }
        MatchRigCosts(_) => return ask(g, source, rule),
        RemoveToRun if g.runner.discard.iter().any(|p| p.uid == source) && !g.heap_locked() => {
            return ask(g, source, rule);
        }
        DivideHand if g.corp.hand.len() > 1 => {
            return g.ask(Corp, Runner, source, Effect::RunInstruction(rule));
        }
        HostOnCorpScore if !g.corp.scored.is_empty() => return ask(g, source, rule),
        ChargeFirstUnrezzed(amount) => g.runner_state.next_ice_tax = Some((source, amount)),
        DerezUpTo(n) if derez_targets(g, n).next().is_some() => return ask(g, source, rule),
        SecretBid => return ask(g, source, rule),
        ChooseBypass if g.servers.iter().any(|s| !s.ice.is_empty()) => return ask(g, source, rule),
        ActivateInHeap => g.runner_state.access_from_heap.push(source),
        TrashAccess(uid) => trash(g, uid)?,
        TrashUnlessProtected(target) if g.accessed_card() == Some(target) => {
            if g.corp.discard.iter().any(|p| p.uid == target) {
                return Ok(());
            }
            let print = g.piece(target).ok_or("Missing accessed card")?.id;
            if g.corp.deck.iter().any(|p| p.uid == target) {
                g.reveal_group(Corp, vec![print], None, true);
            }
            let cost = print.card().cost.unwrap_or_default().max(0);
            if g.corp.credits >= cost {
                return g.ask(
                    Corp,
                    Runner,
                    source,
                    Effect::RunInstruction(Protect { target, cost }),
                );
            }
            trash(g, target)?;
        }
        RemovePrint(uid) if g.accessed_card() == Some(uid) => {
            let print = g.piece(uid).ok_or("Missing accessed card")?.id;
            g.runner_state.remove_on_access.push(print);
            remove(g, uid)?;
        }
        TrashDefenses => {
            let ids = g
                .servers
                .iter()
                .flat_map(|s| s.root.iter().chain(&s.ice))
                .map(|p| p.uid)
                .collect::<Vec<_>>();
            g.trash_corp_group(Runner, ids, false)?;
        }
        TurnRigFacedown => {
            g.chosen_servers
                .retain(|(uid, _)| !g.rig.iter().any(|p| p.uid == *uid));
            for p in &mut g.rig {
                p.faceup = false;
            }
        }
        TrashMatchingIce(uid) if matching_offer(g, uid) == Some(source) => {
            return ask(g, source, rule);
        }
        OfferPassedIce(uid) if in_reach(g, uid).is_some() => return ask(g, source, rule),
        TrashPassedIce(uid) if g.installed().any(|p| p.uid == uid) => {
            g.trash_installed(Some(Runner), uid)?
        }
        RecoverInstead if !g.runner.discard.is_empty() && !g.heap_locked() => {
            let count = active(g)?.remaining;
            if count > 0 {
                return ask(g, source, RecoverCount(count));
            }
        }
        _ => {}
    }
    Ok(())
}

/// Finishing a selection keeps the cards already picked. A hand split
/// requires a nonempty first pile, while optional picks can stop at zero.
pub fn can_finish_selection(g: &Game, rule: Rule) -> bool {
    match rule {
        TrashMatchingIce(_) | InstallFacedown(_) => true,
        DivideHand => !g.selected.is_empty(),
        _ => false,
    }
}

pub(crate) fn options(g: &Game, rule: Rule, out: &mut Vec<Action>) {
    match rule {
        MatchRigCosts(limit) => {
            out.extend(
                rig_costs(g, limit)
                    .into_keys()
                    .map(|n| Action::Runner(crate::runner::Choice::Amount(n))),
            );
            out.push(Action::Answer(false));
        }
        DerezProtector => out.extend(protectors(g).map(Action::Select)),
        RestoreIce | RemoveToRun => out.extend([Action::Answer(true), Action::Answer(false)]),
        InstallFacedown(_) => {
            out.extend(
                g.runner
                    .discard
                    .iter()
                    .filter(|p| !g.selected.contains(&p.uid))
                    .map(|p| Action::Select(p.uid)),
            );
        }
        DivideHand => {
            out.extend(
                g.corp
                    .hand
                    .iter()
                    .filter(|p| !g.selected.contains(&p.uid))
                    .map(|p| Action::Select(p.uid)),
            );
        }
        ChoosePile => {
            out.extend(piles(g).map(|(n, _)| Action::Runner(crate::runner::Choice::Amount(n))))
        }
        HostOnCorpScore => out.extend(g.corp.scored.iter().map(|p| Action::Select(p.uid))),
        DerezUpTo(n) => out.extend(derez_targets(g, n).map(Action::Select)),
        SecretBid | Guess(_) => {
            let limit = if let Guess(_) = rule {
                2
            } else {
                let Some(prompt) = g.prompt else { return };
                crate::psi::limit(g).min(crate::pay::ability(g, prompt.source))
            };
            out.extend((0..=limit).map(|n| Action::Runner(crate::runner::Choice::Amount(n))));
        }
        ChooseBypass => out.extend(
            g.servers
                .iter()
                .flat_map(|s| &s.ice)
                .map(|p| Action::Select(p.uid)),
        ),
        TrashMatchingIce(target) => {
            out.extend(matches(g, target).map(Action::Select));
        }
        PayWithRig { .. } | PickFromHeap(_) => {
            let pieces = if matches!(rule, PickFromHeap(_)) {
                &g.runner.discard
            } else {
                &g.rig
            };
            out.extend(
                pieces
                    .iter()
                    .filter(|p| !g.selected.contains(&p.uid))
                    .map(|p| Action::Select(p.uid)),
            );
        }
        Protect { .. } | OfferPassedIce(_) | RecoverCount(_) => {
            out.extend([Action::Answer(true), Action::Answer(false)])
        }
        _ => {}
    }
    if can_finish_selection(g, rule) {
        out.push(Action::Answer(false));
    }
}

fn finish_cost(g: &mut Game, source: Uid, uid: Uid) -> Result<()> {
    current(g)?.claimed_pass = true;
    g.effects(
        Runner,
        source,
        &[Effect::RunInstruction(TrashPassedIce(uid))],
    )?;
    let cards = std::mem::take(&mut g.selected);
    if cards.len() > 1 {
        let _ = g.begin_cost_group();
    }
    for card in cards {
        g.trash_as_cost(card)?;
    }
    Ok(())
}

/// Resolve only after this event has cleared any initiation and scoring
/// tolls. A refusal owns no run. A new installation cannot take the place
/// of the ice selected for this event, even when it is the same copy.
pub(crate) fn bypass_on_start(
    g: &mut Game,
    source: Uid,
    ice: crate::installation::InstalledTarget,
) {
    let uid = g
        .installed()
        .find(|p| crate::installation::InstalledTarget::from(*p) == ice)
        .map(|p| p.uid);
    if let Some(uid) = uid
        && let Some(r) = &mut g.run
        && r.source == Some(source)
        && r.phase == super::Window::Initiation
    {
        r.bypass_once = Some(uid);
    }
}

pub(crate) fn apply(g: &mut Game, source: Uid, rule: Rule, action: Action) -> Result<()> {
    match (rule, action) {
        (InstallFacedown(limit), Action::Select(uid)) => {
            g.selected.push(uid);
            if g.selected.len() == g.runner.discard.len().min(usize::from(limit)) {
                install_selected(g)
            } else {
                ask(g, source, rule)
            }
        }
        (InstallFacedown(_), Action::Answer(false)) => install_selected(g),
        (MatchRigCosts(limit), Action::Runner(crate::runner::Choice::Amount(n))) => {
            let count = rig_costs(g, limit)
                .get(&n)
                .copied()
                .ok_or("No matching cost")?;
            super::breach::aside::set_aside(g, source, count, false)
        }
        (MatchRigCosts(_) | RemoveToRun, Action::Answer(false)) => Ok(()),
        (DerezProtector, Action::Select(uid)) if protectors(g).any(|u| u == uid) => {
            mark_ice(g, uid)
        }
        (RestoreIce, Action::Answer(accept)) => {
            if accept
                && let Some(uid) = restore_ice(g).map(|p| p.uid)
                && g.free_rez_targets().any(|u| u == uid)
            {
                g.rez_free(uid)?;
            }
            Ok(())
        }
        (RemoveToRun, Action::Answer(true)) => {
            if !g.runner.discard.iter().any(|p| p.uid == source) || g.heap_locked() {
                return Ok(());
            }
            let card = g.take(source)?;
            g.place_removed(
                card,
                crate::Location::Discard,
                crate::cards::Removal::Cleanup,
            );
            crate::runner::choose_run(g, source, trace7_cards::Run::ANY)
        }
        (DivideHand, Action::Select(uid)) => {
            g.selected.push(uid);
            if g.selected.len() + 1 == g.corp.hand.len() {
                ask(g, source, ChoosePile)
            } else {
                g.ask(Corp, Runner, source, Effect::RunInstruction(rule))
            }
        }
        (DivideHand, Action::Answer(false)) if !g.selected.is_empty() => ask(g, source, ChoosePile),
        (ChoosePile, Action::Runner(crate::runner::Choice::Amount(n))) => choose_pile(g, n),
        (HostOnCorpScore, Action::Select(uid)) if g.score_owner(uid) == Some(Corp) => {
            let card = g.take(source)?;
            g.attach_condition(card, uid)
        }
        (DerezUpTo(n), Action::Select(uid)) if derez_targets(g, n).any(|id| id == uid) => {
            g.derez_by(Runner, uid)
        }
        (SecretBid, Action::Runner(crate::runner::Choice::Amount(n))) => {
            g.ask(Corp, Runner, source, Effect::RunInstruction(Guess(n)))
        }
        (Guess(bid), Action::Runner(crate::runner::Choice::Amount(guess))) => {
            if g.reveal_wager(bid, crate::WagerGuess::Exact(guess)) {
                g.effects(Runner, source, &[Effect::RunInstruction(ChooseBypass)])?;
            }
            crate::pay::ability_balance(g, source, bid)
        }
        (ChooseBypass, Action::Select(uid)) => {
            let (site, ice) = g
                .servers
                .iter()
                .find_map(|s| {
                    let ice = s.ice.iter().find(|p| p.uid == uid)?;
                    Some((
                        s.id.clone(),
                        crate::installation::InstalledTarget::from(ice),
                    ))
                })
                .ok_or("Missing bypass target")?;
            if !crate::resolution::WRITE_FRAMES {
                super::start(g, &site, Some(source), trace7_cards::Run::ANY)?;
                if let Some(r) = g.run.as_mut() {
                    r.bypass_once = Some(uid);
                }
                return Ok(());
            }
            g.queue
                .push(crate::effects::Task::BypassOnStart { source, ice });
            super::start(g, &site, Some(source), trace7_cards::Run::ANY)
        }
        (TrashMatchingIce(target), Action::Select(uid))
            if matches(g, target).any(|ice| ice == uid) =>
        {
            let r = current(g)?;
            r.archive_uses.push(CardBinding::Copy(source));
            r.visited.push((target, super::breach::Area::Discard));
            g.trash_by(Runner, uid)
        }
        (Protect { target, cost }, Action::Answer(answer)) => {
            if answer {
                g.pay(Corp, cost)
            } else {
                trash(g, target)
            }
        }
        (OfferPassedIce(target), Action::Answer(true)) => {
            let count = in_reach(g, target).ok_or("No longer enough installed cards")?;
            if count == 0 {
                return finish_cost(g, source, target);
            }
            ask(g, source, PayWithRig { target, count })
        }
        (PayWithRig { target, count }, Action::Select(uid)) => {
            g.selected.push(uid);
            if g.selected.len() < count {
                return ask(g, source, rule);
            }
            finish_cost(g, source, target)
        }
        (RecoverCount(count), Action::Answer(true)) => {
            current(g)?.remaining = 0;
            ask(g, source, PickFromHeap(count.min(g.runner.discard.len())))
        }
        (PickFromHeap(count), Action::Select(uid)) => {
            g.selected.push(uid);
            if g.selected.len() < count {
                return ask(g, source, rule);
            }
            for uid in std::mem::take(&mut g.selected) {
                let card = g.take(uid)?;
                g.give_to_hand(card, crate::Location::Discard);
            }
            Ok(())
        }
        (TrashMatchingIce(_) | OfferPassedIce(_) | RecoverCount(_), Action::Answer(false)) => {
            Ok(())
        }
        _ => Err("Invalid run event response"),
    }
}

fn trash(g: &mut Game, uid: Uid) -> Result<()> {
    if g.accessed_card() == Some(uid)
        && !g.corp.discard.iter().any(|p| p.uid == uid)
        && g.piece(uid).is_some_and(|p| !g.runner_trash_blocked(p))
    {
        super::trash_after_payment(g, uid)?;
    }
    Ok(())
}

pub(super) fn remove(g: &mut Game, uid: Uid) -> Result<()> {
    super::finish_access(g, uid)?;
    let card = g.detach(uid)?;
    g.corp.removed.push(card);
    Ok(())
}

pub(super) fn accessed(g: &mut Game, uid: Uid, kind: Kind) -> Result<()> {
    if kind != Kind::Agenda
        && let Some(r) = g.run.as_ref().filter(|r| !r.claimed_nonagenda)
        && let Some(source) = r.source.and_then(|u| g.piece(u))
    {
        let candidate = if r.successful
            && !super::central(&r.server)
            && g.matches_trigger(source, Event::OwnFirstRemoteNonAgenda)
        {
            Some(Event::OwnFirstRemoteNonAgenda)
        } else if g.matches_trigger(source, Event::OwnFirstNonAgenda) {
            Some(Event::OwnFirstNonAgenda)
        } else {
            None
        };
        if let Some(event) = candidate {
            let actor = source.uid;
            current(g)?.claimed_nonagenda = true;
            g.trigger_on(actor, event, Some(uid))?;
        }
    }
    Ok(())
}

/// Only counts and ordering options cross the table. Values 0 and 1 preserve
/// each pile's order, 2 and 3 shuffle the corresponding pile before access.
pub fn piles(g: &Game) -> impl Iterator<Item = (i16, usize)> {
    let first = g.selected.len();
    let second = g.corp.hand.len().saturating_sub(first);
    [(0, first), (1, second), (2, first), (3, second)]
        .into_iter()
        .filter(|&(n, len)| n < 2 || len > 1)
}

fn choose_pile(g: &mut Game, n: i16) -> Result<()> {
    if !piles(g).any(|(key, _)| key == n) {
        return Err("Unknown pile");
    }
    let first = std::mem::take(&mut g.selected);
    let mut chosen = if n % 2 == 0 {
        first
    } else {
        g.corp
            .hand
            .iter()
            .map(|p| p.uid)
            .filter(|uid| !first.contains(uid))
            .collect()
    };
    if n >= 2 {
        for i in (1..chosen.len()).rev() {
            chosen.swap(i, g.random(i + 1));
        }
    }
    for uid in chosen.into_iter().rev() {
        g.queue.push(crate::effects::Task::AccessInHand(uid));
    }
    Ok(())
}

/// Each chosen card is an independent access. Earlier accesses can move
/// later cards out of HQ, in which case skip them without selecting a replacement.
pub(crate) fn access_in_hand(g: &mut Game, uid: Uid) -> Result<()> {
    if !g.corp.hand.iter().any(|p| p.uid == uid) {
        return Ok(());
    }
    super::interrupt(g, "hq", true, true)?;
    let run = current(g)?;
    run.single_access = true;
    run.total = 1;
    super::breach::enter_slot(g, super::Choice::Central, uid)
}

fn install_selected(g: &mut Game) -> Result<()> {
    for uid in std::mem::take(&mut g.selected) {
        g.install_facedown(uid)?;
    }
    Ok(())
}

pub fn rig_costs(g: &Game, limit: u8) -> std::collections::BTreeMap<i16, u8> {
    matching_costs(
        g.rig.iter().filter(|p| p.faceup).map(|p| p.id),
        g.corp.deck.len(),
        limit,
    )
}

/// Only the printed cost matters. Callers supply the visible installed
/// rig, including installed attachments and excluding inactive contents.
pub fn matching_costs(
    rig: impl Iterator<Item = crate::PrintId>,
    deck: usize,
    limit: u8,
) -> std::collections::BTreeMap<i16, u8> {
    let mut choices = std::collections::BTreeMap::new();
    let max = deck.min(usize::from(limit)) as u8;
    for price in rig.filter_map(|id| id.card().cost).filter(|&n| n > 0) {
        let n = choices.entry(price).or_insert(0u8);
        *n = n.saturating_add(1).min(max);
    }
    choices
}
