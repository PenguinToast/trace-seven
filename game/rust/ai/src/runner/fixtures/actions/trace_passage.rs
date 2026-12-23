//! tests/ai/tracePassage.test.ts
use super::*;

fn board(goal: &str, guard: &str, layers: u16, grid: bool) -> Pilot {
    let mut root = vec![json!(goal)];
    if grid {
        root.push(json!({"id":"rutherford_grid","rezzed":true}));
    }
    let mut p = access_position(json!({
        "corp":{"identity":"weyland_consortium_building_a_better_world","credits":1},
        "runner":{"identity":"noise_hacker_extraordinaire"},
        "servers":[{"id":"remote1","root":root,"ice":vec![json!({"id":guard,"rezzed":true});usize::from(layers)]}]
    }));
    p.opponent = List::from(
        [(goal, 1), (guard, layers), ("hedge_fund", 8)].map(|(name, n)| (id(name).unwrap(), n)),
    );
    if goal == "oaktown_renovation" {
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
    }
    if guard == "reboot_doublespeak" {
        // The bad publicity comes from the original rez.
        p.game.bad_pub = 1;
    }
    p
}

fn quote(p: &mut Pilot, cash: i16, goal: &str) -> (bool, bool) {
    p.game.runner.credits = cash;
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let target = seat.server("remote1");
    let route = seat.trace_crossing(target).expect("trace-only approach");
    let steal = seat.future_steal(target, id(goal).unwrap()).unwrap();
    let budget = i64::from(cash) + v.corp.bad_pub;
    (route <= budget, route + steal.0 <= budget)
}

#[test]
fn reserve_corp_trace_income_and_keep_the_steal_fee() {
    let prize = "napd_contract";
    let mut p = board(prize, "caduceus", 1, false);
    assert!(!quote(&mut p, 5, prize).0);
    assert!(quote(&mut p, 6, prize).0);
    assert!(!quote(&mut p, 9, prize).1);
    assert!(quote(&mut p, 10, prize).1);
    let mut grid = board(prize, "caduceus", 1, true);
    assert!(!quote(&mut grid, 10, prize).1);
}

#[test]
fn pay_the_trace_without_a_decoder_then_steal_the_visible_agenda() {
    let prize = "oaktown_renovation";
    let mut p = board(prize, "reboot_doublespeak", 1, false);
    assert!(quote(&mut p, 6, prize).1);
    let copy = p.game.server("remote1").unwrap().root[0].uid;
    p.apply(Action::Run("remote1".into()));
    settle(&mut p);
    assert!(p.game.runner.scored.iter().any(|c| c.uid == copy));
}

#[test]
fn two_stopping_traces_share_a_corp_bank_but_need_two_runner_payments() {
    let mut p = board("oaktown_renovation", "reboot_draco", 2, false);
    p.game.runner.clicks = 1;
    p.game.runner.points = p.game.goal - 2;
    p.game.corp.credits = 2;
    p.game.runner.credits = 7;
    assert_ne!(p.pick().server.as_deref(), Some("remote1"));
    p.game.runner.credits = 8;
    assert_eq!(p.pick().server.as_deref(), Some("remote1"));
}
