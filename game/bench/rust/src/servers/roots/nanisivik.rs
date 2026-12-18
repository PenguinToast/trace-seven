//! The public trigger is ordered even when no facedown ice is eligible.
//! Only the Corp gets a list of candidates, until a card is turned faceup.
use super::*;
use crate::encounter::zato::Arrow;

fn candidates(g: &Game) -> impl Iterator<Item = (usize, CardId)> + '_ {
    g.discard[0]
        .iter()
        .zip(&g.archives_public)
        .enumerate()
        .filter_map(|(i, (&id, &seen))| (!seen && card(id).kind == Kind::Ice).then_some((i, id)))
}

pub(super) fn offer(g: &mut Game, site: Site) -> Result<(), &'static str> {
    if candidates(g).next().is_none() {
        return crate::reactions::resume(g);
    }
    Prompt {
        site: Some(site),
        id: g.servers.get(site).ok_or("Missing Nanisivik Grid")?.id,
        resume: Phase::ApproachServer,
        step: Step::Nanisivik,
        first: None,
    }
    .open(g);
    Ok(())
}

pub(super) fn choices(g: &Game, p: Prompt, out: &mut Vec<Action>) {
    if p.first.is_some() {
        out.extend((0..card(p.id).printed.rows).map(|n| Action {
            kind: "choice",
            contribution: Some(i16::from(n)),
            purpose: Some("fireSub"),
            ..Default::default()
        }));
    } else {
        out.extend(candidates(g).map(|(i, id)| Action {
            kind: "select",
            archives: Some(i),
            id: Some(id),
            ..Default::default()
        }));
        out.push(Action {
            kind: "choice",
            mode: Some("decline"),
            ..Default::default()
        });
    }
}

pub(super) fn answer(g: &mut Game, p: Prompt, a: Action) -> Result<(), &'static str> {
    p.restore(g);
    g.side = Side::Runner;
    if let Some(i) = a.archives {
        let id = g.discard[0][i];
        crate::identity::reveal(g);
        g.archives_public[i] = true;
        if card(id).printed.rows > 0 {
            Prompt {
                site: None,
                first: Some(i),
                id,
                ..p
            }
            .open(g);
            return Ok(());
        }
    } else if let Some(row) = a.contribution {
        let name = card(p.id).id.as_str();
        if g.resolving
            .is_some_and(|id| card(id).id == "raindrops_cut_stone")
        {
            return Err("Unsupported Raindrops during Nanisivik Grid");
        }
        if g.resolving.is_some_and(|id| card(id).id == "take_a_dive") {
            g.effect.power = 1;
        }
        if super::detached::supports(name, row as u8) {
            return super::detached::start(g, p.id, row as u8, Phase::ApproachServer);
        }
        let end = if (name, row) == ("whitespace", 1) {
            g.run.as_mut().unwrap().fired_subroutine = true;
            g.credits[1] <= 6
        } else {
            Arrow::printed(name, row as u8)
                .ok_or("Unsupported Nanisivik Grid subroutine")?
                .fire(g)
        };
        if end {
            return crate::rig::Stop::Toll.attempt(g);
        }
    }
    crate::reactions::resume(g)
}
