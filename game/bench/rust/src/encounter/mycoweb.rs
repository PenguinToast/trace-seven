//! Standalone subroutine targets are physical ice. Firing their text does not
//! advance the Runner or mark a row on the borrowed copy as resolved.
use super::*;
use crate::servers;

#[derive(Clone, Copy, Debug)]
pub(super) enum State {
    Rez(Site),
    Copy(Site, u8),
    Row(Site),
    Draw(Site, usize),
}

fn rows(p: &Installed) -> u8 {
    match card(p.id).id.as_str() {
        "envelopment" => p.power.saturating_add(1),
        "echo" => p.power,
        _ => card(p.id).printed.rows,
    }
}

impl State {
    pub(super) fn focus(self, g: &Game) -> Option<Value> {
        let site = match self {
            Self::Rez(s) | Self::Copy(s, _) | Self::Row(s) | Self::Draw(s, _) => s,
        };
        if site == current(g).site {
            return None;
        }
        Some(standalone_focus(g, site))
    }

    fn targets(self, g: &Game) -> impl Iterator<Item = Action> + '_ {
        g.servers.iter().flat_map(move |s| {
            s.ice.iter().enumerate().filter_map(move |(i, p)| {
                let site = (s.id, true, i);
                let target = match self {
                    Self::Rez(_) => !p.rezzed,
                    Self::Copy(source, row) => {
                        let name = if row == 2 { "sentry" } else { "code gate" };
                        let ty = if site == current(g).site {
                            crate::rig::programs::ice_type(g, p.id, name)
                        } else {
                            subtype(p.id, name)
                                || p.extra.lycian_types & (if row == 2 { 4 } else { 2 }) != 0
                                || crate::rig::hosts::attached(g, site, "chromatophores")
                        };
                        p.rezzed && ty && (row == 2 || site != source) && rows(p) > 0
                    }
                    _ => false,
                };
                target.then_some(Action {
                    kind: "select",
                    site: Some(site),
                    id: Some(p.id),
                    ..Default::default()
                })
            })
        })
    }

    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        let a = Action {
            kind: "choice",
            ..Default::default()
        };
        if matches!(self, Self::Draw(..)) {
            out.extend([true, false].map(|answer| Action {
                purpose: Some("draw"),
                answer: Some(answer),
                ..a
            }));
            return;
        }
        if let Self::Row(site) = self {
            out.extend((0..rows(g.servers.get(site).unwrap())).map(|i| Action {
                purpose: Some("fireSub"),
                contribution: Some(i.into()),
                ..a
            }));
            return;
        }
        out.extend(self.targets(g));
        if matches!(self, Self::Rez(_)) {
            out.push(Action {
                mode: Some("decline"),
                ..a
            })
        }
    }

    pub(super) fn choose(self, g: &mut Game, a: Action) -> Result<bool, &'static str> {
        match self {
            Self::Rez(_) => {
                if let Some(site) = a.site {
                    let id = g.servers.get(site).unwrap().id;
                    let discount = 2 + servers::roots::vovo_discount(g, site.0, true);
                    let tax = if g.resolving.is_some_and(|id| card(id).id == "tread_lightly") {
                        3
                    } else {
                        0
                    };
                    let Some(cost) = servers::ice_fee(g, id, tax - discount) else {
                        return Ok(false);
                    };
                    servers::check_ice_rez(g, id)?;
                    if cost > g.credits[0]
                        || cost > 0 && servers::roots::grid_funds(g, site.0) > 0
                        || matches!(
                            card(id).id.as_str(),
                            "rime" | "ping" | "pulse" | "ivik" | "lycian_multi_munition"
                        )
                    {
                        return Err("Unsupported Mycoweb funding or mid-encounter change");
                    }
                    g.credits[0] -= cost;
                    g.servers.get_mut(site).unwrap().rezzed = true;
                    servers::after_ice_rez(g, site)?;
                    if g.phase != Phase::EncounterIce || g.servers.rez_offer.is_some() {
                        return Err("Unsupported nested Mycoweb rez choice");
                    }
                }
            }
            Self::Copy(..) => {
                ask(
                    g,
                    Pending::Printed(printed::Prompt::Mycoweb(Self::Row(a.site.unwrap()))),
                )?;
                return Ok(true);
            }
            Self::Draw(_, count) => {
                if a.answer == Some(true) && !crate::effects::draw_corp(g, count) {
                    return Ok(true);
                }
            }
            Self::Row(site) => {
                if g.effect.pending_fire {
                    return Err("Unsupported Raindrops copied subroutine");
                }
                let i = a.contribution.unwrap() as u8;
                let name = card(g.servers.get(site).unwrap().id).id.as_str();
                if name == "mycoweb" {
                    return begin(g, site, i);
                }
                let draw = match (name, i) {
                    ("sleipnir" | "piranhas", 0) => 1,
                    ("unsmiling_tsarevna", 2) => 2,
                    ("flywheel", 0 | 1) => {
                        g.credits[0] += 1;
                        1
                    }
                    _ => 0,
                };
                if draw > 0 {
                    let state = Self::Draw(site, draw);
                    ask(g, Pending::Printed(printed::Prompt::Mycoweb(state)))?;
                    return Ok(true);
                }
                let row =
                    zato::Arrow::printed(name, i).ok_or("Unsupported copied Mycoweb subroutine")?;
                if row.fire(g) {
                    crate::rig::Stop::Fire.attempt(g)?;
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}

pub(super) fn begin(g: &mut Game, source: Site, row: u8) -> Result<bool, &'static str> {
    let state = match row {
        0 if g.discard[0].iter().any(|&id| card(id).kind == Kind::Ice) => {
            if source != current(g).site {
                return Err("Unsupported copied Mycoweb install");
            }
            ask(g, Pending::Install)?;
            return Ok(true);
        }
        1 => State::Rez(source),
        2 | 3 => State::Copy(source, row),
        _ => return Ok(false),
    };
    if state.targets(g).next().is_none() {
        return Ok(false);
    }
    ask(g, Pending::Printed(printed::Prompt::Mycoweb(state)))?;
    Ok(true)
}
