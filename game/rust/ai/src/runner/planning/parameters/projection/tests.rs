//! tests/ai/hostProjection.test.ts
use super::*;
use crate::tests::pilot::Pilot;
use serde_json::{Value, json};
use trace7_rules::{Phase, id};

fn position(servers: Value, rig: &[&str], opponent: &[(&str, u16)]) -> Pilot {
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,
        "corp":{"identity":"weyland_consortium_building_a_better_world","credits":30,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8]},
        "servers":servers,"rig":rig
    }));
    p.game.turn = 1;
    p.game.serial = 2;
    p.game.goal = 6;
    p.game.phase = Phase::Action;
    p.opponent = opponent.iter().map(|(k, c)| (id(k).unwrap(), *c)).collect();
    p
}
#[test]
fn grow_on_an_unknown_host_but_keep_the_suppressing_ice_in_the_pool() {
    let p = position(
        json!([{"id":"remote1","ice":[{"id":"hadrians_wall","rezzed":false}]}]),
        &[],
        &[("hadrians_wall", 1), ("magnet", 1), ("project_atlas", 1)],
    );
    let v = p.observe();
    let actor = Seat::new(&v, &p.memory, p.context());
    let site = actor.server("remote1");
    let choices = |id| {
        site.ice
            .iter()
            .filter(|p| eligible(id, p))
            .map(|p| p.uid.as_str())
            .collect::<Vec<_>>()
    };
    let virus = id("botulus").unwrap();
    assert!(choices(id("parasite").unwrap()).is_empty());
    assert_eq!(choices(virus), [site.ice[0].uid.as_str()]);
    assert_eq!(actor.hosted_odds(virus, site, &site.ice[0], 0, 30), 0.);
    assert_eq!(actor.hosted_odds(virus, site, &site.ice[0], 1, 30), 0.5);
    assert_eq!(site.ice[0].id, None);
}

#[test]
fn a_projected_rez_keeps_tools_active_when_the_host_loses_its_text() {
    let mut p = position(
        json!([{"id":"rd","ice":["magnet"]}]),
        &["botulus", "hush"],
        &[],
    );
    let host = p.game.server("rd").unwrap().ice[0].uid;
    p.game.rig[0].host = Some(host);
    for blank in [false, true, false] {
        p.game.rig[1].host = blank.then_some(host);
        for side in [trace7_rules::Side::Corp, trace7_rules::Side::Runner] {
            p.game.side = side;
            let v = p.observe();
            let site = v.servers.iter().find(|s| s.id == "rd").unwrap();
            let ice = &site.ice[0];
            let guard = crate::runner::horizon::possible_layer(ice, id("magnet").unwrap(), "rd");
            let active = |p: &Seen| p.id == id("botulus").ok() && p.live_text().is_some();
            assert_eq!(ice.hosted.iter().any(active), blank);
            assert_eq!(guard.hosted.iter().any(active), blank);
        }
    }
}

#[test]
fn a_remembered_guard_can_only_reject_a_hosted_program_while_rezzed() {
    let program = id("botulus").unwrap();
    let mut guard = Seen {
        seen_id: id("tithonium").ok(),
        ..Default::default()
    };
    assert!(eligible(program, &guard));
    guard.id = guard.seen_id.take();
    guard.rezzed = true;
    assert!(!eligible(program, &guard));
    guard.suppressed = true;
    assert!(eligible(program, &guard));
    guard.suppressed = false;
    assert!(!eligible(program, &guard));
}

#[test]
fn release_memory_after_immediate_destruction_but_keep_untrashable_ice_below_zero() {
    let p = position(
        json!([{"id":"remote1","ice":["ice_wall","architect"]}]),
        &["grimoire"],
        &[],
    );
    let v = p.observe();
    let actor = Seat::new(&v, &p.memory, p.context());
    let site = actor.server("remote1");
    let virus = id("parasite").unwrap();
    let wall = Attachment::project(&actor, virus, &site.ice[0], 0).unwrap();
    assert_eq!(site.ice.len() - usize::from(wall.removed), 1);
    assert_eq!(wall.memory(&actor, 0).unused(), 6);
    let fixed = Attachment::project(&actor, virus, &site.ice[1], 4).unwrap();
    assert_eq!(site.ice.len() - usize::from(fixed.removed), 2);
    assert_eq!(fixed.memory(&actor, 0).unused(), 5);
    assert!(fixed.strength.unwrap() <= 0);
    let mut blank = site.ice[1].clone();
    blank.suppressed = true;
    let removed = Attachment::project(&actor, virus, &blank, 4).unwrap();
    assert!(removed.removed);
    assert_eq!(removed.memory(&actor, 0).unused(), 6);
}

#[test]
fn a_move_ability_needs_an_extra_click_after_installation() {
    let mut p = position(
        json!([{"id":"hq","ice":["ice_wall","ice_wall"]}]),
        &[],
        &[("ice_wall", 2), ("project_atlas", 1)],
    );
    p.game.runner.clicks = 1;
    let v = p.observe();
    let actor = Seat::new(&v, &p.memory, p.context());
    let site = actor.server("hq");
    let knight = id("knight").unwrap();
    assert!(
        site.ice
            .iter()
            .all(|host| actor.hosted_odds(knight, site, host, 0, 30) == 0.)
    );
    let projected = Seen {
        id: Some(knight),
        installed_this_turn: true,
        ..Default::default()
    };
    assert!(
        site.ice
            .iter()
            .all(|ice| actor.breaker_price(&projected, ice).is_none())
    );
}

#[test]
fn a_server_bound_program_breaks_every_layer_of_its_server_only() {
    let p = position(
        json!([{"id":"rd","ice":["guard","guard"]},{"id":"hq","ice":["guard"]}]),
        &[],
        &[("guard", 3), ("project_atlas", 1)],
    );
    let v = p.observe();
    let actor = Seat::new(&v, &p.memory, p.context());
    let rd = actor.server("rd");
    let id = id("living_mural").unwrap();
    let guard = &rd.ice[0];
    assert!(eligible(id, guard));
    let tool = Attachment::project(&actor, id, guard, 0).unwrap();
    assert!(tool.funds(&actor, rd, 30));
    assert!(!tool.funds(&actor, actor.server("hq"), 30));
}

#[test]
fn attaching_a_virus_leaves_only_one_break_per_remaining_power_counter() {
    let mut p = position(
        json!([{"id":"remote1","ice":["lotus_field","ice_wall","ice_wall"]}]),
        &["cerberus_lady_h1"],
        &[("ice_wall", 2), ("lotus_field", 1), ("project_atlas", 1)],
    );
    for n in [1, 2] {
        p.game.rig[0].power = n;
        let v = p.observe();
        let actor = Seat::new(&v, &p.memory, p.context());
        let site = actor.server("remote1");
        assert_eq!(
            actor.improves_host(id("botulus").unwrap(), site, &site.ice[0], 0, 30),
            n == 2,
        );
    }
}

#[test]
fn hosted_counters_cover_the_stop_but_not_entry() {
    let p = position(
        json!([{"id":"remote1","ice":[{"id":"tollbooth","rezzed":true}]}]),
        &["gordian_blade"],
        &[("tollbooth", 1), ("project_atlas", 1)],
    );
    let v = p.observe();
    let actor = Seat::new(&v, &p.memory, p.context());
    let site = actor.server("remote1");
    let guard = &site.ice[0];
    let funds = |cash| crate::runner::RouteFunds::new(cash, 0, actor.runner_accounts(site).program);
    assert!(actor.closed_guard(guard, funds(6), None));
    assert!(!actor.closed_guard(guard, funds(7), None));
    let virus = id("botulus").unwrap();
    assert_eq!(actor.hosted_odds(virus, site, guard, 1, 2), 0.);
    assert_eq!(actor.hosted_odds(virus, site, guard, 1, 3), 1.);
}

#[test]
fn buy_coverage_for_a_closed_lane_and_a_click_refund_on_a_payable_lane() {
    let mut p = position(
        json!([
            {"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]},
            {"id":"rd","ice":[{"id":"lotus_field","rezzed":true}]}
        ]),
        &["gordian_blade"],
        &[("ice_wall", 1), ("lotus_field", 1), ("project_atlas", 1)],
    );
    for name in ["chromatophores", "hush", "pichacao"] {
        let mut card = p.game.runner.deck.pop().unwrap();
        card.id = id(name).unwrap();
        p.game.runner.hand.push(card);
    }
    let card = p.game.corp.deck.pop().unwrap();
    p.game.corp.hand.push(card);
    let v = p.observe();
    let actor = Seat::new(&v, &p.memory, p.context());
    let chosen = |name: &str| {
        actor
            .host_investment(id(name).unwrap(), 20)
            .map(|(_, host)| host.uid.clone())
    };
    let wall = &actor.server("hq").ice[0];
    assert_eq!(chosen("chromatophores"), Some(wall.uid.clone()));
    // Blanking text leaves the wall's printed end-the-run row intact.
    assert_eq!(chosen("hush"), None);
    assert_eq!(
        chosen("pichacao"),
        Some(actor.server("rd").ice[0].uid.clone())
    );
}
