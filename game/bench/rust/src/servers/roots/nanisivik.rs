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
        crate::encounter::begin_fire(g)?;
        if g.resolving.is_some_and(|id| card(id).id == "take_a_dive") {
            g.effect.power = 1;
        }
        if super::detached::supports(name, row as u8) {
            return super::detached::start(g, p.id, row as u8, Phase::ApproachServer);
        }
        if (name, row) == ("envelopment", 0) {
            // In Archives there is no power, so only the self-trash row
            // remains. Even a discard-to-discard trash moves the revealed
            // copy to the end. It was neither installed nor rezzed.
            let i = p.first.ok_or("Missing archived ice")?;
            if g.discard[0].get(i) != Some(&p.id) || g.archives_public.get(i) != Some(&true) {
                return Err("Missing revealed ice in Archives");
            }
            g.run
                .as_mut()
                .ok_or("Missing standalone run")?
                .fired_subroutine = true;
            g.reactions
                .remove_archive(&mut g.archives_public, g.run.as_mut(), i);
            g.discard[0].remove(i);
            g.archive(p.id, true);
            return super::detached::finish(g, p.resume);
        }
        if Arrow::printed(name, row as u8)
            .ok_or("Unsupported Nanisivik Grid subroutine")?
            .fire(g)
        {
            return crate::rig::Stop::Toll.attempt(g);
        }
        crate::encounter::complete_fire(g)?;
    }
    crate::reactions::resume(g)
}
