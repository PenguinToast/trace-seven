//! Manual priority on the way to the next piece of ice.
use crate::catalog::{Side, card};
use crate::game::{Action, Game, Phase};
use crate::servers::{Installed, Site};

/// After initiation, an unprotected server still has a movement window.
pub fn start(g: &mut Game) {
    g.side = Side::Runner;
    g.passed = false;
    g.phase = if g.run.as_ref().unwrap().position == 0 {
        Phase::Movement
    } else {
        Phase::ApproachIce
    };
}

/// The run's position counts the just-passed ice through the jack-out choice.
pub fn inward(g: &mut Game) {
    let run = g.run.as_mut().unwrap();
    run.encounter = None;
    run.position = run.position.saturating_sub(1);
    g.side = Side::Runner;
    g.passed = false;
    g.phase = if run.position == 0 {
        Phase::ApproachServer
    } else {
        Phase::Inward
    };
}

fn location(g: &Game) -> Option<Site> {
    let run = g.run.as_ref()?;
    Some((run.server, true, run.position.checked_sub(1)?))
}

pub(crate) fn quote(g: &Game, site: Site, p: &Installed) -> Option<Action> {
    if g.side != Side::Corp || p.rezzed || g.run.as_ref()?.server != site.0 {
        return None;
    }
    let approached = g.phase == Phase::ApproachIce && location(g) == Some(site);
    let special = card(p.id).id == "rime"
        && matches!(
            g.phase,
            Phase::Initiation | Phase::ApproachIce | Phase::Inward | Phase::ApproachServer
        );
    if !approached && !special {
        return None;
    }
    let extra = g.resolving.is_some_and(|id| card(id).id == "tread_lightly");
    let fee = crate::servers::ice_fee(g, p.id, if extra { 3 } else { 0 })?;
    Some(Action {
        kind: "rez",
        id: Some(p.id),
        site: Some(site),
        credit_cost: Some(fee),
        ..Action::default()
    })
}

pub fn options(g: &Game, out: &mut Vec<Action>) {
    if g.side == Side::Runner {
        crate::rig::priority(g, out);
    } else {
        crate::corp::options(g, out);
    }
    out.push(Action {
        kind: "continue",
        ..Action::default()
    });
}

pub fn apply(g: &mut Game, action: Action) -> Result<(), &'static str> {
    if action.kind == "rez" {
        let site = action.site.ok_or("Missing ice target")?;
        if !site.1 || g.servers.get(site).and_then(|p| quote(g, site, p)) != Some(action) {
            return Err("Invalid ice rez quote");
        }
        crate::servers::check_ice_rez(g, action.id.unwrap())?;
        g.credits[0] -= action.credit_cost.unwrap();
        g.servers.get_mut(site).unwrap().rezzed = true;
        crate::servers::after_ice_rez(g, site)?;
        g.passed = false;
        return Ok(());
    }
    if !matches!(g.phase, Phase::ApproachIce | Phase::Inward) || g.run.is_none() {
        return Err("Expected a run approach window");
    }
    if action.kind != "continue" {
        return Err("Invalid approach action");
    }
    if !g.passed {
        g.passed = true;
        g.side = g.side.other();
        return Ok(());
    }
    if g.phase == Phase::ApproachIce {
        let site = location(g).ok_or("Missing ice position")?;
        if g.servers.get(site).ok_or("Missing approached ice")?.rezzed {
            return crate::encounter::start(g, site);
        }
        g.run.as_mut().unwrap().passed_ice += 1;
        g.side = Side::Runner;
        g.passed = false;
        g.phase = Phase::Movement;
    } else {
        start(g);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    use crate::servers::Installed;

    fn installed(name: &str) -> Installed {
        Installed {
            id: id(name).unwrap(),
            rezzed: false,
            advancement: 0,
            credit: 0,
            serial: 1,
            seen: false,
        }
    }

    fn menu(g: &Game) -> Vec<Action> {
        let mut rows = Vec::new();
        g.actions(&mut rows);
        rows
    }

    fn pass(g: &mut Game) {
        g.apply(menu(g).into_iter().find(|a| a.kind == "continue").unwrap())
            .unwrap();
    }

    fn approach(event: bool) -> Game {
        let mut g = crate::menu::test_game(
            Side::Runner,
            &[if event { "tread_lightly" } else { "mayfly" }],
            4,
            20,
        );
        g.credits[0] = 6;
        g.servers.sites[0]
            .root
            .push(installed("manegarm_skunkworks"));
        g.servers.sites[1].ice = vec![installed("whitespace"), installed("palisade")];
        g.servers.sites[2].ice.push(installed("tithe"));
        g.servers.sites[2]
            .root
            .push(installed("manegarm_skunkworks"));
        g.apply(menu(&g).into_iter().find(|a| a.kind == "play").unwrap())
            .unwrap();
        if !event {
            pass(&mut g);
            pass(&mut g);
        }
        g.apply(
            menu(&g)
                .into_iter()
                .find(|a| a.server.or(a.mode) == Some("rd"))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(g.phase, Phase::Initiation);
        pass(&mut g);
        pass(&mut g);
        g
    }

    #[test]
    fn approach_and_inward_let_the_runner_pump_but_only_approach_quotes_current_ice() {
        let mut g = approach(false);
        for (n, cost) in [(2, 3), (1, 2)] {
            assert_eq!(
                (g.side, g.phase.window()),
                (Side::Runner, Some("approach-ice"))
            );
            assert_eq!(g.run.as_ref().unwrap().position, n);
            let pump = menu(&g)[0];
            assert_eq!(pump.dynamic, Some("pump"));
            let balance = g.credits[1];
            g.apply(pump).unwrap();
            assert_eq!((g.side, g.credits[1]), (Side::Runner, balance - 1));
            pass(&mut g);
            let options = menu(&g);
            assert_eq!(
                options.iter().map(|a| a.site).collect::<Vec<_>>(),
                [
                    Some(("hq", false, 0)),
                    Some(("rd", true, n - 1)),
                    Some(("archives", false, 0)),
                    None
                ]
            );
            assert_eq!(options[1].credit_cost, Some(cost));
            pass(&mut g);
            assert_eq!(g.phase, Phase::Movement);
            pass(&mut g);
            assert_eq!(menu(&g).len(), 1);
            pass(&mut g);
            assert_eq!(g.phase, Phase::Jack);
            assert_eq!(g.run.as_ref().unwrap().position, n);
            pass(&mut g);
            if n > 1 {
                assert_eq!(
                    (g.phase.name(), g.phase.window()),
                    ("movement", Some("inward"))
                );
                assert_eq!(menu(&g)[0].dynamic, Some("pump"));
                pass(&mut g);
                assert_eq!(menu(&g).len(), 3);
                assert!(menu(&g).iter().all(|a| a.site.is_none_or(|s| !s.1)));
                pass(&mut g);
            }
        }
        assert_eq!(g.phase, Phase::ApproachServer);
        assert_eq!(g.run.as_ref().unwrap().position, 0);
    }

    #[test]
    fn rime_quotes_during_other_ice_on_the_attacked_server_only() {
        let mut g = approach(true);
        g.servers.sites[1].ice[0] = installed("rime");
        g.servers.sites[2].ice[0] = installed("rime");
        pass(&mut g);
        let offers: Vec<_> = menu(&g)
            .into_iter()
            .filter(|a| a.id == Some(id("rime").unwrap()))
            .collect();
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].site, Some(("rd", true, 0)));
        assert_eq!(offers[0].credit_cost, Some(3));
        assert_eq!(g.apply(offers[0]), Err("Unsupported ice rez"));
        assert_eq!(g.credits[0], 6);
        assert!(!g.servers.sites[1].ice[0].rezzed);
    }

    #[test]
    fn tread_lightly_only_taxes_ice_and_rez_reopens_priority() {
        let mut g = approach(true);
        pass(&mut g);
        let options = menu(&g);
        assert_eq!(
            options.iter().map(|a| a.credit_cost).collect::<Vec<_>>(),
            [Some(2), Some(6), Some(2), None]
        );
        let quote = options[1];
        g.credits[0] = 5;
        assert!(!menu(&g).contains(&quote));
        assert!(g.apply(quote).is_err());
        g.credits[0] = 6;
        g.apply(quote).unwrap();
        assert_eq!((g.side, g.passed, g.credits[0]), (Side::Corp, false, 0));
        assert!(g.servers.sites[1].ice[1].rezzed);
        pass(&mut g);
        assert_eq!((g.side, g.phase), (Side::Runner, Phase::ApproachIce));
        pass(&mut g);
        assert_eq!(g.phase, Phase::EncounterIce);
        pass(&mut g);
        pass(&mut g);
        assert!(g.run.is_none());
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.discard[1], [id("tread_lightly").unwrap()]);
    }
}
