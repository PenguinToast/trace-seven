use super::choose;
use trace7_heist::{
    Attempt, Job, Route,
    loadout::{Loadout, Runner},
    opponent::{Division, Faction, Opponent},
};
use trace7_rules::{Game, Phase, Side, id};

// tests/heist/corp.test.ts. Earth Station has a Descent ready on R&D.
// Returning it at the first opportunity gives away the setup advantage.
#[test]
fn earth_station_keeps_its_ready_descent_through_the_first_turn_window() {
    let signature = id("swift").unwrap();
    let route = Route::deal(2, None, signature, None, Job::Vault).unwrap();
    let kit = Loadout {
        runner: Runner::Criminal,
        signature,
        loot: vec![],
        kit_count: None,
        guests: vec![],
        suppliers: vec![],
        lender: None,
        lead: None,
        sideboard: None,
        gear: None,
    };
    let rival = Opponent {
        corp: Faction::Weyland,
        division: Division::Weyland,
    };
    let mut h = Attempt::new(route, kit, rival, 4).unwrap();
    while h.route.job != Job::Hq {
        let target = h.route.next().first().map(|s| s.job);
        h = h.advance(false, target, None).unwrap();
    }
    let level = h.route.opponent_level();
    let deal = h.briefing().deal("keep/0").unwrap();
    let mut g = Game::from_heist("keep/0/hq", h, deal).unwrap();
    for _ in 0..30 {
        if g.side == Side::Corp && g.phase == Phase::Action {
            break;
        }
        let actions = g.actions();
        let v = g.observe(g.side, &actions).unwrap();
        let index = choose(&v, level).unwrap();
        g.begin_recording();
        g.apply(actions[index].clone()).unwrap();
    }
    assert_eq!((g.side, g.phase), (Side::Corp, Phase::Action));
    let v = g.observe(Side::Corp, &g.actions()).unwrap();
    let rd = v.servers.iter().find(|s| s.id == "rd").unwrap();
    assert_eq!(rd.ice[0].id, Some(id("descent").unwrap()));
    assert!(rd.ice[0].rezzed);
}

// tests/heist/boardSystems.test.ts. Running both policies from their own
// observations makes a blocked prize meaningful and keeps HQ hidden.
#[test]
fn a_reachable_warehouse_prize_is_taken_before_the_runner_finishes_at_hq() {
    let signature = id("docklands_pass").unwrap();
    let route = Route::deal(1, None, signature, None, Job::Warehouse).unwrap();
    let mut kit = Loadout {
        runner: Runner::Criminal,
        signature,
        loot: vec![],
        kit_count: None,
        guests: vec![],
        suppliers: vec![],
        lender: None,
        lead: None,
        sideboard: None,
        gear: None,
    };
    let mut six = kit.preset(Job::Warehouse).unwrap();
    six[0] = id("makler").unwrap();
    kit.sideboard = Some(six);
    let rival = Opponent {
        corp: Faction::Nbn,
        division: Division::Nbn,
    };
    let h = Attempt::new(route, kit, rival, 1).unwrap();
    let d = h.briefing().deal("systems-board").unwrap();
    let mut g = Game::from_heist("systems-board/warehouse", h, d).unwrap();
    g.begin_recording();
    g.apply(trace7_rules::Action::Keep).unwrap();
    let mut memory = crate::Memory::default();
    let mut runs = Vec::new();
    for _ in 0..180 {
        if g.winner.is_some() {
            break;
        }
        let actions = g.actions();
        let v = g.observe(g.side, &actions).unwrap();
        if let Some(r) = &g.run
            && runs.last() != Some(&r.server)
        {
            runs.push(r.server.clone());
        }
        let choice = if g.side == Side::Runner {
            let d = crate::decide(
                &v,
                &memory,
                crate::Context {
                    level: 2,
                    ..Default::default()
                },
            )
            .unwrap();
            memory = d.memory;
            d.index
        } else {
            choose(&v, 2).unwrap()
        };
        g.begin_recording();
        g.apply(actions[choice].clone()).unwrap();
    }
    assert_eq!(g.winner, Some(Side::Runner), "{runs:?}");
    assert!(g.heist_view(true).unwrap().bonus, "{runs:?}");
    let prize = runs.iter().position(|s| s == "remote1").unwrap();
    let end = runs.iter().rposition(|s| s == "hq").unwrap();
    assert!(prize < end, "{runs:?}");
}
