//! Standalone subroutine targets are physical ice. Firing their text does not
//! advance the Runner or mark a row on the borrowed copy as resolved.
use super::*;
use crate::servers;

#[derive(Clone, Copy, Debug)]
pub(super) enum State {
    Rez(Site),
    Stavka(Site),
    Copy(Site, u8),
    Row(Site),
    Draw(Site, usize),
    Horizon(Site, u8),
    JackOut(Site),
}

const HORIZON_COST: i16 = 3;

pub(crate) fn offer_stavka(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let e = g
        .run
        .as_ref()
        .and_then(|r| r.encounter.as_ref())
        .ok_or("Missing Mycoweb during Stavka rez")?;
    if card(e.ice).id != "mycoweb" || e.fired == 0 || e.outer.is_some() {
        return Err("Unsupported nested Stavka rez");
    }
    ask(
        g,
        Pending::Printed(printed::Prompt::Mycoweb(State::Stavka(site))),
    )
}

fn resolve_horizon(g: &mut Game, site: Site, row: u8) -> Result<bool, &'static str> {
    if row == 1 {
        crate::rig::Stop::Fire.attempt(g)?;
    } else if g.rig.has_kind(Kind::Program) {
        ask(g, Pending::Trash(site, Kind::Program))?;
    } else {
        return Ok(false);
    }
    Ok(true)
}

fn rows(g: &Game, site: Site, p: &Installed) -> u8 {
    if crate::rig::hosts::attached(g, site, "hush") {
        return card(p.id).printed.rows;
    }
    match card(p.id).id.as_str() {
        "winchester" if site.0 == "hq" => 3,
        "envelopment" => p.power.saturating_add(1),
        "echo" => p.power,
        _ => card(p.id).printed.rows,
    }
}

impl State {
    pub(super) fn focus(self, g: &Game) -> Option<Value> {
        let site = match self {
            Self::Rez(s)
            | Self::Stavka(s)
            | Self::Copy(s, _)
            | Self::Row(s)
            | Self::Draw(s, _)
            | Self::Horizon(s, _)
            | Self::JackOut(s) => s,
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
                        p.rezzed && ty && (row == 2 || site != source) && rows(g, site, p) > 0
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
        if let Self::Stavka(site) = self {
            return crate::approach::sacrifice::options(g, site, out);
        }
        let a = Action {
            kind: "choice",
            ..Default::default()
        };
        if matches!(self, Self::Horizon(..)) {
            out.extend(["pay", "resolve"].map(|mode| Action {
                mode: Some(mode),
                purpose: Some("mode"),
                credit_cost: (mode == "pay").then_some(HORIZON_COST),
                ..a
            }));
            return;
        }
        if matches!(self, Self::Draw(..) | Self::JackOut(_)) {
            out.extend([true, false].map(|answer| Action {
                purpose: Some(if matches!(self, Self::JackOut(_)) {
                    "jackOut"
                } else {
                    "draw"
                }),
                answer: Some(answer),
                ..a
            }));
            return;
        }
        if let Self::Row(site) = self {
            out.extend(
                (0..rows(g, site, g.servers.get(site).unwrap())).map(|i| Action {
                    purpose: Some("fireSub"),
                    contribution: Some(i.into()),
                    ..a
                }),
            );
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
            Self::Stavka(site) => {
                let Some(target) = a.site else {
                    return Ok(false);
                };
                if target == current(g).site {
                    return Err("Unsupported Stavka sacrifice of firing Mycoweb");
                }
                crate::approach::sacrifice::choose(g, site, a)?;
                return Ok(true);
            }
            Self::Horizon(site, row) => {
                if a.mode == Some("pay") {
                    // pay resumes the original encounter, even when the
                    // borrowed toll requires multiple funding selections.
                    pay(g, HORIZON_COST, None)?;
                    return Ok(true);
                }
                return resolve_horizon(g, site, row);
            }
            Self::Rez(_) => {
                if let Some(site) = a.site {
                    let id = g.servers.get(site).unwrap().id;
                    let discount = 2 + servers::roots::vovo_discount(g, site.0, true);
                    let tax = if g.resolving.is_some_and(|id| card(id).id == "tread_lightly") {
                        3
                    } else {
                        0
                    };
                    let Some(cost) = servers::installed_ice_fee(g, site, tax - discount) else {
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
                    if g.phase == Phase::EncounterChoice
                        && matches!(current(g).pending, Pending::Printed(printed::Prompt::Mycoweb(Self::Stavka(s))) if s == site)
                    {
                        return Ok(true);
                    }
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
            Self::JackOut(_) => {
                if a.answer == Some(true) {
                    g.run.as_mut().unwrap().withdrawal = true;
                    crate::run::finish(g);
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
                if name == "drafter" {
                    // A copied Drafter offers non-ice cards too. Keep its
                    // face until the Corp selects an installation target.
                    match i {
                        0 if !g.discard[0].is_empty() => ask(g, Pending::Recover(site))?,
                        1 if g
                            .deal
                            .corp
                            .hand
                            .iter()
                            .chain(&g.discard[0])
                            .any(|&id| servers::can_install(g, id)) =>
                        {
                            ask(g, Pending::Install(site))?;
                        }
                        _ => return Ok(false),
                    }
                    return Ok(true);
                }
                if name == "tithe" && i == 0 {
                    // The borrowed arrow deals Corp damage, but any prevention
                    // or grip-trash prompt returns to Mycoweb's next row.
                    return take(g, 1, false, Side::Corp, Resume::Fired);
                }
                if name == "karuna" {
                    if i == 1 {
                        return take(g, 2, false, Side::Corp, Resume::Fired);
                    }
                    // Damage prevention and trash reactions finish before the
                    // Runner decides. Keep Karunā as the prompt's source, but
                    // resume Mycoweb's next row if the Runner stays.
                    let suspended = take(g, 2, false, Side::Corp, Resume::Karuna)?;
                    if g.winner.is_none() {
                        current_mut(g).pending =
                            Pending::Printed(printed::Prompt::Mycoweb(Self::JackOut(site)));
                        if !suspended {
                            g.phase = Phase::EncounterChoice;
                        }
                    }
                    return Ok(true);
                }
                if name == "winchester" {
                    trace::start(g, site, i)?;
                    return Ok(true);
                }
                if name == "stavka" && i < 2 {
                    if !g.rig.has_kind(Kind::Program) {
                        return Ok(false);
                    }
                    ask(g, Pending::Trash(site, Kind::Program))?;
                    return Ok(true);
                }
                if name == "sleipnir" && i == 1 {
                    if g.deal.corp.hand.is_empty() && g.discard[0].is_empty() {
                        return Ok(false);
                    }
                    ask(g, Pending::Recycle(site))?;
                    return Ok(true);
                }
                if name == "event_horizon" && i < 2 {
                    use crate::rig::credits::{Purpose, money};
                    if money(g, Purpose::Other) < HORIZON_COST {
                        return resolve_horizon(g, site, i);
                    }
                    let prompt = printed::Prompt::Mycoweb(Self::Horizon(site, i));
                    ask(g, Pending::Printed(prompt))?;
                    g.side = Side::Runner;
                    return Ok(true);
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
            ask(g, Pending::Install(source))?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;

    fn menu(g: &Game) -> Vec<Action> {
        let mut actions = Vec::new();
        g.actions(&mut actions);
        actions
    }

    fn select(g: &mut Game, pick: impl Fn(&Action) -> bool) {
        g.apply(menu(g).into_iter().find(pick).unwrap()).unwrap();
    }

    #[test]
    fn copied_karuna_only_offers_jack_out_after_the_first_rows_damage_reactions() {
        let mut g = crate::menu::test_game(Side::Runner, &["strike_fund", "cleaver"], 4, 10);
        for (i, name) in ["mycoweb", "karuna", "whitespace"].iter().enumerate() {
            g.servers.sites[i].ice.push(Installed {
                instance: i as u32 + 1,
                faceup_agenda: false,
                id: id(name).unwrap(),
                rezzed: true,
                advancement: 0,
                credit: 0,
                power: 0,
                extra: Default::default(),
                serial: 1,
                seen: false,
            });
        }
        select(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        for _ in 0..6 {
            select(&mut g, |a| a.kind == "continue");
        }
        select(&mut g, |a| a.id == id("karuna").ok());
        let mut lethal = g.clone();
        lethal.deal.runner.hand.clear();
        select(&mut lethal, |a| a.contribution == Some(0));
        assert_eq!(lethal.winner, Some(Side::Corp));
        assert_eq!(lethal.phase, Phase::Finished);

        for row in [0, 1] {
            let mut g = g.clone();
            let balance = g.credits[1];
            select(&mut g, |a| a.contribution == Some(row));
            assert_eq!(g.phase, Phase::Damage);
            assert_eq!(current(&g).fired, 0b0111);
            g.apply(menu(&g)[0]).unwrap();
            assert_eq!(g.credits[1], balance + 2);
            if row == 0 {
                assert_eq!((g.phase, g.side), (Phase::EncounterChoice, Side::Runner));
                assert_eq!(focus(&g)["id"], "karuna");
                assert_eq!(focus(&g)["subs"], json!([[0, 0], [0, 0]]));
                let options = menu(&g);
                assert_eq!(options.len(), 2);
                assert!(options.iter().all(|a| a.purpose == Some("jackOut")));
                assert_eq!(
                    [options[0].answer, options[1].answer],
                    [Some(true), Some(false)]
                );
                let mut leave = g.clone();
                leave.apply(options[0]).unwrap();
                assert!(leave.run.is_none() && leave.winner.is_none());
                g.apply(options[1]).unwrap();
            }
            // Declining or borrowing only the second row resumes the same
            // Mycoweb, without firing any additional row on Karunā.
            assert_eq!(current(&g).fired, 0b1111);
            assert_eq!(focus(&g)["id"], "mycoweb");
            assert_eq!(g.side, Side::Corp);
            assert_eq!(g.discard[1].len(), 2);
            select(&mut g, |a| a.id == id("whitespace").ok());
            select(&mut g, |a| a.contribution == Some(0));
            assert_eq!(g.phase, Phase::Movement);
            assert_eq!(g.credits[1], balance - 1);
        }
    }
}
