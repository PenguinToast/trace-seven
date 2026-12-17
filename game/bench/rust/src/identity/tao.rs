//! Tao selects by public position. Attachments travel with the physical ice,
//! even if its printed identity was never visible to the Runner.
use crate::catalog::Side;
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
use crate::servers::Site;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Swap {
    first: Option<Site>,
    resume: Phase,
    stolen: Option<CardId>,
}

pub(crate) fn offer(g: &mut Game, stolen: Option<CardId>) -> bool {
    if super::runner(g) != "tao_salonga_telepresence_magician" || g.servers.ice_count() < 2 {
        return false;
    }
    g.identity.swap = Some(Swap {
        first: None,
        resume: g.phase,
        stolen,
    });
    if let Some(r) = &mut g.run {
        r.stolen_focus = stolen;
    }
    g.side = Side::Runner;
    g.phase = Phase::Identity;
    true
}

pub(super) fn menu(g: &Game, swap: Swap, out: &mut Vec<Action>) {
    for s in g.servers.iter() {
        for (i, p) in s.ice.iter().enumerate() {
            let site = (s.id, true, i);
            if Some(site) != swap.first {
                out.push(Action {
                    kind: "select",
                    site: Some(site),
                    id: p.rezzed.then_some(p.id),
                    ..Default::default()
                });
            }
        }
    }
    if swap.first.is_none() {
        out.push(Action {
            kind: "choice",
            mode: Some("decline"),
            ..Default::default()
        });
    }
}

pub(super) fn apply(g: &mut Game, mut swap: Swap, a: Action) -> Result<(), &'static str> {
    if let Some(site) = a.site {
        if !site.1 || g.servers.get(site).is_none() || swap.first == Some(site) {
            return Err("Invalid swap target");
        }
        let Some(first) = swap.first else {
            swap.first = Some(site);
            g.identity.swap = Some(swap);
            return Ok(());
        };
        let first_card = g.servers.get(first).unwrap().clone();
        let second_card = g.servers.get(site).unwrap().clone();
        *g.servers.get_mut(first).unwrap() = second_card;
        *g.servers.get_mut(site).unwrap() = first_card;
        for p in &mut g.rig.pieces {
            if p.host == Some(site) {
                p.host = Some(first)
            } else if p.host == Some(first) {
                p.host = Some(site)
            }
        }
    } else if swap.first.is_some() || a.mode != Some("decline") {
        return Err("Missing second swap target");
    }
    g.identity.swap = None;
    g.phase = swap.resume;
    if let Some(id) = swap.stolen {
        g.run.as_mut().unwrap().stolen_focus = None;
        return crate::run::corp_reactions(g, id);
    }
    g.side = Side::Corp;
    Ok(())
}
