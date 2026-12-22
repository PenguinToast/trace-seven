//! Reserve a decision only after eligibility has been checked against the
//! current board. Store copy ids, never menu positions, in continuations.
use super::*;
use crate::{
    Server,
    Side::Runner,
    corp::{Replacement, install::fits},
    run::{self, Window},
};
use trace7_cards::{
    CampaignEffect::{self, *},
    Modifier,
};

const fn rule(effect: CampaignEffect) -> Effect {
    Effect::Corp(Campaign(effect))
}

pub(crate) fn installed(g: &mut Game, uid: Uid, server: &str) -> Result<()> {
    let id = &mut g.corp.identity;
    if !run::central(server)
        && id.used != Some(g.serial)
        && definition(id.id).is_some_and(|d| d.modifiers.contains(&Modifier::SecondRemoteInstall))
    {
        id.used = Some(g.serial);
        let identity = id.uid;
        g.effects(Corp, identity, &[rule(SecondInstall(uid))])?;
    }
    Ok(())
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

pub(super) fn options(g: &Game, source: Uid, effect: CampaignEffect, out: &mut Vec<Action>) {
    match effect {
        SecondInstall(uid) => {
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
        SwapIn(uid) => {
            if let (Some(site), Some(p)) = (attacked(g), g.piece(uid)) {
                out.extend(
                    g.corp
                        .hand
                        .iter()
                        .filter(|q| replacement(site, p, q))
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

fn swap(g: &mut Game, source: Uid, outgoing: Uid, incoming: Uid) -> Result<()> {
    // The incoming card occupies the same slot without changing the number
    // of ice left to pass. Uninstalling disposes of any hosted programs.
    let site = attacked(g).ok_or("Missing attacked server")?;
    let ice = g
        .piece(outgoing)
        .is_some_and(|p| p.id.card().kind == Kind::Ice);
    let row = if ice { &site.ice } else { &site.root };
    let index = row
        .iter()
        .position(|p| p.uid == outgoing)
        .ok_or("Missing swap target")?;
    let server = site.id.clone();
    let mut old = g.detach(outgoing)?;
    old.rezzed = false;
    old.faceup = false;
    g.rotate(&mut old);
    g.corp.hand.push(old);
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
    // Nested install reactions resolve before the Runner's jack-out prompt.
    g.effects(
        Corp,
        source,
        &[rule(JackOut {
            ice,
            position: index + 1,
        })],
    )?;
    g.installed_hq = true;
    installed(g, incoming, &server)?;
    g.trigger(incoming, Event::Installed)
}

pub(super) fn apply(
    g: &mut Game,
    source: Uid,
    answer: Option<Action>,
    effect: CampaignEffect,
) -> Result<()> {
    use Action::{Answer, Select};
    match (effect, answer) {
        (AdvanceForLoss(_), None) if !g.piece(source).is_some_and(|p| p.advancement > 0) => Ok(()),
        (AdvanceForLoss(n), Some(Answer(true))) => {
            g.piece_mut(source).ok_or("Missing ice")?.advancement -= 1;
            g.runner.credits = (g.runner.credits - n).max(0);
            Ok(())
        }
        (SecondInstall(uid), Some(Select(next))) => {
            let site = other_remote(g, uid)
                .ok_or("Missing alternate server")?
                .to_owned();
            let turn = g.serial;
            g.piece_mut(next)
                .ok_or("Missing install target")?
                .cannot_score = Some(turn);
            g.install_corp(next, site, 0)
        }
        (Swap, Some(Select(uid))) => g.ask(Corp, Corp, source, rule(SwapIn(uid))),
        (SwapIn(old), Some(Select(next))) => swap(g, source, old, next),
        (JackOut { .. }, None) => g.ask(Runner, Corp, source, rule(effect)),
        (JackOut { .. }, Some(Answer(true))) => run::finish(g),
        (ChooseIncomeOrDamage { gain, draw, .. }, Some(Answer(true))) => g.effects(
            Corp,
            source,
            &[Effect::Gain(gain), Effect::Draw(draw), rule(TopOfDeck)],
        ),
        (ChooseIncomeOrDamage { cap, .. }, Some(Answer(false))) => g.damage(
            usize::from(g.runner.tags.min(cap)),
            trace7_cards::behavior::Damage::Net,
        ),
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
