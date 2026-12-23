//! Reserve a decision only after eligibility has been checked against the
//! current board. Store copy ids, never menu positions, in continuations.
use super::*;
use crate::{
    Server,
    Side::Runner,
    corp::{Replacement, install::fits},
    run::{self, Window},
};
use trace7_cards::Selection::{self, *};
use trace7_cards::selection::{Candidate, Destination, Target};

#[cfg(test)]
mod tests;

const fn rule(effect: Selection) -> Effect {
    Effect::Corp(SelectCards(effect))
}

fn other_remote(g: &Game, uid: Uid) -> Option<&str> {
    g.servers
        .iter()
        .find(|s| !run::central(&s.id) && !s.root.iter().chain(&s.ice).any(|p| p.uid == uid))
        .map(|s| s.id.as_str())
        .or_else(|| g.can_create_remote().then_some("new"))
}

fn attacked(g: &Game) -> Option<&Server> {
    g.server(&g.run.as_ref()?.server)
}

pub(crate) struct Placement<'a> {
    pub site: &'a Server,
    pub piece: &'a Piece,
    pub ice: bool,
    pub index: usize,
}

pub(crate) fn placement(g: &Game, uid: Uid) -> Option<Placement<'_>> {
    let site = attacked(g)?;
    [(false, &site.root), (true, &site.ice)]
        .into_iter()
        .find_map(|(ice, row)| {
            let index = row.iter().position(|p| p.uid == uid)?;
            Some(Placement {
                site,
                piece: &row[index],
                ice,
                index,
            })
        })
}

fn replacement(site: &Server, outgoing: &Piece, next: &Piece) -> bool {
    (outgoing.id.card().kind == Kind::Ice) == (next.id.card().kind == Kind::Ice)
        && fits(next, &site.id)
        && !site
            .root
            .iter()
            .any(|p| p.uid != outgoing.uid && Replacement::required(next.id.card(), p.id.card()))
}

pub(crate) fn swappable(g: &Game) -> impl Iterator<Item = &Piece> {
    attacked(g).into_iter().flat_map(move |site| {
        site.root
            .iter()
            .chain(&site.ice)
            .filter(move |p| g.corp.hand.iter().any(|q| replacement(site, p, q)))
    })
}

pub(crate) fn search_subtype(g: &Game, source: Uid, index: u8) -> Option<&'static str> {
    let trace7_cards::orders::Rule::SearchSubtypes(types) =
        definition(g.piece(source)?.id)?.order_rule?
    else {
        return None;
    };
    types.get(index as usize).copied()
}

pub(super) fn options(g: &Game, source: Uid, effect: Selection, out: &mut Vec<Action>) {
    match effect {
        RecycleAgendas { .. } => {
            out.extend(
                g.corp
                    .hand
                    .iter()
                    .chain(&g.corp.discard)
                    .filter(|p| p.id.card().kind == Kind::Agenda)
                    .map(|p| Action::Select(p.uid)),
            );
            out.push(Action::Answer(false));
        }
        SearchSubtype(index) => {
            let Some(subtype) = search_subtype(g, source, index) else {
                return;
            };
            let mut hits: Vec<_> = g
                .corp
                .deck
                .iter()
                .filter(|p| p.id.card().subtypes.iter().any(|s| s == subtype))
                .collect();
            hits.sort_by_key(|p| p.id.name());
            out.extend(hits.into_iter().map(|p| Action::Select(p.uid)));
            out.push(Action::Answer(false));
        }
        TrashKinds { kind, .. } => out.extend(
            g.rig
                .iter()
                .filter(|p| p.id.card().kind == kind && !g.selected.contains(&p.uid))
                .map(|p| Action::Select(p.uid)),
        ),
        FilterRd(n) => out.extend(
            g.corp
                .deck
                .iter()
                .take(n.into())
                .map(|p| Action::Select(p.uid)),
        ),
        TrashOrReveal => {
            let start = out.len();
            out.extend(
                g.corp
                    .hand
                    .iter()
                    .chain(g.corp.discard.iter().filter(|p| !p.faceup))
                    .map(|p| Action::Select(p.uid)),
            );
            if out.len() > start {
                out.push(Action::Answer(false));
            }
        }
        TrashRunnerUpTo(limit) => out.extend(
            g.rig
                .iter()
                .filter(|p| p.faceup && p.id.card().cost.is_some_and(|n| n <= limit))
                .map(|p| Action::Select(p.uid)),
        ),
        PayTrash => {
            if let Some(p) = g.piece(source) {
                out.extend(trash_targets(g, p).map(|p| Action::Select(p.uid)));
            }
        }
        Installed { margin } => {
            if let Some(target) = target(g, source) {
                let start = out.len();
                out.extend(installed(g, source, target, margin).map(|p| Action::Select(p.uid)));
                if target.optional && out.len() > start {
                    out.push(Action::Answer(false));
                }
            }
        }
        InstallInOtherRemote(uid) => {
            if let Some(other) = other_remote(g, uid) {
                out.extend(
                    g.corp
                        .hand
                        .iter()
                        .filter(|q| fits(q, other))
                        .map(|q| Action::Select(q.uid)),
                );
            }
            out.push(Action::Answer(false));
        }
        Swap => out.extend(swappable(g).map(|q| Action::Select(q.uid))),
        SwapApproached => {
            let Some(trace7_cards::orders::Rule::ReplaceIce { archives, .. }) = g
                .piece(source)
                .and_then(|p| definition(p.id))
                .and_then(|d| d.order_rule)
            else {
                return;
            };
            if approached(g).is_some() {
                out.extend(
                    g.corp
                        .hand
                        .iter()
                        .chain(g.corp.discard.iter().filter(|_| *archives))
                        .filter(|p| p.id.card().kind == Kind::Ice)
                        .map(|p| Action::Select(p.uid)),
                );
                if !out.is_empty() {
                    out.push(Action::Answer(false));
                }
            }
        }
        SwapIn(uid) => {
            if let Some(old) = placement(g, uid) {
                out.extend(
                    g.corp
                        .hand
                        .iter()
                        .filter(|q| replacement(old.site, old.piece, q))
                        .map(|q| Action::Select(q.uid)),
                );
            }
        }
        AdvanceRoot | AdvanceProtectingIce | OfferFirstAdvancement => {
            if let Some(site) = g
                .servers
                .iter()
                .find(|s| s.root.iter().any(|p| p.uid == source))
            {
                let zone = if effect == AdvanceRoot {
                    &site.root
                } else {
                    &site.ice
                };
                let first = effect == OfferFirstAdvancement;
                let start = out.len();
                out.extend(
                    zone.iter()
                        .filter(|p| !first || p.advancement == 0)
                        .map(|p| Action::Select(p.uid)),
                );
                if first && out.len() > start {
                    out.push(Action::Answer(false));
                }
            }
        }
        TopOfDeck | ReturnTop | TrashFromHq => {
            out.extend(g.corp.hand.iter().map(|p| Action::Select(p.uid)));
            if matches!(effect, TrashFromHq)
                && matches!(
                    g.piece(source).and_then(|p| definition(p.id)?.order_rule),
                    Some(trace7_cards::orders::Rule::TrashFromHq { optional: true, .. })
                )
            {
                out.push(Action::Answer(false));
            }
        }
        _ => out.extend([Action::Answer(true), Action::Answer(false)]),
    }
}

pub(crate) fn target(g: &Game, source: Uid) -> Option<&'static Target> {
    definition(g.piece(source)?.id)?.target()
}

pub(crate) fn grip_cost(p: &Piece) -> bool {
    matches!(
        definition(p.id).and_then(|d| d.order_rule),
        Some(trace7_cards::orders::Rule::TrashFromGrip)
    )
}

fn trash_targets<'a>(g: &'a Game, p: &Piece) -> impl Iterator<Item = &'a Piece> {
    let source = p.uid;
    let grip = if grip_cost(p) {
        &g.runner.hand[..]
    } else {
        &[][..]
    };
    grip.iter().chain(
        target(g, source)
            .into_iter()
            .flat_map(move |rule| installed(g, source, rule, 0)),
    )
}

pub(crate) fn has_target(g: &Game, p: &Piece) -> bool {
    target(g, p.uid).is_some_and(|t| installed(g, p.uid, t, 0).next().is_some())
}

fn installed<'a>(
    g: &'a Game,
    source: Uid,
    target: &'a Target,
    margin: i32,
) -> impl Iterator<Item = &'a Piece> {
    let origin = g.piece(source).map(|p| p.id);
    // Follow the published target order. Each server contributes ice first.
    g.rig
        .iter()
        .chain(g.servers.iter().flat_map(move |s| {
            let ice = if target.remote_root {
                &[][..]
            } else {
                &s.ice[..]
            };
            let root = if target.remote_root && run::central(&s.id) {
                &[][..]
            } else {
                &s.root[..]
            };
            ice.iter().chain(root)
        }))
        .filter(move |p| {
            let card = p.id.card();
            target.owner.is_none_or(|s| s == card.side)
                && (!matches!(target.destination, Destination::Trash) || !p.immune_to_trash())
                && (target.eligible)(Candidate {
                    card,
                    source: p.uid == source,
                    same_print: origin == Some(p.id),
                    advanceable: g.advanceable(p),
                    power: p.power,
                    can_score: !g.scoring_blocked && p.cannot_score != Some(g.serial),
                    rezzed: p.rezzed,
                    attacked: placement(g, p.uid).is_some(),
                    faceup: p.faceup,
                    runner_faction: &g.runner.identity.id.card().faction,
                    margin,
                    tags: g.runner.tags,
                })
        })
}

pub(crate) fn approached(g: &Game) -> Option<Uid> {
    let r = g.run.as_ref()?;
    let ice = attacked(g)?.ice.get(r.position.checked_sub(1)?)?;
    (r.phase == Window::ApproachIce && r.ice == Some(ice.uid)).then_some(ice.uid)
}

fn swap(g: &mut Game, source: Uid, outgoing: Uid, incoming: Uid) -> Result<()> {
    // The incoming card occupies the same slot without changing the number
    // of ice left to pass. Uninstalling disposes of any hosted programs.
    let Placement {
        site, ice, index, ..
    } = placement(g, outgoing).ok_or("Missing swap target")?;
    let server = site.id.clone();
    let after = definition(g.piece(source).ok_or("Missing swap source")?.id)
        .and_then(|d| d.swap())
        .and_then(|rule| rule.after.as_ref())
        .map(|follow| follow.bind(&server, ice, index + 1))
        .transpose()?;
    let archives = g.corp.discard.iter().any(|p| p.uid == incoming);
    let mut old = g.detach(outgoing)?;
    old.faceup = archives && (old.rezzed || old.faceup);
    old.rezzed = false;
    if !old.faceup {
        g.rotate(&mut old);
    }
    if archives {
        g.discard_card(old);
    } else {
        g.corp.hand.push(old);
    }
    let mut next = g.take(incoming)?;
    g.rotate(&mut next);
    next.installed = g.serial;
    next.faceup = next.installs_faceup();
    next.rezzed = false;
    next.runner_seen = false;
    let site = g.server_mut(&server).ok_or("Missing attacked server")?;
    if ice {
        site.ice.insert(index, next);
        g.installed_ice = true;
        if let Some(r) = &mut g.run
            && r.ice == Some(outgoing)
        {
            match r.phase {
                Window::ApproachIce => r.ice = Some(incoming),
                Window::EncounterIce => {
                    r.ice = None;
                    r.subs.clear();
                    r.phase = Window::Movement;
                }
                _ => {}
            }
        }
    } else {
        site.root.insert(index, next);
    }
    // Install reactions resolve before the originating card resumes.
    if let Some(effect) = after {
        g.effects(Corp, source, &[effect])?;
    }
    g.remote_install_event(incoming, &server)?;
    if archives {
        g.trigger(incoming, Event::InstalledOutsideHq)?;
    } else {
        g.installed_hq = true;
    }
    g.trigger(incoming, Event::Installed)
}

pub(crate) fn apply(
    g: &mut Game,
    source: Uid,
    answer: Option<Action>,
    effect: Selection,
) -> Result<()> {
    use Action::{Answer, Select};
    match (effect, answer) {
        (RecycleAgendas { limit, moved }, Some(choice)) => {
            if let Select(uid) = choice {
                let mut p = g.take(uid)?;
                g.revealed.push(p.id);
                p.faceup = false;
                g.corp.deck.push(p);
                if moved + 1 < limit {
                    return apply(
                        g,
                        source,
                        None,
                        RecycleAgendas {
                            limit,
                            moved: moved + 1,
                        },
                    );
                }
            } else if moved == 0 {
                return Ok(());
            }
            g.shuffle(Corp);
            Ok(())
        }
        (SearchSubtype(index), Some(choice)) => {
            if let Select(uid) = choice {
                let mut p = g.take(uid)?;
                g.revealed.push(p.id);
                p.faceup = false;
                g.rotate(&mut p);
                g.corp.hand.push(p);
            }
            if search_subtype(g, source, index + 1).is_some() {
                return apply(g, source, None, SearchSubtype(index + 1));
            }
            g.shuffle(Corp);
            Ok(())
        }
        (TagToPreventTrash, Some(Answer(yes))) => {
            if !g.rig.iter().any(|p| p.uid == source) {
                return Err("Missing prevention target");
            }
            if yes {
                g.tag(1)
            } else {
                g.trash_installed(Some(Corp), source)
            }
        }
        (TrashKinds { kind, next }, selection) => {
            if let Some(Select(uid)) = selection {
                g.selected.push(uid);
            } else if g
                .rig
                .iter()
                .any(|p| p.id.card().kind == kind && !g.selected.contains(&p.uid))
            {
                return g.ask(Corp, Corp, source, rule(effect));
            }
            if let Some(kind) = next {
                return apply(g, source, None, TrashKinds { kind, next: None });
            }
            for uid in std::mem::take(&mut g.selected) {
                if g.rig.iter().any(|p| p.uid == uid) {
                    g.trash_installed(Some(Corp), uid)?;
                }
            }
            Ok(())
        }
        (FilterRd(n), Some(Select(uid))) => {
            if !g.corp.deck.iter().take(n.into()).any(|p| p.uid == uid) {
                return Err("Missing R&D target");
            }
            let count = g.corp.deck.len().min(n.into());
            g.trash_installed(Some(Corp), uid)?;
            for _ in 1..count {
                let mut card = g.corp.deck.remove(0);
                g.rotate(&mut card);
                g.corp.hand.push(card);
            }
            Ok(())
        }
        (OfferFaceup, Some(Answer(true))) => {
            g.piece_mut(source).ok_or("Missing install target")?.faceup = true;
            Ok(())
        }
        (TrashOrReveal, Some(Select(uid))) => {
            let Some(trace7_cards::orders::Rule::TrashOrReveal { trash, reveal, .. }) =
                g.piece(source).and_then(|p| definition(p.id)?.order_rule)
            else {
                return Err("Missing HQ or Archives instructions");
            };
            if g.corp.hand.iter().any(|p| p.uid == uid) {
                g.effects(Corp, source, trash)?;
                g.trash_installed(Some(Corp), uid)
            } else {
                let p = g
                    .corp
                    .discard
                    .iter_mut()
                    .find(|p| p.uid == uid && !p.faceup)
                    .ok_or("Missing facedown card")?;
                p.faceup = true;
                g.effects(Corp, source, reveal)
            }
        }
        (TrashRunnerUpTo(limit), Some(Select(uid))) => {
            if !g
                .rig
                .iter()
                .any(|p| p.uid == uid && p.faceup && p.id.card().cost.is_some_and(|n| n <= limit))
            {
                return Err("Invalid trash target");
            }
            g.trash_installed(Some(Corp), uid)
        }
        (PayTrash, Some(Select(uid))) => {
            let card = g.piece(source).ok_or("Missing cost source")?;
            if !trash_targets(g, card).any(|p| p.uid == uid) {
                return Err("Invalid cost target");
            }
            g.trash_as_cost(uid)
        }
        (Installed { margin }, Some(Select(uid))) => {
            let target = target(g, source).ok_or("Missing target rule")?;
            let p = installed(g, source, target, margin)
                .find(|p| p.uid == uid)
                .ok_or("Invalid installed target")?;
            match target.destination {
                Destination::Trash => g.trash_installed(Some(Corp), uid)?,
                Destination::MatchTrashCost => {
                    let limit = p.id.card().cost.unwrap_or(0);
                    g.effects(Corp, source, &[rule(TrashRunnerUpTo(limit))])?;
                    g.trash_installed(Some(Corp), uid)?;
                }
                Destination::Score => g.queue.push(crate::effects::Task::CompleteScore(uid)),
                Destination::GrantSubroutine => {
                    if p.rezzed {
                        let by = g.piece(source).ok_or("Missing granting card")?.id;
                        run::grant(g, uid, by)?;
                    }
                }
                Destination::PayToAdvance(cost) => {
                    g.pay(Corp, i16::from(cost))?;
                    g.piece_mut(uid)
                        .ok_or("Missing advancement target")?
                        .advancement += 1;
                }
                Destination::TrashForStrength(amount) => {
                    g.trash_installed(Some(Corp), uid)?;
                    if let Some(r) = &mut g.run {
                        r.strengthen(source, amount);
                    }
                }
                Destination::Advance(amount) => {
                    let count = amount(
                        g.piece(source)
                            .ok_or("Missing advancement source")?
                            .advancement,
                    );
                    g.piece_mut(uid)
                        .ok_or("Missing advancement target")?
                        .advancement += i16::from(count);
                }
                Destination::OfferCounters(kind, max) => {
                    let instruction = trace7_cards::Orders::PlaceCounters(kind, max);
                    g.ask(
                        Corp,
                        Corp,
                        uid,
                        Effect::Corp(CorpEffect::Orders(instruction)),
                    )?;
                }
                Destination::TrashFor(_) | Destination::TrashForCost => {
                    let income = match target.destination {
                        Destination::TrashFor(n) => n,
                        _ => g.trash_cost(p).unwrap_or(0),
                    };
                    g.effects(Corp, source, &[Effect::Gain(income)])?;
                    g.trash_installed(Some(Corp), uid)?;
                }
                Destination::AdvancementCredits { per, trash } => {
                    let n = per.checked_mul(p.advancement).ok_or("Credit limit")?;
                    g.card_gain(source, Corp, n)?;
                    if trash {
                        g.trash_installed(Some(Corp), uid)?;
                    }
                }
                Destination::TrashUnlessTag => g.ask(Runner, Corp, uid, rule(TagToPreventTrash))?,
                Destination::Stack => {
                    if let Some(mut piece) = g.leave_play(uid)? {
                        g.rotate(&mut piece);
                        piece.faceup = false;
                        piece.rezzed = false;
                        g.runner.deck.insert(0, piece);
                    }
                }
                Destination::Grip => {
                    g.return_to_hand(uid)?;
                }
                Destination::Removed => {
                    let piece = g.detach(uid)?;
                    g.runner.removed.push(piece);
                }
            }
            Ok(())
        }
        (InstallInOtherRemote(uid), Some(Select(next))) => {
            let site = other_remote(g, uid)
                .ok_or("Missing alternate server")?
                .to_owned();
            super::orders::install_at(g, source, next, site)
        }
        (Swap, Some(Select(uid))) => g.ask(Corp, Corp, source, rule(SwapIn(uid))),
        (SwapIn(old), Some(Select(next))) => swap(g, source, old, next),
        (SwapApproached, Some(Select(next))) => {
            let old = approached(g).ok_or("Missing approached ice")?;
            swap(g, source, old, next)
        }
        (JackOut { .. }, None) => g.ask(Runner, Corp, source, rule(effect)),
        (JackOut { .. }, Some(Answer(true))) => run::finish(g),
        (TopOfDeck | ReturnTop, Some(Select(uid))) => {
            let mut p = g.take(uid)?;
            g.rotate(&mut p);
            g.corp.deck.insert(0, p);
            Ok(())
        }
        (TrashFromHq, Some(Select(uid))) => {
            let Some(trace7_cards::orders::Rule::TrashFromHq { effects, .. }) = g
                .piece(source)
                .and_then(|p| definition(p.id))
                .and_then(|d| d.order_rule)
            else {
                return Err("Missing HQ trash instruction");
            };
            g.trash_installed(Some(Corp), uid)?;
            g.effects(Corp, source, effects)
        }
        (AdvanceRoot | AdvanceProtectingIce | OfferFirstAdvancement, Some(Select(uid))) => {
            g.piece_mut(uid)
                .ok_or("Missing installed card")?
                .advancement += 1;
            Ok(())
        }
        (_, None) => {
            let mut choices = Vec::new();
            if let FilterRd(n) = effect {
                g.corp_look
                    .extend(g.corp.deck.iter().take(n.into()).map(|p| p.id));
            }
            options(g, source, effect, &mut choices);
            if choices.is_empty() {
                return Ok(());
            }
            if choices == [Answer(false)] && !g.manual_windows[Corp as usize] {
                return apply(g, source, Some(Answer(false)), effect);
            }
            g.ask(Corp, Corp, source, rule(effect))
        }
        (_, Some(Answer(false))) => Ok(()),
        _ => Err("Invalid Corp choice"),
    }
}
