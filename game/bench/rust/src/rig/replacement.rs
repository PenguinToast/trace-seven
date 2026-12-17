//! Installed run sources replace the breach only after success triggers.
use super::*;

pub(crate) fn launch(g: &mut Game) -> Result<(), &'static str> {
    if !g.rig.eru_cost || g.run.is_some() || g.rig.run_source.is_none() {
        return Err("Unsupported interrupted Eru run source");
    }
    g.side = Side::Runner;
    crate::run::initiate(
        g,
        Action {
            kind: "run",
            server: Some("archives"),
            ..Default::default()
        },
    )
}

pub(crate) fn begin(g: &mut Game) -> Result<bool, &'static str> {
    let Some(i) = g.rig.run_source else {
        return Ok(false);
    };
    if muted(g, i) {
        return Ok(false);
    }
    let r = g.run.as_mut().unwrap();
    match (card(g.rig.pieces[i].id).id.as_str(), r.server) {
        ("eru_ayase_pessoa", "archives") | ("beatriz_friere_gonzalez", "hq") => {
            // Beatriz grants her bonus as part of the replacement, before
            // any actual breach reactions are matched. Eru listens later.
            if r.server == "hq" {
                r.central += 1;
            }
            r.breach_server = Some("rd");
            r.roots.clear();
            let rd = g.servers.iter().find(|s| s.id == "rd").unwrap();
            r.roots.extend(0..rd.root.len());
            crate::effects::breach::begin(g)?;
        }
        ("stargate", "rd") => {
            if g.deal.corp.deck.is_empty() {
                crate::run::finish(g);
            } else {
                g.phase = Phase::RigChoice;
                g.side = Side::Runner;
                g.rig.stargate = Some(i);
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub(super) fn prints(g: &Game) -> impl Iterator<Item = Action> + '_ {
    g.deal
        .corp
        .deck
        .iter()
        .take(3)
        .enumerate()
        .map(|(i, &id)| Action {
            kind: "choice",
            id: Some(id),
            deck_position: Some(i + 1),
            ..Default::default()
        })
}

pub(super) fn trash(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let slot = prints(g)
        .position(|p| p == a)
        .ok_or("Invalid Stargate position")?;
    let id = g.deal.corp.deck.remove(slot);
    g.rig.stargate = None;
    g.rig.trashed = true;
    crate::identity::runner_trash(g)?;
    g.archive(id, true);
    crate::run::finish(g);
    Ok(())
}
