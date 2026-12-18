//! Installed run sources replace the breach only after success triggers.
use super::*;
use crate::reactions::{self, ReplaceBreach::*, Source, Window, triggers};

pub(crate) fn launch(g: &mut Game) -> Result<(), &'static str> {
    if !g.rig.eru_cost || g.run.is_some() || g.rig.run_source.is_none() {
        return Err("Unsupported interrupted Eru run source");
    }
    g.rig.eru_cost = false;
    g.side = Side::Runner;
    request_run(g, "archives")
}

/// Snapshot rig order first, followed by the resolving run event. Reaching
/// R&D via a replacement is a breach, not another successful run there.
pub(crate) fn begin(g: &mut Game) -> Result<(), &'static str> {
    let server = g.run.as_ref().ok_or("Missing run to replace")?.server;
    let mut w = Window::new(
        "replaceBreach",
        Phase::Trigger,
        crate::effects::breach::begin,
    );
    for (i, p) in g.rig.active(g.serial) {
        let own = g.rig.run_source == Some(i);
        let matched = match triggers(p.id).on_replace_breach {
            None => continue,
            Some(Cataloguer) => server == "rd" && p.power.unwrap_or(0) > 0,
            Some(Stargate) => own && server == "rd",
            Some(Eru) => own && server == "archives",
            Some(Beatriz) => own && server == "hq",
            _ => return Err("Unexpected installed breach replacement"),
        };
        if matched {
            w.push(Source::rig(g, i)?, "replaceBreach", resolve);
        }
    }
    if let Some(rule) = g.resolving.and_then(|id| triggers(id).on_replace_breach) {
        let matched = match rule {
            Burner | Chastushka => server == "hq",
            Khusyuk => server == "rd",
            Pinhole => true,
            Privileged => server == "archives",
            _ => return Err("Unexpected event breach replacement"),
        };
        if matched {
            w.push(Source::event(g)?, "replaceBreach", resolve);
        }
    }
    w.start(g)
}

pub(super) fn commit(g: &mut Game) -> Result<(), &'static str> {
    reactions::replace(g, "replaceBreach")?;
    g.phase = Phase::ApproachServer;
    Ok(())
}

fn resolve(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let rule =
        a.id.and_then(|id| triggers(id).on_replace_breach)
            .ok_or("Missing breach replacement")?;
    let slot = || a.rig.ok_or("Missing replacement installation");
    if rule == Cataloguer {
        return breach_tools::reorder(g, slot()?);
    }
    commit(g)?;
    match rule {
        Eru | Beatriz => {
            let r = g.run.as_mut().ok_or("Missing run for R&D breach")?;
            if rule == Beatriz {
                r.central += 1;
            }
            r.breach_server = Some("rd");
            r.roots.clear();
            let rd = g.servers.iter().find(|s| s.id == "rd").unwrap();
            r.roots.extend(0..rd.root.len());
            crate::effects::breach::begin(g)
        }
        Stargate => {
            if g.deal.corp.deck.is_empty() {
                crate::run::finish(g);
            } else {
                g.phase = Phase::RigChoice;
                g.rig.stargate = Some(slot()?);
            }
            Ok(())
        }
        Cataloguer => unreachable!(),
        Pinhole => crate::run::pinhole(g),
        _ => crate::effects::before_breach(g, rule),
    }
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
