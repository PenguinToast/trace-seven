//! tests/ai/rootRezzes.test.ts
use super::*;

const ASH: &str = "ash_2x3zb9cy";
const TAX: &str = "red_herrings";
fn exposed(guards: &[&str], cases: &[(i16, i16, bool)]) {
    let mut root = vec!["project_atlas"];
    let mut ice = vec![];
    let mut list = List::from([
        (id("project_atlas").unwrap(), 1),
        (id("hedge_fund").unwrap(), 8),
    ]);
    for &name in guards {
        let print = id(name).unwrap();
        *list.entry(print).or_default() += 1;
        if print.card().kind == Kind::Ice {
            ice.push(json!({"id":name,"rezzed":false}));
        } else {
            root.push(name);
        }
    }
    let rig = if ice.is_empty() {
        vec![]
    } else {
        vec!["corroder"]
    };
    let mut p = access_position(json!({
        "clicks":1,
        "corp":{"identity":"weyland_consortium_building_a_better_world"},
        "runner":{"identity":"noise_hacker_extraordinaire","scored":["project_vitruvius","project_vitruvius"]},
        "rig":rig,"servers":[{"id":"remote1","root":root,"ice":ice}]
    }));
    p.opponent = list;
    let board = p.game.server_mut("remote1").unwrap();
    for card in board.root.iter_mut().chain(&mut board.ice) {
        card.runner_seen = true;
    }
    assert_eq!(p.game.goal - p.game.runner.points, 2);
    for &(corp, runner, win) in cases {
        p.game.corp.credits = corp;
        p.game.runner.credits = runner;
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let site = seat.server("remote1");
        assert!(
            site.root
                .iter()
                .chain(&site.ice)
                .all(|p| !p.rezzed && p.print().is_some())
        );
        let quote = seat
            .defended_steal(site, None)
            .expect("complete public defense");
        let paid = quote.credits <= i64::from(runner) && quote.clicks == 0 && quote.cards == 0;
        assert_eq!(paid, win, "{guards:?} {corp} {runner} {}", quote.credits);
        let run = seat.winning_run().map(|i| &v.offers[i]);
        assert_eq!(
            run.and_then(|a| a.server.as_deref()) == Some("remote1"),
            win,
            "{guards:?} {corp} {runner}"
        );
        assert!(site.root.iter().all(|p| !p.rezzed));
    }
}

#[test]
fn a_trace_and_steal_fee_draw_from_one_corp_bank() {
    exposed(
        &[ASH, TAX],
        &[
            (2, 5, true),
            (3, 8, false),
            (3, 9, true),
            (4, 9, false),
            (4, 10, true),
        ],
    );
}

#[test]
fn charge_only_funded_copies_and_the_full_rez_cost_of_a_click_lock() {
    exposed(
        &[TAX, TAX, "strongbox"],
        &[(1, 5, true), (2, 9, false), (2, 10, true), (3, 20, false)],
    );
}

#[test]
fn declining_a_known_ice_rez_can_fund_a_better_upgrade() {
    exposed(
        &["ice_wall", "ice_wall", TAX],
        &[(1, 5, true), (2, 5, false), (2, 6, true)],
    );
}

#[test]
fn rez_discount_and_trace_bonus_affect_only_the_funded_defense() {
    exposed(
        &[ASH, TAX, "breaker_bay_grid"],
        &[(0, 8, false), (0, 9, true)],
    );
    exposed(&[ASH, "rutherford_grid"], &[(2, 5, false), (2, 6, true)]);
}
