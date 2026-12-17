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
    echo: Option<Site>,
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
    let printed = intrinsic(g, ice);
    let (echo, multiple) = {
        let mut listeners = roots::echo_listeners(g);
        (listeners.next(), listeners.next().is_some())
    };
    // The Grid watches the attacked server, not the location of the new
    // ice. Send a Message may rez it anywhere during a breach. The agenda
    // can own a single Grid prompt, but not a second trigger queue.
    let message = g.phase == Phase::Agenda
        && g.servers
            .agenda_id()
            .is_some_and(|id| card(id).id == "send_a_message")
        && !printed
        && echo.is_none()
        && g.servers.rez_offer.is_none();
    if !(message || (g.phase == Phase::ApproachIce && ice.0 == run.server))
        || run.brasilia.is_some()
        || roots::active(g, None, "working_prototype")
        || roots::active(g, None, "cybersand_harvester")
        || crate::rig::hosts::attached(g, ice, "saci")
        || multiple
        || (printed && echo.is_some())
    {
        return Err("Unsupported simultaneous Brasilia rez effects");
    }
    let state = State {
        grid,
        ice,
        echo,
        step: Step::Order,
    };
    if printed {
        if card(id).id == "stavka"
            || (card(id).id == "ablative_barrier" && g.points.iter().any(|&n| n >= 3))
        {
            return Err("Unsupported installation change during Brasilia ordering");
        }
        state.open(g);
    } else {
        super::on_rez(g, ice)?;
        if echo.is_some() {
            state.open(g);
        } else {
            state.boost(g, false)?;
        }
    }
    Ok(true)
}

pub(crate) fn intrinsic(g: &Game, ice: Site) -> bool {
    !crate::rig::hosts::attached(g, ice, "hush")
        && matches!(
            card(g.servers.get(ice).unwrap().id).id.as_str(),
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
            | "logjam"
            // Threat gates the effect when it resolves. Its trigger
            // participates in manual order even with no active threat.
            | "ablative_barrier"
        )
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
        if g.phase == Phase::Agenda {
            g.servers.rez_offer = Some(self.ice);
        } else {
            g.phase = Phase::IceRez;
        }
        g.side = Side::Corp;
    }

    fn other_trigger(self, g: &mut Game) -> Result<(), &'static str> {
        if let Some(echo) = self.echo {
            // The Grid can derez Echo before its reaction. Only a
            // harmonic target actually adds power.
            if g.servers.get(echo).is_some_and(|p| p.rezzed)
                && card(g.servers.get(self.ice).unwrap().id)
                    .subtypes
                    .iter()
                    .any(|t| t == "harmonic")
            {
                super::harmonic::charge(g, echo)?;
            }
            return Ok(());
        }
        super::on_rez(g, self.ice)
    }

    fn boost(mut self, g: &mut Game, then_ice: bool) -> Result<(), &'static str> {
        if self.targets(g).next().is_some() {
            self.step = Step::Boost { then_ice };
            self.open(g);
        } else if then_ice {
            self.other_trigger(g)?;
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
            let mut sites = [self.echo.unwrap_or(self.ice), self.grid];
            if self.echo.is_some() {
                // A printed trigger is always first. Two external listeners
                // instead follow active card order (ice before root).
                sites.sort_by_key(|s| (g.servers.iter().position(|x| x.id == s.0), !s.1, s.2));
            }
            out.extend(sites.map(|site| Action {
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
        if g.phase == Phase::Agenda {
            g.servers.rez_offer = None;
        } else {
            g.phase = Phase::ApproachIce;
        }
        match self.step {
            Step::Order if a.site == Some(self.grid) => self.boost(g, true),
            Step::Order => {
                g.run.as_mut().unwrap().brasilia = Some(State {
                    step: Step::Waiting,
                    ..self
                });
                self.other_trigger(g)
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
                    self.other_trigger(g)?;
                }
                Ok(())
            }
            Step::Waiting => Err("Invalid Brasilia continuation"),
        }
    }
}
