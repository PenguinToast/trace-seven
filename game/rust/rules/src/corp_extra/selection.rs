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

pub(super) fn options(g: &Game, source: Uid, effect: Selection, out: &mut Vec<Action>) {
    match effect {
        Installed { margin } => {
            if let Some(target) = target(g, source) {
                out.extend(
                    g.installed()
                        .filter(|p| eligible(g, target, p, margin))
                        .map(|p| Action::Select(p.uid)),
                );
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
        AdvanceRoot => {
            if let Some(site) = g
                .servers
                .iter()
                .find(|s| s.root.iter().any(|p| p.uid == source))
            {
                out.extend(site.root.iter().map(|p| Action::Select(p.uid)));
            }
        }
        TopOfDeck | TrashForNet(_) => {
            out.extend(g.corp.hand.iter().map(|p| Action::Select(p.uid)));
            if effect != TopOfDeck {
                out.push(Action::Answer(false));
            }
        }
        _ => out.extend([Action::Answer(true), Action::Answer(false)]),
    }
}

pub(crate) fn target(g: &Game, source: Uid) -> Option<&'static Target> {
    definition(g.piece(source)?.id)?.target()
}

fn eligible(g: &Game, rule: &Target, p: &Piece, margin: i32) -> bool {
    let card = p.id.card();
    (rule.include_corp || card.side == Runner)
        && (rule.eligible)(Candidate {
            card,
            faceup: p.faceup,
            runner_faction: &g.runner.identity.id.card().faction,
            margin,
            tags: g.runner.tags,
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
        g.corp.discard.push(old);
    } else {
        g.corp.hand.push(old);
    }
    let mut next = g.take(incoming)?;
    g.rotate(&mut next);
    next.installed = g.serial;
    next.faceup = false;
    next.rezzed = false;
    next.runner_seen = false;
    let site = g.server_mut(&server).ok_or("Missing attacked server")?;
    if ice {
        site.ice.insert(index, next);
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

pub(super) fn apply(
    g: &mut Game,
    source: Uid,
    answer: Option<Action>,
    effect: Selection,
) -> Result<()> {
    use Action::{Answer, Select};
    match (effect, answer) {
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
        (Installed { margin }, Some(Select(uid))) => {
            let target = target(g, source).ok_or("Missing target rule")?;
            if !g
                .installed()
                .any(|p| p.uid == uid && eligible(g, target, p, margin))
            {
                return Err("Invalid installed target");
            }
            match target.destination {
                Destination::Trash => g.trash_installed(Some(Corp), uid)?,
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
        (TopOfDeck, Some(Select(uid))) => {
            let mut p = g.take(uid)?;
            g.rotate(&mut p);
            g.corp.deck.insert(0, p);
            Ok(())
        }
        (TrashForNet(n), Some(Select(uid))) => {
            g.trash(uid)?;
            // Trashing from HQ puts the card facedown into Archives.
            g.corp
                .discard
                .last_mut()
                .ok_or("Missing discarded card")?
                .faceup = false;
            g.damage(n.into(), trace7_cards::behavior::Damage::Net)
        }
        (AdvanceRoot, Some(Select(uid))) => {
            g.piece_mut(uid)
                .ok_or("Missing installed card")?
                .advancement += 1;
            Ok(())
        }
        (_, None) => {
            let mut choices = Vec::new();
            options(g, source, effect, &mut choices);
            if choices.is_empty()
                || (choices == [Answer(false)] && !g.manual_windows[Corp as usize])
            {
                return Ok(());
            }
            g.ask(Corp, Corp, source, rule(effect))
        }
        (_, Some(Answer(false))) => Ok(()),
        _ => Err("Invalid Corp choice"),
    }
}
