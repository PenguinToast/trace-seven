//! A Grid and the ice being rezzed are separate Corp reactions. Resolve
//! them in the chosen order, even when a reaction has no eligible target.
use super::*;
use crate::servers::roots;

const GRID: &str = "brasilia_government_grid";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    Order,
    Boost { then_ice: bool },
    Waiting,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct State {
    grid: Site,
    ice: Site,
    step: Step,
}

pub(super) fn prompt(g: &Game) -> Option<State> {
    g.run.as_ref()?.brasilia.filter(|p| p.step != Step::Waiting)
}

pub(crate) fn offer(g: &mut Game, ice: Site) -> Result<bool, &'static str> {
    let Some(run) = &g.run else { return Ok(false) };
    let grid = {
        let mut grids = roots::sources(g).filter(|(site, p)| {
            site.0 == run.server && card(p.id).id == GRID && p.extra.brasilia != Some(g.serial)
        });
        let Some((grid, _)) = grids.next() else {
            return Ok(false);
        };
        if grids.next().is_some() {
            return Err("Unsupported multiple Brasilia triggers");
        }
        grid
    };
    let id = g.servers.get(ice).unwrap().id;
    if g.phase != Phase::ApproachIce
        || ice.0 != run.server
        || run.brasilia.is_some()
        || roots::active(g, None, "working_prototype")
        || roots::active(g, None, "cybersand_harvester")
        || crate::rig::hosts::attached(g, ice, "saci")
        || (card(id).subtypes.iter().any(|t| t == "harmonic")
            && g.servers
                .iter()
                .any(|s| s.ice.iter().any(|p| p.rezzed && card(p.id).id == "echo")))
    {
        return Err("Unsupported simultaneous Brasilia rez effects");
    }
    let state = State {
        grid,
        ice,
        step: Step::Order,
    };
    if intrinsic(g, ice) {
        if matches!(card(id).id.as_str(), "stavka" | "ablative_barrier") {
            return Err("Unsupported installation change during Brasilia ordering");
        }
        state.open(g);
    } else {
        super::on_rez(g, ice)?;
        state.boost(g, false)?;
    }
    Ok(true)
}

pub(super) fn intrinsic(g: &Game, ice: Site) -> bool {
    !crate::rig::hosts::attached(g, ice, "hush")
        && match card(g.servers.get(ice).unwrap().id).id.as_str() {
            "trebuchet"
            | "hakarl_1_0"
            | "wave"
            | "anemone"
            | "envelopment"
            | "stavka"
            | "pulse"
            | "hafrun"
            | "klevetnik"
            | "unsmiling_tsarevna"
            | "bumi_1_0"
            | "flyswatter"
            | "grubber"
            | "ping"
            | "lycian_multi_munition"
            | "cloud_eater"
            | "logjam" => true,
            "ablative_barrier" => g.points.iter().any(|&n| n >= 3),
            _ => false,
        }
}

pub(crate) fn resume(g: &mut Game) -> Result<(), &'static str> {
    if let Some(p) = g.run.as_ref().and_then(|r| r.brasilia)
        && p.step == Step::Waiting
    {
        g.run.as_mut().unwrap().brasilia = None;
        p.boost(g, false)?;
    }
    Ok(())
}

impl State {
    fn targets(self, g: &Game) -> impl Iterator<Item = Site> + '_ {
        g.servers.iter().flat_map(move |s| {
            s.ice.iter().enumerate().filter_map(move |(i, p)| {
                let site = (s.id, true, i);
                (p.rezzed && site != self.ice).then_some(site)
            })
        })
    }

    fn open(self, g: &mut Game) {
        g.run.as_mut().unwrap().brasilia = Some(self);
        g.phase = Phase::IceRez;
        g.side = Side::Corp;
    }

    fn boost(mut self, g: &mut Game, then_ice: bool) -> Result<(), &'static str> {
        if self.targets(g).next().is_some() {
            self.step = Step::Boost { then_ice };
            self.open(g);
        } else if then_ice {
            super::on_rez(g, self.ice)?;
        }
        Ok(())
    }

    pub(super) fn focus(self, g: &Game) -> Value {
        if self.step == Step::Order {
            Value::Null
        } else {
            g.servers
                .get(self.grid)
                .unwrap()
                .projection(self.grid.0.starts_with("remote"), None)
        }
    }

    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        if self.step == Step::Order {
            out.extend([self.ice, self.grid].map(|site| Action {
                kind: "choice",
                id: Some(g.servers.get(site).unwrap().id),
                site: Some(site),
                purpose: Some("order"),
                trigger: Some("rez"),
                ..Default::default()
            }));
        } else {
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
    }
    pub(super) fn resolve(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        g.run.as_mut().unwrap().brasilia = None;
        g.phase = Phase::ApproachIce;
        match self.step {
            Step::Order if a.site == Some(self.grid) => self.boost(g, true),
            Step::Order => {
                g.run.as_mut().unwrap().brasilia = Some(State {
                    step: Step::Waiting,
                    ..self
                });
                super::on_rez(g, self.ice)
            }
            Step::Boost { then_ice } => {
                if let Some(site) = a.site {
                    let other = g.servers.get_mut(site).unwrap();
                    other.rezzed = false;
                    other.seen = true;
                    crate::rig::hosts::saci(g, site);
                    g.servers.get_mut(self.grid).unwrap().extra.brasilia = Some(g.serial);
                    let instance = g.servers.get(self.ice).unwrap().instance;
                    g.run.as_mut().unwrap().boosted_ice.extend([instance; 3]);
                }
                if then_ice {
                    super::on_rez(g, self.ice)?;
                }
                Ok(())
            }
            Step::Waiting => Err("Invalid Brasilia continuation"),
        }
    }
}
