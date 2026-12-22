//! Window of Opportunity tracks the actual derezzed card. Its server slot
//! can move or be reused before the Runner leaves the run.
use super::*;
use crate::servers::{self, Site};

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug)]
pub(super) enum Choice {
    Derez,
    Rez(
        #[cfg_attr(
            feature = "checkpoint",
            serde(deserialize_with = "crate::checkpoint::site")
        )]
        Site,
    ),
}

fn targets(g: &Game) -> impl Iterator<Item = Action> + '_ {
    let server = g.run.as_ref().unwrap().server;
    g.servers
        .iter()
        .filter(move |s| s.id == server)
        .flat_map(move |s| {
            s.ice
                .iter()
                .enumerate()
                .filter(|(_, ice)| ice.rezzed)
                .map(move |(index, ice)| Action {
                    kind: "select",
                    id: Some(ice.id),
                    site: Some((server, true, index)),
                    purpose: Some("derez"),
                    ..Action::default()
                })
        })
}

pub(super) fn start(g: &mut Game) {
    if targets(g).next().is_some() {
        g.rig.window = Some(Choice::Derez);
        g.phase = Phase::RigChoice;
    }
}

pub(super) fn end(g: &mut Game) -> bool {
    let Some(instance) = g.run.as_ref().and_then(|r| r.window_target) else {
        return false;
    };
    let live = g.servers.iter().find_map(|s| {
        s.ice
            .iter()
            .position(|ice| ice.instance == instance && !ice.rezzed)
            .map(|i| (s.id, true, i))
    });
    let Some(site) = live else { return false };
    g.rig.window = Some(Choice::Rez(site));
    g.side = Side::Corp;
    g.phase = Phase::RigChoice;
    true
}

impl Choice {
    pub(super) fn focus(self, g: &Game) -> Option<CardId> {
        match self {
            Self::Derez => None,
            Self::Rez(_) => g.resolving,
        }
    }

    pub(super) fn choices(self, g: &Game, out: &mut Vec<Action>) {
        match self {
            Self::Derez => out.extend(targets(g)),
            Self::Rez(_) => out.extend([true, false].map(|answer| Action {
                kind: "choice",
                answer: Some(answer),
                ..Action::default()
            })),
        }
    }

    pub(super) fn resolve(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        g.rig.window = None;
        match self {
            Self::Derez => {
                let site = a.site.ok_or("Missing Window ice")?;
                let ice = g.servers.get_mut(site).ok_or("Missing Window ice")?;
                let r = g.run.as_mut().ok_or("Missing Window run")?;
                if !site.1 || r.server != site.0 || !ice.rezzed {
                    return Err("Invalid Window target");
                }
                ice.derez();
                ice.seen = true;
                r.window_target = Some(ice.instance);
                hosts::saci(g, site);
                g.phase = Phase::Initiation;
                Ok(())
            }
            Self::Rez(site) => {
                g.phase = Phase::Trigger;
                if a.answer.ok_or("Missing Window rez decision")? {
                    let ice = g.servers.get(site).ok_or("Missing Window target")?;
                    if ice.rezzed
                        || g.run.as_ref().and_then(|r| r.window_target) != Some(ice.instance)
                    {
                        return Err("Changed Window target");
                    }
                    if !servers::ice_rez_condition(g, ice.id) {
                        return Err("Unsupported restricted Window rez");
                    }
                    servers::check_ice_rez(g, ice.id)?;
                    g.servers.get_mut(site).unwrap().rezzed = true;
                    servers::after_ice_rez(g, site)?;
                    if g.phase != Phase::Trigger || g.servers.rez_offer.is_some() {
                        return Err("Unsupported nested run-end rez effect");
                    }
                }
                g.side = Side::Runner;
                crate::run::finish(g);
                Ok(())
            }
        }
    }
}
