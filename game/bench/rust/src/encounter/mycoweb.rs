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
}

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

fn rows(g: &Game, site: Site, p: &Installed) -> u8 {
    let suppressed = crate::rig::hosts::attached(g, site, "hush");
    let extra = if suppressed {
        0
    } else {
        g.run.as_ref().unwrap().extra_rows(p.instance)
    };
    base_rows(site, p, suppressed).saturating_add(extra)
}

impl State {
    pub(super) fn site(self) -> Site {
        match self {
            Self::Rez(s) | Self::Stavka(s) | Self::Copy(s, _) | Self::Row(s) => s,
        }
    }

    pub(super) fn focus(self, g: &Game) -> Option<Value> {
        let site = self.site();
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
                        let ty = crate::rig::programs::installed_type(g, site, p, name);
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
                // Even a decline returns to the rez window. Another matched
                // listener may still need a choice before the row completes.
                crate::approach::sacrifice::choose(g, site, a)?;
                return Ok(true);
            }
            Self::Rez(_) => {
                if let Some(site) = a.site {
                    let id = g.servers.get(site).unwrap().id;
                    let discount = 2 + servers::roots::vovo_discount(g, site.0, true);
                    let Some(cost) = servers::installed_ice_fee(g, site, -discount) else {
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
                    // The whole rez group owns the continuation, including
                    // immediate resolution when no listener takes a choice.
                    use servers::roots::rez::{AfterRez, single};
                    single(g, site, AfterRez::Subroutine)?;
                    return Ok(true);
                }
            }
            Self::Copy(..) => {
                ask(
                    g,
                    Pending::Printed(printed::Prompt::Mycoweb(Self::Row(a.site.unwrap()))),
                )?;
                return Ok(true);
            }
            Self::Row(site) => {
                let index = a.contribution.unwrap() as u8;
                let p = g
                    .servers
                    .get(site)
                    .ok_or("Missing borrowed subroutine source")?;
                let suppressed = crate::rig::hosts::attached(g, site, "hush");
                let (count, after) = installed_rows(g, site, p, suppressed)?;
                if index >= count - after {
                    return Err("Unsupported borrowed gained subroutine");
                }
                begin_fire(g)?;
                return row::fire(g, site, index, count - after);
            }
        }
        Ok(false)
    }
}

pub(super) fn begin(g: &mut Game, source: Site, row: u8) -> Result<bool, &'static str> {
    let state = match row {
        0 if g.discard[0].iter().any(|&id| card(id).kind == Kind::Ice) => {
            // The firing copy owns the pick. The ordinary installation
            // continuation resumes the encounter, even if either ice left.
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

    fn setup(grip: &[&str], ice: &[&str]) -> Game {
        let mut g = crate::menu::test_game(Side::Runner, grip, 4, 10);
        for (i, name) in ice.iter().enumerate() {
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
        g.servers.installed_count = ice.len() as u32;
        g
    }

    #[test]
    fn rez_row_waits_for_barry_and_stavka_before_copying() {
        let mut g = setup(&["daily_casts"], &["mycoweb", "stavka"]);
        g.identities[1] = id(crate::rig::offers::BARRY).unwrap();
        g.credits[0] = 10;
        g.servers.sites[1].ice[0].rezzed = false;
        select(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        g.resolving = id("raindrops_cut_stone").ok();
        for _ in 0..6 {
            select(&mut g, |a| a.kind == "continue");
        }
        select(&mut g, |a| a.site == Some(("rd", true, 0)));
        assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Runner));
        assert_eq!((current(&g).fired, g.effect.power), (0b0011, 1));
        for install in [true, false] {
            let mut branch = g.clone();
            select(&mut branch, |a| a.hand.is_some() == install);
            assert_eq!(branch.deal.runner.hand.is_empty(), install);
            assert_eq!(branch.side, Side::Corp);
            assert_eq!(focus(&branch)["id"], "stavka");
            assert_eq!((current(&branch).fired, branch.effect.power), (0b0011, 1));
            select(&mut branch, |a| a.mode == Some("decline"));
            assert_eq!((current(&branch).fired, branch.effect.power), (0b0111, 2));
            assert_eq!(menu(&branch)[0].site, Some(("rd", true, 0)));
            assert!(!crate::reactions::current(&branch, "rez"));
        }
    }

    #[test]
    fn stavka_trashing_its_rez_source_closes_the_arrow_after_the_trash_window() {
        for ob in [false, true] {
            let mut g = setup(&[], &["mycoweb", "stavka"]);
            g.credits[0] = 10;
            if ob {
                g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
            }
            g.servers.sites[1].ice[0].rezzed = false;
            select(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
            g.resolving = id("raindrops_cut_stone").ok();
            for _ in 0..6 {
                select(&mut g, |a| a.kind == "continue");
            }
            select(&mut g, |a| a.site == Some(("rd", true, 0)));
            assert_eq!(current(&g).fired, 0b0011);
            assert_eq!(g.effect.power, 1);
            select(&mut g, |a| a.site == Some(("hq", true, 0)));
            assert!(g.servers.sites[0].ice.is_empty());
            assert!(g.run.as_ref().unwrap().encounter.is_none());
            assert_eq!(g.identity.ob.is_some(), ob);
            if ob {
                assert!(g.run.as_ref().unwrap().boosted_ice.is_empty());
                assert_eq!(g.effect.power, 1);
                select(&mut g, |a| a.answer == Some(false));
            }
            assert_eq!((g.phase, g.side), (Phase::Movement, Side::Runner));
            assert_eq!(g.run.as_ref().unwrap().boosted_ice, [2; 5]);
            assert_eq!(g.effect.power, 2);
            assert_eq!(g.effect.pending_fire, 0);
        }
    }

    #[test]
    fn borrowed_envelopment_uses_its_live_power_and_returns_after_trash() {
        let source = ("rd", true, 0);
        for power in [0, 1, 4] {
            let mut g = setup(&[], &["mycoweb", "envelopment", "whitespace"]);
            g.servers.get_mut(source).unwrap().power = power;
            crate::rig::place(&mut g, id("chromatophores").unwrap(), 0, Some(source)).unwrap();
            select(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
            g.resolving = id("raindrops_cut_stone").ok();
            for _ in 0..6 {
                select(&mut g, |a| a.kind == "continue");
            }
            select(&mut g, |a| a.site == Some(source));
            assert_eq!(menu(&g).len(), usize::from(power) + 1);
            for i in 0..power {
                let mut branch = g.clone();
                // Protection against the encountered ice does not extend
                // to a borrowed end-the-run instruction.
                current_mut(&mut branch).no_end = true;
                select(&mut branch, |a| a.contribution == Some(i.into()));
                assert!(branch.run.is_none());
                assert!(branch.servers.get(source).unwrap().rezzed);
            }

            for ob in [false, true] {
                let mut branch = g.clone();
                if ob {
                    branch.identities[0] =
                        id("ob_superheavy_logistics_extract_export_excel").unwrap();
                }
                select(&mut branch, |a| a.contribution == Some(power.into()));
                assert!(branch.servers.get(source).is_none());
                assert_eq!(branch.discard[0], [id("envelopment").unwrap()]);
                assert_eq!(branch.discard[1], [id("chromatophores").unwrap()]);
                if ob {
                    assert_eq!(current(&branch).fired, 0b0111);
                    assert_eq!((branch.effect.power, branch.effect.pending_fire), (2, 2));
                    select(&mut branch, |a| a.answer == Some(false));
                }
                assert_eq!(current(&branch).site, ("hq", true, 0));
                assert_eq!(current(&branch).fired, 0b1111);
                assert_eq!((branch.effect.power, branch.effect.pending_fire), (4, 1));
                select(&mut branch, |a| a.id == id("whitespace").ok());
                select(&mut branch, |a| a.contribution == Some(0));
                assert_eq!(branch.phase, Phase::Movement);
                assert_eq!((branch.effect.power, branch.effect.pending_fire), (6, 0));
            }
        }
    }

    #[test]
    fn copied_install_keeps_the_borrowed_focus_then_resumes_only_the_parent() {
        let mut g = setup(&[], &["mycoweb", "mycoweb"]);
        let incoming = id("boto").unwrap();
        g.deal.corp.hand = vec![incoming];
        g.archive(id("hedge_fund").unwrap(), true);
        g.archive(incoming, false);
        select(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        g.resolving = id("raindrops_cut_stone").ok();
        for _ in 0..6 {
            select(&mut g, |a| a.kind == "continue");
        }
        select(&mut g, |a| a.mode == Some("decline"));
        let source = ("rd", true, 0);
        select(&mut g, |a| a.site == Some(source));
        select(&mut g, |a| a.contribution == Some(0));
        assert!(matches!(current(&g).pending, Pending::Install(site) if site == source));
        assert_eq!(focus(&g)["subs"], json!(vec![[0, 0]; 4]));
        assert_eq!(current(&g).fired, 0b1111);
        assert_eq!(menu(&g).len(), 2);
        assert_eq!(g.effect.power, 3);

        let mut decline = g.clone();
        select(&mut decline, |a| a.mode == Some("decline"));
        assert_eq!((decline.phase, decline.effect.power), (Phase::Movement, 5));
        assert_eq!(decline.discard[0].len(), 2);

        select(&mut g, |a| {
            a.archives == Some(1) && a.credit_cost == Some(0)
        });
        select(&mut g, |a| {
            a.server == Some("rd") && a.credit_cost == Some(0)
        });
        assert_eq!((g.phase, g.effect.power), (Phase::Replace, 3));
        for replace in [false, true] {
            let mut branch = g.clone();
            select(&mut branch, |a| a.site == replace.then_some(source));
            assert_eq!((branch.phase, branch.effect.power), (Phase::Movement, 5));
            assert_eq!(current(&branch).site, ("hq", true, 0));
            assert_eq!(branch.servers.sites[1].ice.last().unwrap().id, incoming);
            assert_eq!(branch.deal.corp.hand, [incoming]);
            assert_eq!(branch.discard[0].len(), if replace { 2 } else { 1 });
        }
    }

    #[test]
    fn copied_karuna_only_offers_jack_out_after_the_first_rows_damage_reactions() {
        let mut g = setup(
            &["strike_fund", "cleaver"],
            &["mycoweb", "karuna", "whitespace"],
        );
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
