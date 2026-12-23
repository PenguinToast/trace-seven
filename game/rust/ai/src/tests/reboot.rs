//! tests/ai/rebootPlanning.test.ts
use super::{pilot::Pilot, *};
use serde_json::json;
use trace7_rules::{Phase, Side::Runner, id};

const NOISE: &str = "reboot_noise_hacker_extraordinaire";

#[test]
fn a_visible_ice_flips_only_for_a_run_event_while_its_text_is_active() {
    let mut ice = Seen {
        id: Some(id("reboot_foxtrot").unwrap()),
        rezzed: true,
        ..Default::default()
    };
    let face = |ice: &Seen, via: &str| {
        crate::runner::event_face(ice, "hq", Some(id(via).unwrap())).and_then(|p| p.id)
    };
    assert_eq!(
        face(&ice, "overclock"),
        Some(id("reboot_blockade").unwrap())
    );
    assert_eq!(face(&ice, "sure_gamble"), None);
    assert_eq!(face(&ice, "conduit"), None);
    ice.suppressed = true;
    assert_eq!(face(&ice, "overclock"), None);
    ice.suppressed = false;
    ice.rezzed = false;
    assert_eq!(face(&ice, "overclock"), None);
}

#[test]
fn a_flipped_ice_counts_as_its_front_and_an_identity_upgrade_is_outside_the_deck() {
    let mut deck = vec!["hedge_fund"; 8];
    deck.push("reboot_foxtrot");
    let mut p = Pilot::open(json!({
        "side":"corp","clicks":3,
        "corp":{"identity":"reboot_iris_capital_trading_tomorrow","credits":30,"deck":deck},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8]},
        "servers":[{"id":"hq","ice":[{"id":"reboot_blockade","rezzed":true}],"root":[{"id":"reboot_consolidation","rezzed":true}]}]
    }));
    let front = id("reboot_foxtrot").unwrap();
    let back = id("reboot_blockade").unwrap();
    let hedges = id("hedge_fund").unwrap();
    p.game.phase = Phase::Action;
    p.own = List::from([(hedges, 8), (front, 2)]);
    let v = p.observe();
    assert!(
        v.servers
            .iter()
            .flat_map(|s| &s.root)
            .any(|c| c.id == id("reboot_consolidation").ok())
    );
    let remaining = || Seat::new(&v, &p.memory, p.context()).remaining_corp_deck();
    assert_eq!(remaining(), Some(List::from([(hedges, 8), (front, 1)])));
    p.own.insert(back, 1);
    assert_eq!(
        Seat::new(&v, &p.memory, p.context()).remaining_corp_deck(),
        None
    );

    p.game.side = Runner;
    let v = p.observe();
    assert!(
        v.servers
            .iter()
            .flat_map(|s| &s.ice)
            .any(|c| c.id == Some(back))
    );
    p.own.remove(&back);
    p.memory.knowledge.observe(&v, ARCHITECT, true);
    assert_eq!(p.memory.knowledge.possible(Some(&p.own), front.name()), 1);
    assert_eq!(p.memory.knowledge.possible(None, back.name()), 0);
}

#[test]
fn trace_planning_includes_trigger_income_and_recurring_accounts_until_blanked() {
    let mut p = Pilot::open(json!({
        "side":"corp","clicks":3,
        "corp":{"identity":"reboot_nbn_making_news","credits":30,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":NOISE,"credits":7,"deck":vec!["sure_gamble";8]},
        "servers":[{"id":"remote1","root":[{"id":"reboot_primary_transmission_dish","rezzed":true,"counters":{"credit":3}}]}],
        "rig":["reboot_borrowed_satellite","reboot_dyson_mem_chip","reboot_power_tap"]
    }));
    p.game.corp.identity.credits = 2;
    let mut v = p.observe();
    let needed = |v: &Observation| Seat::new(v, &p.memory, p.context()).trace_boost_needed(3);
    assert_eq!(v.runner.link, 2);
    assert_eq!(needed(&v), 3);
    v.corp.active_identity = None;
    assert_eq!(needed(&v), 5);
    v.rig
        .iter_mut()
        .find(|p| p.id == id("reboot_power_tap").ok())
        .unwrap()
        .suppressed = true;
    assert_eq!(needed(&v), 4);
}

#[test]
fn exact_list_prints_and_identity_inform_opening_hand_and_setup_priorities() {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":NOISE,"credits":30,"deck":vec!["sure_gamble";8],"hand":["reboot_armitage_codebusting"]}
    }));
    let mut v = p.observe();
    v.phase = "mulligan";
    p.own = List::from([
        (id("reboot_blackat").unwrap(), 1),
        (id("reboot_armitage_codebusting").unwrap(), 2),
    ]);
    let seat = Seat::new(&v, &p.memory, p.context());
    assert!(!seat.redraw());
    assert!(seat.uses_stealth());
    assert!(seat.uses_sabotage());
    p.own = List::from([(id("corroder").unwrap(), 1)]);
    assert!(!Seat::new(&v, &p.memory, p.context()).uses_stealth());
}
mod choices;
