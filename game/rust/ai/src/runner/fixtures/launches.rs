//! Live menu regressions from tests/ai/runSequence.test.ts.
use super::*;
use trace7_rules::{Side::Runner, id};

#[test]
fn pass_movement_when_the_target_vanishes_even_with_another_known_prize() {
    let mut g = board(serde_json::json!({
        "id":"vanished-remote", "side":"runner","clicks":4, "target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
            "deck":["hedge_fund"],"discard":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"remote1","root":[{"id":"spin_doctor","rezzed":true}]},
            {"id":"remote2","root":["project_atlas"]}]
    }));
    g.server_mut("remote2").unwrap().root[0].runner_seen = true;
    let list = List::from([
        (id("spin_doctor").unwrap(), 1),
        (id("project_atlas").unwrap(), 1),
        (id("hedge_fund").unwrap(), 9),
    ]);
    let doctor = g.server("remote1").unwrap().root[0].uid;
    let target = g.corp.discard[0].uid;
    g.apply(Action::Run("remote1".into())).unwrap();
    let mut passed = false;
    for _ in 0..40 {
        if g.run.is_none() {
            break;
        }
        let movement = g.window() == Some("movement");
        let action = if movement && g.server("remote1").is_some() && g.side != Runner {
            Action::Ability {
                uid: doctor,
                index: 0,
            }
        } else if g.actions().contains(&Action::Select(target)) {
            Action::Select(target)
        } else if movement && g.side == Runner && g.server("remote1").is_none() {
            let menu = g.actions();
            let v = g.observe(Runner, &menu).unwrap();
            assert_eq!(v.run.as_ref().unwrap().server, "remote1");
            let d = decide(&v, &Memory::default(), listed(&list)).unwrap();
            assert_eq!(menu[d.index], Action::Continue);
            passed = true;
            menu[d.index].clone()
        } else {
            Action::Continue
        };
        g.apply(action).unwrap();
    }
    assert!(passed);
    assert!(g.run.is_none());
    assert!(g.this_turn.successful.is_empty());
}

fn trash_run(
    asset: &str,
    event: &str,
    credits: i16,
    clicks: u8,
    identity: &str,
    backup: Option<&str>,
) -> Game {
    let mut g = board(serde_json::json!({
        "id":"trash-run","side":"runner","clicks":clicks,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":identity,
            "credits":credits,"deck":if event=="overclock" {vec![]} else {vec!["sure_gamble";8]},"hand":std::iter::once(event).chain(backup).collect::<Vec<_>>()},
        "servers":[{"id":"remote1","root":[{"id":asset,"rezzed":true}]}]
    }));
    // The fixture sets rez state without running the on-rez load.
    let root = &mut g.server_mut("remote1").unwrap().root[0];
    root.credits = trace7_rules::definition(root.id)
        .unwrap()
        .credits_loaded_on_rez() as i16;
    let uid = g.runner.hand[0].uid;
    if identity == "reboot_whizzard_master_gamer" {
        g.runner.identity.credits = 3;
    }
    let list = List::from([(id(asset).unwrap(), 1), (id("hedge_fund").unwrap(), 8)]);
    let mut memory = Memory::default();
    let mut ran = false;
    for step in 0..64 {
        if let Some(run) = &g.run {
            assert_eq!(run.server, "remote1");
            ran = true;
        } else if ran && g.runner.resolving.is_empty() {
            break;
        }
        let menu = g.actions();
        let action = if g.side == Runner {
            let v = g.observe(Runner, &menu).unwrap();
            let d = decide(&v, &memory, listed(&list)).unwrap();
            memory = d.memory;
            menu[d.index].clone()
        } else {
            Action::Continue
        };
        if step == 0 {
            assert!(
                matches!(action, Action::Play { uid: played, .. } if played == uid),
                "{action:?}"
            );
        }
        g.apply(action).unwrap();
    }
    assert!(ran);
    assert!(g.corp.discard.iter().any(|p| p.id.name() == asset));
    g
}

#[test]
fn spend_recurring_trash_credits_during_a_last_click_income_run() {
    let g = trash_run(
        "reboot_jackson_howard",
        "dirty_laundry",
        4,
        1,
        "reboot_whizzard_master_gamer",
        None,
    );
    assert_eq!(g.runner.identity.credits, 1);
    let v = g.observe(g.side, &g.actions()).unwrap();
    assert_eq!(v.runner.identity_counters.credit, 1);
    assert_eq!(g.runner.credits, 7);
}

#[test]
fn use_run_only_money_to_save_the_full_undefended_trash_price() {
    let g = trash_run(
        "wall_to_wall",
        "overclock",
        6,
        1,
        "the_catalyst_convention_breaker",
        None,
    );
    assert_eq!(g.runner.credits, 5);
}

#[test]
fn compare_expiring_money_to_a_direct_campaign_run_during_a_scoring_race() {
    let mut g = board(serde_json::json!({
        "id":"campaign","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":16,"hand":["overclock"],"deck":[]},
        "servers":[{"id":"remote1","root":[{"id":"nico_campaign","rezzed":true}]}]
    }));
    g.server_mut("remote1").unwrap().root[0].credits = 9;
    let mut v = g.observe(Runner, &g.actions()).unwrap();
    let list = List::from([
        (id("nico_campaign").unwrap(), 1),
        (id("hedge_fund").unwrap(), 8),
    ]);
    let quote = |v: &Observation| {
        let basic = v
            .offers
            .iter()
            .find(|a| a.kind == "run" && a.server.as_deref() == Some("remote1"))
            .unwrap();
        Seat::new(v, &Memory::default(), listed(&list))
            .fund_trash_run(basic)
            .and_then(|i| v.offers[i].id)
    };
    assert_eq!(quote(&v), None);
    v.runner.points = 6;
    assert_eq!(quote(&v), Some(id("overclock").unwrap()));
    v.corp.bad_pub = 5;
    assert_eq!(quote(&v), None);
}

#[test]
fn finish_the_profitable_breach_and_save_the_other_event() {
    let g = trash_run(
        "regolith_mining_license",
        "clean_getaway",
        9,
        3,
        "the_catalyst_convention_breaker",
        Some("overclock"),
    );
    assert!(g.runner.hand.iter().any(|p| p.id.name() == "overclock"));
    assert_eq!(g.runner.clicks, 2);
    assert_eq!(g.runner.credits, 9);
}
