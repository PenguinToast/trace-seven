//! The shared rez window owns ordering and the interrupted caller. Only
//! the Grid's optional derez choice needs to survive a policy decision.
use super::*;
use crate::reactions;

#[derive(Debug, Clone, Copy)]
pub(crate) struct State {
    grid: Site,
    ice: u32,
}

pub(super) fn prompt(g: &Game) -> Option<State> {
    g.run.as_ref()?.brasilia
}

pub(crate) fn boost(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let grid = a.site.ok_or("Missing Brasilia Grid")?;
    // The rezzed piece need not still be installed. A surviving namesake
    // is a legal payment and never inherits the retired piece's bonus.
    let ice = reactions::target_instance(g)
        .ok_or("Missing Brasilia rez target")?
        .get();
    let state = State { grid, ice };
    let run = g.run.as_ref().ok_or("Missing Brasilia run")?;
    if run.brasilia.is_some() {
        return Err("Overlapping Brasilia prompts");
    }
    // Once per turn is matched when the rez occurs. A Laboratory pair
    // may already have matched twice. Only the payment choices are live.
    if state.targets(g).next().is_none() {
        reactions::restore_interrupt(g, "rez")?;
        return Ok(());
    }
    g.run.as_mut().unwrap().brasilia = Some(state);
    g.phase = Phase::IceRez;
    g.side = Side::Corp;
    Ok(())
}

impl State {
    fn targets(self, g: &Game) -> impl Iterator<Item = Site> + '_ {
        g.servers.iter().flat_map(move |s| {
            s.ice.iter().enumerate().filter_map(move |(i, p)| {
                (p.rezzed && p.instance != self.ice).then_some((s.id, true, i))
            })
        })
    }

    pub(super) fn focus(self, g: &Game) -> Value {
        g.servers
            .get(self.grid)
            .unwrap()
            .projection(self.grid.0.starts_with("remote"), None)
    }

    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        out.extend(self.targets(g).map(|site| Action {
            kind: "select",
            id: Some(g.servers.get(site).unwrap().id),
            site: Some(site),
            ..Default::default()
        }));
        out.push(Action {
            kind: "choice",
            mode: Some("decline"),
            ..Default::default()
        });
    }

    pub(super) fn resolve(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        if let Some(site) = a.site {
            if !self.targets(g).any(|s| s == site) {
                return Err("Invalid Brasilia derez target");
            }
            if let Some(e) = g.run.as_ref().and_then(|run| run.encounter.as_ref())
                && (e.site == site
                    || crate::encounter::nested(g)
                    || e.site.0 == site.0 && card(g.servers.get(site).unwrap().id).id == "rime")
            {
                return Err("Unsupported Brasilia derez affecting an active encounter");
            }
            g.servers.get_mut(self.grid).unwrap().extra.brasilia = Some(g.serial);
            let other = g.servers.get_mut(site).unwrap();
            other.derez();
            other.seen = true;
            return crate::rig::hosts::after_derez(g, site, |g| {
                let run = g.run.as_mut().unwrap();
                let state = run.brasilia.take().ok_or("Missing Brasilia payment")?;
                run.boosted_ice.extend([state.ice; 3]);
                reactions::restore_interrupt(g, "rez")?;
                Ok(())
            });
        }
        g.run.as_mut().unwrap().brasilia = None;
        reactions::restore_interrupt(g, "rez")?;
        Ok(())
    }
}
