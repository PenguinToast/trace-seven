//! Choosing between a central and a scoring lane. Use actual install
//! offers to capture the cost of the next layer and the public breaker mix.
use super::office::{Office, pool};
use crate::Seat;
use trace7_rules::{Uid, id};

const WALL: &str = "palisade";
const OFFICE: &str = "offworld_office";
const PROJECT: &str = "project_ingatan";
const FUND: &str = "hedge_fund";
const SMOKE: &str = "semak_samun";

fn breaker(clicks: u8, bank: i16) -> Office {
    let mut t = Office::listed(&[("malandragem", 1), ("curupira", 1), ("sure_gamble", 3)]);
    t.game.corp.clicks = clicks;
    t.game.corp.credits = bank;
    let m = t.rig("malandragem");
    t.game.piece_mut(m).unwrap().power = 2;
    t.rig("curupira");
    for _ in 0..3 {
        t.add("sure_gamble");
    }
    t
}

fn pick_site(t: &Office) -> Option<String> {
    t.pick().server
}

fn stage(t: &mut Office, uid: Uid, destination: &str) {
    let handle = t.handle(uid).unwrap();
    t.choose(|a| {
        a.kind == "play"
            && a.card.as_ref() == Some(&handle)
            && a.server.as_deref() == Some(destination)
    });
    t.settle();
    assert!(!t.in_hq(uid));
}

#[test]
fn a_single_bypass_calls_for_two_layers_unless_leaving_hq_fatal() {
    let mut t = breaker(2, 13);
    t.game.runner.credits = 0;
    t.add("daily_casts");
    t.opponent.insert(id("daily_casts").unwrap(), 1);
    t.live(SMOKE, "hq");
    t.live(SMOKE, "hq");
    t.live("anemone", "rd");
    t.live("flyswatter", "rd");
    let ice = [t.add(SMOKE), t.add("phoneutria")];
    t.add("fujii_asset_retrieval");
    t.add("false_lead");
    t.game.runner.points = t.game.goal - 1;
    assert_eq!(pick_site(&t).as_deref(), Some("hq"));
    t.game.runner.points = 0;
    let a = t.pick();
    assert_eq!(a.server.as_deref(), Some("new"), "{a:?}");
    let i = ice.iter().position(|&p| t.handle(p) == a.card).unwrap();
    stage(&mut t, ice[i], "new");
    assert_eq!(t.game.corp.clicks, 1);
    let next = t.pick();
    assert_eq!(next.server, Some(t.site(ice[i])), "{next:?}");
    assert_eq!(next.card, t.handle(ice[1 - i]));
}

#[test]
fn a_surplus_asset_can_make_way_for_a_protected_score() {
    let mut t = Office::listed(&[("gauss", 1), ("sure_gamble", 8)]);
    let p = t.live(WALL, "new");
    let room = t.site(p);
    t.live("balanced_coverage", &room);
    let prize = t.add(OFFICE);
    assert_ne!(t.pick().card, t.handle(prize));
    t.live("balanced_coverage", "new");
    let a = t.pick();
    assert_eq!(a.card, t.handle(prize), "{a:?}");
    assert_eq!(a.server, Some(room));
    t.rig("gauss");
    assert_ne!(t.pick().card, t.handle(prize));
}

#[test]
fn threaten_the_smallest_score_only_behind_comparable_protection() {
    let mut t = breaker(3, 19);
    t.game.runner.credits = 1;
    let p = t.put("phoneutria", "new");
    let room = t.site(p);
    t.put(SMOKE, &room);
    t.live(SMOKE, "hq");
    t.put(SMOKE, "hq");
    for title in [
        "fujii_asset_retrieval",
        "see_how_they_run",
        "longevity_serum",
        "false_lead",
        "false_lead",
    ] {
        t.add(title);
    }
    let a = t.pick();
    assert_eq!(a.id, id("false_lead").ok(), "{a:?}");
    assert_eq!(a.server.as_ref(), Some(&room));
    t.live(WALL, "hq");
    t.live(WALL, "hq");
    assert_ne!(pick_site(&t), Some(room));
}

#[test]
fn an_extra_hq_layer_must_deny_the_steal_without_costing_tomorrows_score() {
    let mut t = Office::listed(&[("gauss", 1)]);
    t.game.corp.clicks = 1;
    t.game.runner.credits = 16;
    let p = t.put(WALL, "new");
    let prize = t.put(OFFICE, &t.site(p));
    t.add(PROJECT);
    t.add(WALL);
    t.add(FUND);
    t.game.corp.credits = 6;
    assert_eq!(t.pick().kind, "advance");
    t.game.piece_mut(prize).unwrap().advancement = 1;
    t.game.corp.credits = 5;
    assert_eq!(t.pick().id, id(FUND).ok());
    t.game.corp.credits = 6;
    assert_eq!(pick_site(&t).as_deref(), Some("hq"));
    t.rig("gauss");
    assert_eq!(t.pick().id, id(FUND).ok());
}

#[test]
fn guard_rd_with_the_spare_click_only_against_conduit() {
    let mut t = Office::listed(&[("gauss", 1), ("conduit", 1)]);
    t.game.corp.clicks = 1;
    t.game.corp.credits = 8;
    let p = t.put(WALL, "new");
    t.put(PROJECT, &t.site(p));
    t.add(WALL);
    t.add(FUND);
    t.top(OFFICE);
    t.top(OFFICE);
    t.own = pool(&[(WALL, 2), (FUND, 9), (OFFICE, 2), (PROJECT, 1)]);
    assert_eq!(t.pick().id, id(FUND).ok());
    t.rig("conduit");
    assert_eq!(pick_site(&t).as_deref(), Some("rd"));
}

#[test]
fn a_second_remote_layer_must_answer_the_listed_breaker_and_fund_the_score() {
    let mut t = Office::listed(&[("boomerang", 2)]);
    t.game.corp.clicks = 2;
    t.game.runner.credits = 8;
    t.game.runner.points = t.game.goal - 2;
    let p = t.live(WALL, "new");
    let room = t.site(p);
    t.add(PROJECT);
    let layer = t.add(WALL);
    t.add("end_of_the_line");
    for _ in 0..5 {
        t.add("sure_gamble");
    }
    t.game.corp.credits = 12;
    assert_eq!(pick_site(&t).as_ref(), Some(&room));
    t.opponent.insert(id("gauss").unwrap(), 2);
    assert_eq!(pick_site(&t).as_deref(), Some("hq"));
    t.opponent.remove(&id("gauss").unwrap());
    t.game.corp.credits = 5;
    assert_eq!(pick_site(&t).as_deref(), Some("hq"));
    stage(&mut t, layer, &room);
    assert_eq!(t.game.corp.clicks, 1);
    t.game.corp.credits = 11;
    assert_eq!(t.pick().id, id(PROJECT).ok());
}

#[test]
fn reinforce_only_when_the_fracter_cannot_afford_both_layers() {
    let mut t = Office::listed(&[("gauss", 1), ("sure_gamble", 1)]);
    t.live("pharos", "hq");
    t.rig("gauss");
    t.game.corp.credits = 10;
    t.game.runner.points = t.game.goal - 2;
    t.add("pharos");
    t.add(OFFICE);
    t.add(OFFICE);
    t.add("end_of_the_line");
    t.game.runner.credits = 3;
    assert_eq!(pick_site(&t).as_deref(), Some("hq"));
    t.game.runner.credits = 20;
    assert_eq!(pick_site(&t).as_deref(), Some("new"));
}

#[test]
fn open_a_room_only_when_the_rez_and_all_four_advances_are_payable() {
    let mut t = Office::listed(&[("unity", 1)]);
    t.game.runner.credits = 6;
    let ice = t.add(WALL);
    t.add(OFFICE);
    t.add(OFFICE);
    t.game.corp.credits = 6;
    assert_eq!(pick_site(&t).as_deref(), Some("hq"));
    t.game.corp.credits = 7;
    assert_eq!(pick_site(&t).as_deref(), Some("new"));
    stage(&mut t, ice, "new");
    assert_eq!(t.game.corp.clicks, 2);
    let a = t.pick();
    assert_eq!(a.server, Some(t.site(ice)));
    assert_eq!(a.id, id(OFFICE).ok());
}

#[test]
fn play_the_archives_copy_to_keep_three_clicks_for_the_room() {
    let mut t = Office::listed(&[("unity", 1)]);
    t.game.corp.credits = 7;
    t.add(WALL);
    t.add(OFFICE);
    t.add("petty_cash");
    let p = t.copy("petty_cash");
    let uid = p.uid;
    t.game.corp.discard.push(p);
    let handle = t.handle(uid).unwrap();
    let first = t.act();
    assert_eq!(first.card, Some(handle), "{first:?}");
    assert_eq!(t.game.corp.clicks, 3);
    assert_eq!(t.game.corp.credits, 9);
    assert_eq!(pick_site(&t).as_deref(), Some("new"));
}

#[test]
fn a_sparse_ice_list_prepares_a_room_before_the_double_advance_turn() {
    let mut t = Office::listed(&[("unity", 1)]);
    t.game.corp.credits = 15;
    t.game.corp.clicks = 1;
    t.live(WALL, "hq");
    t.live(WALL, "rd");
    t.add(WALL);
    t.add("melies_city_luxury_line");
    t.own = pool(&[
        (WALL, 3),
        ("melies_city_luxury_line", 3),
        ("nico_campaign", 3),
        ("regolith_mining_license", 3),
        (FUND, 3),
    ]);
    assert_eq!(pick_site(&t).as_deref(), Some("new"));
}

fn quote(t: &Office, ice: Uid, site: &str) -> f64 {
    let view = t.observe();
    let handle = t.handle(ice);
    let a = view
        .offers
        .iter()
        .find(|a| a.kind == "play" && a.server.as_deref() == Some(site) && a.card == handle)
        .expect("missing install");
    let memory = t.memory.observed(&view);
    let x = Seat::new(&view, &memory, t.context());
    x.ice_install(a, a.id.unwrap().card(), x.server(site))
}

#[test]
fn a_nested_encounter_is_not_itself_an_additional_break_on_the_route() {
    let mut t = Office::standard();
    t.live("diviner", "rd");
    let ice = t.add("konjin");
    t.game.corp.credits = 12;
    assert_eq!(quote(&t, ice, "rd"), 0.);
}

#[test]
fn a_rez_forecast_counts_the_powered_stops_before_the_printed_self_trash() {
    let mut t = Office::standard();
    let uid = t.add("envelopment");
    let view = t.observe();
    let seat = Seat::new(&view, &t.memory, t.context());
    let card = seat
        .hand
        .iter()
        .find(|p| t.handle(uid).as_ref() == Some(&p.uid))
        .unwrap();
    let site = seat.server("rd");
    let rows = seat.forecast_stop_rows(card, site).unwrap().subs;
    assert_eq!(rows.len(), 5);
    assert!(rows[..4].iter().all(|row| row.displayed_end));
    assert!(!rows[4].displayed_end);
    assert!(seat.coverage_after(site, 20, Some(card)).stop);
    assert_eq!(t.piece(uid).power, 0);
}

#[test]
fn a_possible_sentry_breaker_does_not_devalue_the_cheaper_hq_guard() {
    let mut t = Office::listed(&[("mimic", 1), ("sure_gamble", 3)]);
    t.game.corp.credits = 7;
    t.game.corp.clicks = 1;
    t.game.runner.credits = 5;
    t.put("reboot_rototurret", "rd");
    t.put("next_silver", "new");
    let turret = t.add("reboot_rototurret");
    let engine = t.add("reboot_little_engine");
    for _ in 0..3 {
        t.add("sure_gamble");
    }
    assert!(quote(&t, turret, "hq") > quote(&t, engine, "hq"));
}

#[test]
fn the_install_cost_cannot_leave_a_more_valuable_inner_layer_unfunded() {
    let mut t = Office::listed(&[("red_team", 3)]);
    t.game.corp.clicks = 1;
    t.put(WALL, "hq");
    let ice = t.add("virtual_service_agent");
    t.add(OFFICE);
    t.game.corp.credits = 3;
    assert_eq!(quote(&t, ice, "hq"), 0.);
    t.game.corp.credits = 6;
    assert_ne!(quote(&t, ice, "hq"), 0.);
}

#[test]
fn reinforce_rd_while_listed_multiaccess_and_prizes_remain() {
    let mut t = Office::new();
    t.identity("nbn_reality_plus");
    t.game.runner.identity.id = id("rene_loup_arcemont_party_animal").unwrap();
    t.game.corp.clicks = 1;
    t.live("tithe", "rd");
    let ice = t.add(WALL);
    t.add("sure_gamble");
    t.add("sure_gamble");
    let priority = |t: &mut Office, n, m| {
        t.own = pool(&[(FUND, 8 - m), ("tithe", 1), (WALL, 1), (OFFICE, m)]);
        t.opponent = pool(&[("finality", n), ("sure_gamble", 10 - n)]);
        quote(t, ice, "rd")
    };
    assert!(priority(&mut t, 3, 1) > 10.);
    assert!(priority(&mut t, 0, 1) < 10.);
    assert!(priority(&mut t, 3, 0) < 10.);
    for _ in 0..3 {
        let mut p = t.copy("finality");
        p.faceup = true;
        t.game.runner.discard.push(p);
    }
    assert_eq!(priority(&mut t, 3, 1), priority(&mut t, 0, 1));
}

#[test]
fn only_a_remote_advances_the_spread_strategy_when_the_ice_is_unfunded() {
    let mut t = Office::listed(&[("red_team", 3)]);
    t.game.corp.clicks = 1;
    let p = t.put("regolith_mining_license", "new");
    let ice = t.add(WALL);
    t.game.corp.credits = 0;
    t.own = pool(&[
        (FUND, 6),
        ("fully_operational", 2),
        ("regolith_mining_license", 1),
        (WALL, 1),
    ]);
    assert_ne!(quote(&t, ice, &t.site(p)), 0.);
    assert_eq!(quote(&t, ice, "rd"), 0.);
}

#[test]
fn model_an_ambush_like_a_winning_score_even_at_the_extreme_policy_roll() {
    for title in [
        "cerebral_overwriter",
        "reboot_cerebral_overwriter",
        "urtica_cipher",
    ] {
        let mut t = Office::listed(&[("cleaver", 1), ("sure_gamble", 1)]);
        t.game.corp.credits = if title == "urtica_cipher" { 4 } else { 7 };
        t.game.runner.credits = 20;
        t.game.runner.points = t.game.goal - 2;
        t.game.corp.points = t.game.goal - 2;
        t.rig("cleaver");
        t.add("sure_gamble");
        let p = t.live(WALL, "new");
        let room = t.site(p);
        t.put(WALL, "new");
        t.live("anemone", "hq");
        for _ in 0..3 {
            t.add("seamless_launch");
        }
        t.add("melies_city_luxury_line");
        let ambush = t.add(title);
        t.add(PROJECT);
        t.roll = Some(0.999);
        let a = t.pick();
        assert_eq!(a.card, t.handle(ambush), "{title}: {a:?}");
        assert_eq!(a.server.as_ref(), Some(&room));
        stage(&mut t, ambush, &room);
        assert_eq!(t.pick().kind, "advance", "{title}");
    }
}

#[test]
fn scarce_ice_guards_the_exposed_advance_tool_before_adding_a_central_layer() {
    let mut t = Office::listed(&[("sure_gamble", 3)]);
    t.game.corp.credits = 12;
    t.game.corp.clicks = 1;
    t.own = pool(&[
        ("nico_campaign", 3),
        ("spin_doctor", 3),
        ("the_holo_man", 1),
        (WALL, 3),
        (FUND, 3),
        (OFFICE, 3),
    ]);
    t.live(WALL, "hq");
    t.live(WALL, "rd");
    let support = t.live("the_holo_man", "new");
    let guard = t.add(WALL);
    let next = t.pick();
    assert_eq!(next.card, t.handle(guard));
    assert_eq!(next.server, Some(t.site(support)));
}

#[test]
fn advancement_from_occupied_remotes_reserves_one_defended_scoring_lane() {
    let mut t = Office::listed(&[("sure_gamble", 3)]);
    t.game.corp.credits = 8;
    t.game.corp.clicks = 1;
    t.own = pool(&[
        ("flood_the_market", 3),
        ("nico_campaign", 3),
        ("spin_doctor", 3),
        (WALL, 3),
        ("whitespace", 3),
        (OFFICE, 2),
    ]);
    t.live("whitespace", "hq");
    t.live("whitespace", "rd");
    let campaign = t.live("nico_campaign", "new");
    t.add(OFFICE);
    let guard = t.add(WALL);
    assert_eq!(t.pick().server.as_deref(), Some("new"));
    t.live("whitespace", "new");
    let next = t.pick();
    assert_eq!(next.card, t.handle(guard));
    assert_eq!(next.server, Some(t.site(campaign)));
}
