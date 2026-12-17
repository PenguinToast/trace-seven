//! Ablative Barrier installs elsewhere during rez. Reserve the original
//! physical copy until destination and replacement choices have finished.
use super::*;
use crate::catalog::Kind;
use crate::servers;

fn source(g: &Game, (archives, i): (bool, usize)) -> Action {
    let id = if archives {
        g.discard[0][i]
    } else {
        g.deal.corp.hand[i]
    };
    Action {
        id: Some(id),
        credit_cost: (card(id).kind != Kind::Ice).then_some(0),
        archives: archives.then_some(i),
        hand: (!archives).then_some(i),
        purpose: Some("install"),
        kind: "select",
        ..Default::default()
    }
}

pub(super) fn focus(g: &Game, slot: (bool, usize)) -> Value {
    let mut face = serde_json::json!({"id":card(source(g,slot).id.unwrap()).id});
    if slot.0 && !g.archives_public[slot.1] {
        face["facedown"] = true.into();
    }
    face
}

fn destinations(g: &Game, site: Site, pick: Action, out: &mut Vec<Action>) {
    let mut targets = Vec::new();
    servers::quotes(
        g,
        Action {
            kind: "choice",
            id: pick.id,
            purpose: Some("install"),
            ..Default::default()
        },
        &mut targets,
    );
    out.extend(
        targets
            .into_iter()
            .filter(|a| a.server != Some(site.0))
            .map(|a| Action { id: None, ..a }),
    );
}

pub(super) fn options(g: &Game, site: Site, out: &mut Vec<Action>) {
    if let Some(slot) = g.servers.barrier_source {
        return destinations(g, site, source(g, slot), out);
    }
    for (archives, row) in [(false, &g.deal.corp.hand), (true, &g.discard[0])] {
        for (i, &id) in row.iter().enumerate() {
            if card(id).kind != Kind::Agenda && servers::can_install(g, id) {
                out.push(source(g, (archives, i)));
            }
        }
    }
    out.push(Action {
        kind: "choice",
        purpose: Some("install"),
        mode: Some("decline"),
        ..Default::default()
    });
}

// Keep the rez suspended until the entire install (including replacements,
// Grid and Shelter) finishes. Breach installs retain their access-specific
// continuation and restrictions.
pub(crate) fn install_parent(g: &Game) -> Option<Phase> {
    g.servers.rez_resume.filter(|phase| {
        g.servers.barrier_source.is_some()
            && matches!(phase, Phase::Initiation | Phase::ApproachIce)
    })
}

pub(super) fn choose(g: &mut Game, site: Site, a: Action) -> Result<(), &'static str> {
    if let Some(slot) = g.servers.barrier_source {
        let pick = source(g, slot);
        if (g.phase == Phase::Agenda || g.servers.rez_resume == Some(Phase::Agenda))
            && let Some(r) = &mut g.run
        {
            if r.server == "hq" && r.central > 0 && pick.hand.is_some() {
                return Err("Unsupported HQ multiaccess during Ablative Barrier install");
            }
            if r.server == "archives"
                && let Some(i) = pick.archives
            {
                // Update the pending copies but preserve the stolen agenda's
                // count through any remaining reactions (e.g. Poétrï).
                r.remaining.retain(|&j| j != i);
                for j in &mut r.remaining {
                    if *j > i {
                        *j -= 1;
                    }
                }
            }
        }
        let framed = install_parent(g).is_some();
        servers::install(
            g,
            Action {
                server: a.server,
                credit_cost: a.credit_cost,
                ..pick
            },
        )?;
        if framed {
            return Ok(());
        }
    } else if let Some(i) = a.archives.or(a.hand) {
        let mut targets = Vec::new();
        destinations(g, site, a, &mut targets);
        if !targets.is_empty() {
            g.servers.barrier_source = Some((a.archives.is_some(), i));
            return Ok(());
        }
    }
    resume(g)
}

pub(crate) fn resume(g: &mut Game) -> Result<(), &'static str> {
    if g.phase == Phase::Replace {
        return Ok(());
    }
    if !matches!(g.phase, Phase::IceRez | Phase::Response | Phase::Agenda) {
        return Err("Unsupported reaction to Ablative Barrier installation");
    }
    g.servers.barrier_source = None;
    if g.servers.rez_resume.is_some() {
        return super::finish_ice_prompt(g);
    }
    g.servers.rez_offer = None;
    g.side = Side::Corp;
    g.phase = if g.servers.agenda.is_some() {
        Phase::Agenda
    } else {
        Phase::ApproachIce
    };
    // The installation is complete, including any replacements. Defer
    // returning priority to the Corp until the active Runner has reacted.
    if g.phase == Phase::ApproachIce {
        crate::rig::resources::during_approach(g)?;
    }
    Ok(())
}
