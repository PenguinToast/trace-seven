//! tests/ai/historicalDamage.test.ts. Card choices are always made from
//! the Runner's visible actions and the authorized opposing list.
use super::*;

pub(super) fn listed_position(setup: Value, list: &[(&str, u16)]) -> Pilot {
    let mut p = access_position(setup);
    p.opponent = list.iter().map(|(key, n)| (id(key).unwrap(), *n)).collect();
    p
}
pub(super) fn attack(p: &mut Pilot, server: &str) {
    // These reference scenarios start with makeRun, after the launch
    // click would be paid. Preserve that exact number of spare clicks.
    p.game.runner.clicks += 1;
    p.apply(Action::Run(server.to_owned()));
    settle(p);
}
fn claimed(p: &Pilot, print: &str) -> bool {
    p.game.runner.scored.iter().any(|c| c.id.name() == print)
}
fn run_remote(p: &mut Pilot) {
    let offer = p.step();
    assert_eq!(offer.server.as_deref(), Some("remote1"), "{offer:?}");
    settle(p);
}

#[test]
fn one_click_can_switch_off_a_double_tag_attack_without_removing_every_tag() {
    let mut p = listed_position(
        json!({"clicks":1,"runner":{"tags":2,"credits":2,"hand":vec!["sure_gamble";3]}}),
        &[("boom", 1)],
    );
    let v = p.observe();
    p.memory.knowledge.observe(&v, ARCHITECT, true);
    let seat = Seat::new(&v, &p.memory, p.context());
    assert_eq!(seat.tag_damage(1), 0);
    assert_eq!(seat.tag_damage(2), 7);
    assert_eq!(p.pick().kind, "remove-tag");
}

#[test]
fn a_clear_leaves_a_hosted_tag_but_nothing_to_spend_on_damage() {
    let mut p = listed_position(
        json!({"corp":{"hand":["mca_informant"],"credits":10},"runner":{"tags":1},"rig":["kati_jones"]}),
        &[
            ("boom", 1),
            ("end_of_the_line", 1),
            ("high_profile_target", 1),
        ],
    );
    let mut condition = p.game.corp.hand.pop().unwrap();
    condition.faceup = true;
    condition.host = Some(p.game.rig[0].uid);
    p.game.hosted.push(condition);
    let v = p.observe();
    p.memory.knowledge.observe(&v, ARCHITECT, true);
    let seat = Seat::new(&v, &p.memory, p.context());
    assert_eq!(seat.tag_damage(1), 7);
    assert!(seat.lethal_tag_follow_up(3, 10, 1));
    assert_eq!(seat.tag_damage(0), 2);
    assert!(!seat.lethal_tag_follow_up(3, 10, 0));
}

#[test]
fn obokata_is_payable_at_match_point_but_retaliation_would_kill_an_earlier_steal() {
    let mut p = listed_position(
        json!({"corp":{"identity":"jinteki_personal_evolution","hand":["obokata_protocol"]},"runner":{"hand":vec!["sure_gamble";4]}}),
        &[("obokata_protocol", 1)],
    );
    let uid = p.game.corp.hand[0].uid;
    attack(&mut p, "hq");
    assert!(p.game.corp.hand.iter().any(|c| c.uid == uid));
    p.game.runner.points = 4;
    attack(&mut p, "hq");
    assert_eq!(p.game.winner, Some(Runner));
    assert!(p.game.runner.hand.is_empty());
}

#[test]
fn estimate_all_junebug_counters_and_charge_only_local_steal_taxes() {
    let mut p = listed_position(
        json!({"servers":[
            {"id":"remote1","root":[{"id":"project_junebug","counters":{"advancement":3}}]},
            {"id":"remote2","root":["napd_contract",{"id":"red_herrings","rezzed":true}]}
        ]}),
        &[
            ("project_junebug", 1),
            ("napd_contract", 2),
            ("red_herrings", 1),
        ],
    );
    let v = p.observe();
    let prize = id("napd_contract").unwrap();
    let site = v.servers.iter().find(|s| s.id == "remote2").unwrap();
    let root = site.root.iter().find(|p| !p.rezzed).unwrap();
    p.memory
        .knowledge
        .observed_roots()
        .insert(root.uid.clone(), prize);
    p.memory.knowledge.observe(&v, ARCHITECT, true);
    let x = Seat::new(&v, &p.memory, p.context());
    assert_eq!(x.ambush_buffer(x.server("remote1")), 6);
    let exposed = |s: &Server| {
        let (credits, clicks, cards) = x.future_steal(s, prize)?;
        (credits <= 4 && clicks <= 2 && cards <= 5)
            .then(|| crate::prizes::prize(prize, false))
            .flatten()
    };
    assert_eq!(exposed(site), None);
    assert_eq!(exposed(x.server("hq")), Some(2));
}

#[test]
fn spend_armor_before_trashing_the_entire_grip_and_sanctuary() {
    let mut p = access_position(json!({
        "corp":{"hand":["scorched_earth"]},"runner":{"hand":["sure_gamble"],"tags":1},
        "rig":["citadel_sanctuary",{"id":"plascrete_carapace","counters":{"power":4}}]
    }));
    p.game.side = trace7_rules::Side::Corp;
    p.game.active = p.game.side;
    let action = p
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Play { .. }))
        .unwrap();
    p.apply(action);
    settle(&mut p);
    assert_eq!(p.game.runner.hand.len(), 1);
    assert!(
        p.game
            .rig
            .iter()
            .any(|p| p.id.name() == "citadel_sanctuary")
    );
}

#[test]
fn host_the_unaffordable_agenda_then_take_an_immediate_winning_steal() {
    let mut p = listed_position(
        json!({"corp":{"hand":["napd_contract","napd_contract"]},"runner":{"credits":3},"rig":["film_critic"]}),
        &[("napd_contract", 2)],
    );
    let critic = p.game.rig[0].uid;
    attack(&mut p, "hq");
    assert!(p.game.hosted.iter().any(|c| c.host == Some(critic)));
    assert_eq!(p.step().id, id("film_critic").ok());
    settle(&mut p);
    p.game.runner.points += 2;
    p.game.runner.credits = 4;
    attack(&mut p, "hq");
    assert_eq!(p.game.winner, Some(Runner));
}

fn grid(name: &str, rezzed: bool, credits: i16, clicks: u8, card: &str) -> Pilot {
    listed_position(
        json!({"clicks":clicks,"runner":{"credits":credits,"hand":vec![card;4]},"corp":{"identity":"nbn_controlling_the_message"},"servers":[{"id":"remote1","root":[{"id":name,"rezzed":rezzed}]}]}),
        &[(name, 3), ("project_beale", 3)],
    )
}

#[test]
fn remove_a_revealed_fast_advance_grid_on_the_last_click() {
    let mut p = grid("sansan_city_grid", true, 6, 1, "sure_gamble");
    run_remote(&mut p);
    assert!(
        p.game
            .corp
            .discard
            .iter()
            .any(|p| p.id.name() == "sansan_city_grid")
    );
}
#[test]
fn fund_a_grid_trash_before_committing_the_run_on_a_scoring_remote() {
    for (name, revealed) in [
        ("reboot_sansan_city_grid", false),
        ("sansan_city_grid", true),
    ] {
        let cost = id(name).unwrap().card().trash.unwrap();
        let mut p = grid(name, revealed, cost - 1, 2, "diesel");
        assert_eq!(p.step().kind, "credit");
        settle(&mut p);
        run_remote(&mut p);
        assert!(p.game.corp.discard.iter().any(|p| p.id.name() == name));
    }
}

const CTM: &str = "nbn_controlling_the_message";

#[test]
fn reserve_the_likely_advanced_steal_fee_and_click_after_paying_for_ice() {
    for (name, fee, clicks) in [
        ("napd_contract", 4, 0),
        ("reboot_napd_contract", 3, 0),
        ("ikawah_project", 2, 1),
    ] {
        let counters = id(name).unwrap().card().advancement.unwrap() - 3;
        let mut p = listed_position(
            json!({"clicks":2+clicks,"corp":{"identity":CTM},
                "runner":{"credits":fee,"hand":vec!["diesel";4]},"rig":["corroder"],
                "servers":[{"id":"remote1","root":[{"id":name,"counters":{"advancement":counters}}],"ice":[{"id":"ice_wall","rezzed":true}]}]
            }),
            &[(name, 3), ("project_beale", 3), ("ice_wall", 3)],
        );
        assert_eq!(p.step().kind, "credit", "{name}");
        settle(&mut p);
        run_remote(&mut p);
        assert!(claimed(&p, name));
    }
}

fn bioroid(prize: &str, inner: Option<&str>, grip: Vec<&str>, list: &[(&str, u16)]) -> Pilot {
    let mut ice = vec![];
    if let Some(layer) = inner {
        ice.push(json!({"id":layer,"rezzed":true}));
    }
    ice.push(json!({"id":"eli_1_0","rezzed":true}));
    let mut setup = json!({"clicks":3,"runner":{"credits":4,"hand":grip},"rig":["corroder"],
        "servers":[{"id":"remote1","root":[{"id":prize,"counters":{"advancement":1}}],"ice":ice}]});
    if inner.is_none() {
        setup["corp"] = json!({"identity":CTM});
    }
    listed_position(setup, list)
}

#[test]
fn click_through_the_last_bioroid_to_preserve_steal_credits() {
    let mut p = bioroid(
        "reboot_napd_contract",
        None,
        vec!["diesel"; 4],
        &[
            ("reboot_napd_contract", 3),
            ("project_beale", 3),
            ("eli_1_0", 3),
        ],
    );
    run_remote(&mut p);
    assert!(claimed(&p, "reboot_napd_contract"));
    assert_eq!(p.game.runner.clicks, 0);
}

#[test]
fn price_the_inner_ice_and_access_damage_before_spending_clicks_on_a_bioroid() {
    let mut p = bioroid(
        "reboot_fetal_ai",
        Some("pup"),
        vec!["sure_gamble"; 2],
        &[("reboot_fetal_ai", 3), ("eli_1_0", 3), ("pup", 2)],
    );
    run_remote(&mut p);
    assert!(claimed(&p, "reboot_fetal_ai"));
    assert_eq!(p.game.runner.credits, 0);
    assert_eq!(p.game.runner.clicks, 0);
}

#[test]
fn keep_all_clicks_for_the_deeper_stop() {
    let mut p = bioroid(
        "project_atlas",
        Some("turing"),
        vec![],
        &[
            ("project_atlas", 1),
            ("reboot_napd_contract", 3),
            ("eli_1_0", 2),
            ("turing", 1),
        ],
    );
    attack(&mut p, "remote1");
    assert!(claimed(&p, "project_atlas"));
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn reserve_the_blind_hq_breach_fee_without_losing_a_required_click() {
    for (name, cash, remaining) in [("napd_contract", 4, 0), ("ikawah_project", 6, 1)] {
        let mut p = listed_position(
            json!({"clicks":2,"corp":{"hand":[name]},"runner":{"credits":cash},"rig":["corroder"],
            "servers":[{"id":"hq","ice":[{"id":"eli_1_0","rezzed":true}]}]}),
            &[(name, 2), ("eli_1_0", 3), ("hedge_fund", 3)],
        );
        attack(&mut p, "hq");
        assert!(claimed(&p, name), "{name}");
        assert_eq!(p.game.runner.credits, 0);
        assert_eq!(p.game.runner.clicks, remaining);
    }
}

#[test]
fn preserve_temporary_credits_for_the_known_top_agenda() {
    let mut p = listed_position(
        json!({"corp":{"hand":["eli_1_0"],"deck":["napd_contract"]},"runner":{"credits":0},"rig":["corroder"]}),
        &[("napd_contract", 1), ("eli_1_0", 3), ("hedge_fund", 3)],
    );
    attack(&mut p, "rd");
    assert_eq!(p.game.corp.deck[0].id.name(), "napd_contract");
    let mut ice = p.game.corp.hand.remove(0);
    ice.rezzed = true;
    ice.faceup = true;
    ice.installed = p.game.serial;
    p.game.server_mut("rd").unwrap().ice.push(ice);
    p.game.bad_pub = 4;
    p.game.runner.clicks = 2;
    attack(&mut p, "rd");
    assert!(claimed(&p, "napd_contract"));
    assert_eq!(p.game.runner.clicks, 0);
}
