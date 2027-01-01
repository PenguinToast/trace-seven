//! tests/matches/upgradesPassive.test.ts. Use the same Pressure Test deal for
//! every position. Board submits each paid action on a reopened copy too.
use super::super::cost_cases::{attack, break_row, choose, pick_action, position, resolve, rez};
use super::{Board, Corp, Runner, has, through};
use crate::{Action, Event, Kind, Piece, Server, Side, id, run, view};
use serde_json::{Value, json};

fn open(ice: &str, setup: Value, active: Side) -> Board {
    let mut b = Board::open(position(json!(ice), setup, active));
    b.until_action();
    b
}

fn site<'a>(b: &'a Board, name: &str) -> &'a Server {
    b.game.server(name).unwrap()
}

fn live(print: &str) -> Value {
    json!({"id":print,"rezzed":true})
}

fn cost(print: &str) -> i16 {
    id(print).unwrap().card().cost.unwrap()
}

fn trash(print: &str) -> i16 {
    id(print).unwrap().card().trash.unwrap()
}

fn play(b: &mut Board, print: &str, dest: &str) {
    b.choose(|a| a["id"] == print && a["server"] == dest);
}

fn activate(b: &mut Board, print: &str, kind: &str) {
    b.choose(|a| a["id"] == print && a["kind"] == kind);
}

const REMOTE: &[&str] = &["new", "remote1"];
const LOCATIONS: &[(&str, &[&str])] = &[
    ("bamboo_dome", &["rd"]),
    ("bio_vault", REMOTE),
    ("calibration_testing", REMOTE),
    ("flagship", &["hq", "rd"]),
    ("la_costa_grid", REMOTE),
    ("mwanza_city_grid", &["hq", "rd"]),
    ("off_the_grid", REMOTE),
    ("panic_button", &["hq"]),
    ("research_station", &["hq"]),
    ("self_destruct", REMOTE),
    ("the_red_room", &["archives", "hq", "rd"]),
    ("tranquility_home_grid", REMOTE),
    ("tucana", REMOTE),
    ("zato_city_grid", REMOTE),
];

#[test]
fn installation_offers_only_permitted_locations() {
    for &(print, allowed) in LOCATIONS {
        let mut b = open(
            "ice_wall",
            json!({"neighbors":[{"id":"remote1","ice":["pup"]}],"corp":{"hand":[print]}}),
            Corp,
        );
        let offers = b.offers();
        let mut offered: Vec<_> = offers
            .iter()
            .filter(|a| a["id"] == print && a["kind"] == "play")
            .map(|a| a["server"].as_str().unwrap())
            .collect();
        offered.sort_unstable();
        assert_eq!(offered, allowed, "{print}");
        let dest = allowed.last().unwrap();
        play(&mut b, print, dest);
        assert_eq!(site(&b, dest).root[0].id.name(), print);
    }
}

#[test]
fn each_region_displaces_only_the_region_in_its_destination() {
    // The Region subtype covers all 53 reference prints without reading rules text.
    let regions = trace7_catalog::all()
        .iter()
        .filter(|c| c.kind == Kind::Upgrade && !c.formats.is_empty() && c.has_subtype("region"));
    let mut count = 0;
    for region in regions {
        let print = region.id.as_str();
        let server = LOCATIONS
            .iter()
            .find(|(id, _)| *id == print)
            .and_then(|(_, sites)| sites.last().copied())
            .unwrap_or("hq");
        let old = if print == "breaker_bay_grid" {
            "valley_grid"
        } else {
            "breaker_bay_grid"
        };
        let mut b = open(
            "ice_wall",
            json!({"server":server,"root":[old],"neighbors":[{"id":"archives","root":[old]}],"corp":{"hand":[print]}}),
            Corp,
        );
        let previous = site(&b, server).root[0].uid;
        let other = site(&b, "archives").root[0].uid;
        play(&mut b, print, server);
        assert!(has(&b.game.corp.discard, previous), "{print}");
        assert_eq!(site(&b, server).root[0].id.name(), print);
        assert_eq!(site(&b, "archives").root[0].uid, other);
        assert_eq!(site(&b, "archives").root[0].id.name(), old);
        count += 1;
    }
    assert_eq!(count, 53);
}

#[test]
fn local_rez_discounts_distinguish_ice_from_root_cards() {
    for (print, ice_balance, asset_balance) in [
        ("akitaro_watanabe", 15, 12),
        ("breaker_bay_grid", 13, 16),
        ("vovo_ozetti", 15, 14),
    ] {
        let ice = rez("eli_1_0", json!({"root":[live(print)]}));
        assert_eq!(ice.game.corp.credits, ice_balance, "{print}");
        let mut b = open(
            "pup",
            json!({"server":"remote1","root":[live(print),"adonis_campaign"],"corp":{"scored":["project_atlas","project_atlas"]}}),
            Corp,
        );
        activate(&mut b, "adonis_campaign", "rez");
        assert_eq!(b.game.corp.credits, asset_balance, "{print}");
    }
}

#[test]
fn recurring_credits_fund_a_local_advance_or_install_from_zero() {
    for print in ["simone_diego", "dedicated_technician_team"] {
        let mut b = open(
            "ice_wall",
            json!({"root":[print],"corp":{"credits":cost(print),"hand":["eli_1_0"]}}),
            Corp,
        );
        activate(&mut b, print, "rez");
        let bank = site(&b, "hq").root[0].uid;
        assert_eq!(b.game.piece(bank).unwrap().credits, 2);
        if print == "simone_diego" {
            activate(&mut b, "ice_wall", "advance");
            assert_eq!(site(&b, "hq").ice[0].advancement, 1);
        } else {
            play(&mut b, "eli_1_0", "hq");
            choose(&mut b, "decline");
            assert_eq!(site(&b, "hq").ice[1].id.name(), "eli_1_0");
        }
        assert_eq!(b.game.piece(bank).unwrap().credits, 1);
        assert_eq!(b.game.corp.credits, 0);
    }
}

#[test]
fn plaza_and_grid_rez_credits_pay_for_the_protecting_ice() {
    for print in ["khondi_plaza", "mahkota_langit_grid"] {
        let mut b = attack(
            json!({"id":"ice_wall","rezzed":false}),
            json!({"root":[print],"corp":{"credits":cost(print)},
          "neighbors":[{"id":"remote1","ice":["pup"]},{"id":"remote2","ice":["pup"]}]}),
        );
        through(&mut b, |b| b.game.side == Corp);
        activate(&mut b, print, "rez");
        assert_eq!(site(&b, "hq").root[0].credits, 2);
        activate(&mut b, "ice_wall", "rez");
        assert_eq!(b.game.corp.credits, 0);
        assert_eq!(site(&b, "hq").root[0].credits, 1);
        assert!(site(&b, "hq").ice[0].rezzed);
    }
}

fn center_guest(b: &Board) -> &Piece {
    let root = &site(b, "hq").root;
    let guests: Vec<_> = root
        .iter()
        .filter(|p| p.host == Some(root[0].uid))
        .collect();
    assert_eq!(guests.len(), 1);
    guests[0]
}

#[test]
fn awakening_center_hosts_only_bioroids_without_charging_for_a_layer() {
    let mut b = open(
        "pup",
        json!({"root":[live("awakening_center")],"corp":{"credits":0,"hand":["ice_wall","eli_1_0"]}}),
        Corp,
    );
    let dest = format!("host/{}", b.game.handle(&site(&b, "hq").root[0]));
    assert!(
        !b.offers()
            .iter()
            .any(|a| a["id"] == "ice_wall" && a["server"] == dest)
    );
    play(&mut b, "eli_1_0", &dest);
    assert_eq!(center_guest(&b).id.name(), "eli_1_0");
    assert_eq!(site(&b, "hq").ice.len(), 1);
    assert_eq!(b.game.corp.credits, 0);
}

#[test]
fn only_the_first_root_advance_refunds_and_a_discounted_score_enables_rez() {
    let mut b = open(
        "ice_wall",
        json!({"server":"remote1","root":["bio_vault",live("neotokyo_grid")]}),
        Corp,
    );
    for print in ["ice_wall", "bio_vault", "bio_vault"] {
        activate(&mut b, print, "advance");
    }
    assert_eq!(b.game.corp.credits, 14);
    assert_eq!(site(&b, "remote1").root[0].advancement, 2);
    let mut b = open(
        "ice_wall",
        json!({"server":"remote1","root":[{"id":"project_atlas","counters":{"advancement":2}},live("sansan_city_grid"),"hype_machine"]}),
        Corp,
    );
    b.kind("score");
    activate(&mut b, "hype_machine", "rez");
    assert_eq!(b.game.corp.points, 2);
    assert_eq!(b.game.corp.credits, 16 - (cost("hype_machine") - 6).max(0));
}

#[test]
fn research_station_keeps_seven_across_discard() {
    let mut b = open(
        "ice_wall",
        json!({"root":["research_station"],"corp":{"hand":vec!["hedge_fund";7]}}),
        Corp,
    );
    activate(&mut b, "research_station", "rez");
    for _ in 0..3 {
        b.kind("credit");
    }
    b.kind("end-turn");
    assert_eq!(b.game.active, Runner);
    assert_eq!(b.game.corp.hand.len(), 7);
}

fn trash_first(b: &mut Board, server: &str, print: &str) {
    b.run(server);
    through(b, |b| {
        b.game
            .run
            .as_ref()
            .is_some_and(|r| r.phase == run::Window::SelectAccess)
    });
    choose(b, print);
    b.choose(|a| a["access"] == "trash");
}

#[test]
fn stolen_agenda_restrictions_and_triggers_survive_the_upgrade_being_trashed() {
    for print in [
        "ben_musashi",
        "amaze_amusements",
        "old_hollywood_grid",
        "red_herrings",
        "strongbox",
        "daniela_jorge_inacio",
        "tucana",
    ] {
        let mut b = open(
            "ice_wall",
            json!({"rig":[],"neighbors":[{"id":"remote1","root":[live(print),"project_atlas"]}]}),
            Runner,
        );
        let root = &site(&b, "remote1").root;
        let (upgrade, agenda) = (root[0].uid, root[1].uid);
        trash_first(&mut b, "remote1", print);
        assert!(has(&b.game.corp.discard, upgrade), "{print}");
        let steal = print != "old_hollywood_grid";
        assert_eq!(
            b.offers().iter().any(|a| a["access"] == "steal"),
            steal,
            "{print}"
        );
        let action = if steal { "steal" } else { "leave" };
        b.choose(|a| a["access"] == action);
        if print == "tucana" {
            choose(&mut b, "yes");
            if b.offers().iter().any(|a| a["id"] == "ballista") {
                choose(&mut b, "ballista");
            }
            if b.offers()
                .iter()
                .any(|a| a["server"] == "rd" || a["mode"] == "rd")
            {
                choose(&mut b, "rd");
            }
            assert!(site(&b, "rd").ice[0].rezzed);
            assert_eq!(b.game.corp.credits, 16 - (cost("ballista") - 3).max(0));
        }
        assert_eq!(has(&b.game.runner.scored, agenda), steal, "{print}");
        let r = &b.game.runner;
        assert_eq!(
            r.hand.len(),
            match print {
                "ben_musashi" => 3,
                "daniela_jorge_inacio" => 1,
                _ => 5,
            },
            "{print}"
        );
        assert_eq!(
            r.credits,
            16 - trash(print) - if print == "red_herrings" { 5 } else { 0 },
            "{print}"
        );
        assert_eq!(
            r.tags,
            if print == "amaze_amusements" { 2 } else { 0 },
            "{print}"
        );
        assert_eq!(
            r.clicks,
            if print == "strongbox" { 2 } else { 3 },
            "{print}"
        );
    }
}

#[test]
fn a_trashed_observer_only_applies_to_its_original_server_for_this_run() {
    let mut b = open(
        "pup",
        json!({"rig":[],"neighbors":[{"id":"remote1","root":[live("tucana"),"bellona"]}]}),
        Runner,
    );
    let source = crate::Source::from(&site(&b, "remote1").root[0]);
    trash_first(&mut b, "remote1", "tucana");
    let mut b = b.reopen();
    let g = &b.game;
    assert_eq!(
        g.run.as_ref().unwrap().run_effects().lingering,
        [("remote1".into(), source)]
    );
    for event in [Event::ScoredFromServer, Event::StolenFromServer] {
        let mut local = g.persistent_observers("remote1", event);
        assert_eq!(local.next().unwrap().uid, source.uid);
        assert!(local.next().is_none());
        assert!(g.persistent_observers("hq", event).next().is_none());
    }
    assert!(
        g.persistent_observers("remote1", Event::AgendaStolen)
            .next()
            .is_none()
    );
    for seat in [Corp, Runner] {
        let board = view::view(g, seat, &g.actions());
        let remote = board["servers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "remote1")
            .unwrap();
        assert_eq!(remote["persistentUpgrades"], json!(["tucana"]));
    }
    b.choose(|a| a["access"] == "leave");
    assert!(b.game.run.is_none());
    b.run("remote1");
    through(&mut b, |b| {
        b.offers().iter().any(|a| a["access"] == "steal")
    });
    b.choose(|a| a["access"] == "steal");
    assert!(b.game.run.is_none());
    assert_eq!(b.game.side, Runner);
    assert!(b.game.prompt.is_none());
    assert_eq!(b.game.runner.points, 3);
}

#[test]
fn suppressed_success_and_flagship_limit_persist_through_trash() {
    for print in ["flagship", "crisium_grid"] {
        let mut b = open(
            "pup",
            json!({"neighbors":[{"id":"rd","root":[live(print)]}],"rig":["desperado","r_d_interface"],
            "corp":{"deck":["project_atlas","project_atlas","ice_wall"]}}),
            Runner,
        );
        trash_first(&mut b, "rd", print);
        for seat in [Corp, Runner] {
            let board = view::view(&b.game, seat, &b.game.actions());
            let rd = board["servers"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == "rd")
                .unwrap();
            if print == "flagship" {
                assert_eq!(rd["persistentUpgrades"], json!([print]));
            } else {
                assert!(rd["persistentUpgrades"].is_null());
            }
        }
        b.choose(|a| a["access"] == "steal");
        if print == "crisium_grid" {
            b.choose(|a| a["access"] == "steal");
        }
        assert!(b.game.run.is_none(), "{print}");
        assert_eq!(
            b.game.runner.scored.len(),
            if print == "flagship" { 1 } else { 2 }
        );
        assert_eq!(b.game.runner.credits, 16 - trash(print));
        assert!(
            !b.game
                .this_turn
                .successful
                .servers()
                .iter()
                .any(|s| s == "rd")
        );
    }
}

#[test]
fn local_trash_tax_expires_only_for_oaktown() {
    for print in ["mahkota_langit_grid", "oaktown_grid"] {
        let mut b = open(
            "pup",
            json!({"neighbors":[{"id":"remote1","root":[live(print),live("pad_campaign")]}],"rig":[]}),
            Runner,
        );
        trash_first(&mut b, "remote1", print);
        let credits = 16 - trash(print) - if print == "oaktown_grid" { 3 } else { 0 };
        assert_eq!(b.game.runner.credits, credits);
        b.choose(|a| a["access"] == "trash");
        assert_eq!(
            b.game.runner.credits,
            credits - trash("pad_campaign") - if print == "mahkota_langit_grid" { 2 } else { 0 }
        );
    }
}

#[test]
fn initiating_a_run_pays_extra_clicks_credits_or_the_selected_agenda() {
    for print in ["cold_site_server", "ruhr_valley", "hired_help"] {
        let mut b = attack(
            json!("ice_wall"),
            json!({"root":[{"id":print,"rezzed":true,"counters":{"power":2}}],
            "runner":{"scored":["project_atlas","hostile_takeover"]}}),
        );
        if print == "hired_help" {
            choose(&mut b, "hostile_takeover");
        }
        let r = &b.game.runner;
        assert_eq!(
            r.clicks,
            match print {
                "cold_site_server" => 1,
                "ruhr_valley" => 2,
                _ => 3,
            }
        );
        assert_eq!(r.credits, if print == "cold_site_server" { 14 } else { 16 });
        assert_eq!(r.scored.len(), if print == "hired_help" { 1 } else { 2 });
        assert_eq!(r.scored[0].id.name(), "project_atlas");
    }
}

#[test]
fn rd_reveals_only_the_copies_that_instruct_a_reveal() {
    for print in [
        "cyberdex_virus_suite",
        "disposable_hq",
        "forced_connection",
        "ganked",
        "increased_drop_rates",
        "intake",
        "mavirus",
        "product_placement",
        "tempus",
        "red_herrings",
    ] {
        let purge = matches!(print, "cyberdex_virus_suite" | "mavirus");
        let mut setup = json!({"corp":{"deck":[print,"hedge_fund"]}});
        if purge {
            setup["rig"] = json!([{"id":"crypsis","counters":{"virus":1}}]);
        }
        let mut b = open("pup", setup, Runner);
        if print == "increased_drop_rates" {
            b.game.bad_pub = 1;
        }
        b.run("rd");
        for _ in 0..14 {
            let menu = b.offers();
            if menu.iter().any(|a| a["access"] == "leave") {
                break;
            }
            let answer = menu
                .iter()
                .position(|a| {
                    a["kind"] == "continue" || a["answer"] == false || a["mode"] == "decline"
                })
                .unwrap_or(0);
            b.choose_index(answer, None);
        }
        let g = &b.game;
        let actions = g.actions();
        assert_eq!(
            view::view(g, Runner, &actions)["focus"]["id"],
            print,
            "{print}"
        );
        assert_eq!(
            view::view(g, Corp, &actions)["accessing"]["id"] == print,
            print != "red_herrings",
            "{print}"
        );
        if purge {
            assert_eq!(g.rig[0].virus, 1);
        }
        if print == "disposable_hq" {
            assert_eq!(g.corp.hand.len(), 4);
        }
        if print == "increased_drop_rates" {
            assert_eq!((g.bad_pub, g.runner.tags), (0, 0));
        }
        if print == "tempus" {
            assert_eq!((g.runner.clicks, g.runner.core), (1, 0));
        }
        b.choose(|a| a["access"] == "leave");
    }
}

#[test]
fn virtual_tour_is_mandatory_only_when_affordable() {
    for money in [4, 5] {
        let mut b = open(
            "pup",
            json!({"rig":[],"neighbors":[{"id":"remote1","root":[live("mumbad_virtual_tour")]}],"runner":{"credits":money}}),
            Runner,
        );
        b.run("remote1");
        through(&mut b, |b| {
            b.offers().iter().any(|a| !a["access"].is_null())
        });
        let answer = if money == 4 { "leave" } else { "trash" };
        let actions = b.offers();
        assert_eq!(
            actions.iter().map(|o| &o["access"]).collect::<Vec<_>>(),
            [&json!(answer)]
        );
        b.choose(|a| a["access"] == answer);
        assert_eq!(b.game.runner.credits, if money == 4 { 4 } else { 0 });
    }
}

fn tao_after_score(inner: Value) -> Board {
    let mut b = open(
        "ice_wall",
        json!({"inner":inner,"runner":{"identity":"tao_salonga_telepresence_magician"},
        "root":[live("awakening_center")],"corp":{"hand":["eli_1_0"]},
        "neighbors":[{"id":"remote1","root":[{"id":"project_atlas","counters":{"advancement":3}}]}]}),
        Corp,
    );
    b.choose(|a| {
        a["id"] == "eli_1_0" && a["server"].as_str().is_some_and(|s| s.starts_with("host/"))
    });
    b.kind("score");
    b
}

#[test]
fn tao_must_exchange_the_hosted_copy_with_a_rezzed_bioroid() {
    let mut b = tao_after_score(json!(["viktor_1_0", "ichi_1_0"]));
    let guest = b.game.handle(center_guest(&b));
    let before = center_guest(&b).uid;
    let viktor = site(&b, "hq").ice[0].uid;
    b.choose(|a| a["card"] == guest && a["id"].is_null());
    assert!(!b.offers().iter().any(|a| a["id"] == "ice_wall"));
    choose(&mut b, "viktor_1_0");
    assert_eq!(center_guest(&b).id.name(), "viktor_1_0");
    assert_eq!(center_guest(&b).uid, viktor);
    assert_eq!(site(&b, "hq").ice[0].id.name(), "eli_1_0");
    assert_eq!(site(&b, "hq").ice[0].uid, before);
    assert!(site(&b, "hq").ice[0].host.is_none());
}

#[test]
fn unrezzed_ice_cannot_qualify_a_hosted_target_or_reveal_its_subtype() {
    for ice in ["viktor_1_0", "pup"] {
        let b = tao_after_score(json!([{"id":ice,"rezzed":false}]));
        let guest = b.game.handle(center_guest(&b));
        let hidden = b.game.handle(&site(&b, "hq").ice[0]);
        let menu = b.offers();
        assert!(!menu.iter().any(|a| a["card"] == guest));
        assert!(
            menu.iter()
                .any(|a| a["card"] == hidden && a["id"].is_null())
        );
    }
}

#[test]
fn protecting_server_controls_strength_virtual_advancement_traces_and_break_costs() {
    let b = attack(
        json!("ice_wall"),
        json!({"root":[live("experiential_data")],"neighbors":[{"id":"rd","ice":["ice_wall"]}]}),
    );
    for (name, expected) in [("hq", 2), ("rd", 1)] {
        assert_eq!(
            run::strength(&b.game, site(&b, name).ice[0].uid),
            Some(expected)
        );
    }
    let mut b = attack(
        json!({"id":"mausolus","counters":{"advancement":2}}),
        json!({"root":[live("satellite_grid")]}),
    );
    resolve(&mut b);
    assert!(b.game.run.is_none());
    assert_eq!(b.game.runner.hand.len(), 2);
    assert_eq!(site(&b, "hq").ice[0].advancement, 2);
    let mut b = attack(json!("hunter"), json!({"root":[live("rutherford_grid")]}));
    choose(&mut b, "#zero");
    choose(&mut b, "4");
    resolve(&mut b);
    assert_eq!(b.game.runner.tags, 1);
    let mut b = attack(
        json!("ice_wall"),
        json!({"root":[live("midway_station_grid")]}),
    );
    break_row(&mut b, "corroder", 0);
    resolve(&mut b);
    assert!(b.game.run.is_some());
    assert_eq!(b.game.runner.credits, 14);
}

#[test]
fn navi_mumbai_blocks_installed_nonbreakers_but_allows_corroder() {
    let mut b = attack(
        json!({"id":"ice_wall","hosted":[{"id":"botulus","counters":{"virus":1}}]}),
        json!({"root":[live("navi_mumbai_city_grid")]}),
    );
    through(&mut b, |b| {
        b.game
            .run
            .as_ref()
            .is_some_and(|r| r.phase == run::Window::EncounterIce)
    });
    assert!(!b.offers().iter().any(|a| a["id"] == "botulus"));
    break_row(&mut b, "corroder", 0);
    resolve(&mut b);
    assert!(b.game.run.is_some());
    assert_eq!(b.game.runner.credits, 15);
}

#[test]
fn heinlein_empties_credits_after_an_encounter_click_loss() {
    let mut b = attack(json!("enigma"), json!({"root":[live("heinlein_grid")]}));
    resolve(&mut b);
    assert_eq!((b.game.runner.clicks, b.game.runner.credits), (2, 0));
}

#[test]
fn underway_prevents_bypass_and_exposure() {
    let setup = json!({"root":[live("underway_grid")],"runner":{"hand":["inside_job","infiltration","diesel"]}});
    let mut b = open("ice_wall", setup.clone(), Runner);
    b.card("inside_job");
    choose(&mut b, "hq");
    resolve(&mut b);
    assert!(b.game.run.is_none());
    let mut b = Board::open(position(
        json!({"id":"its_a_trap","rezzed":false}),
        setup,
        Runner,
    ));
    b.until_action();
    b.card("infiltration");
    pick_action(&mut b, |a| *a == Action::Answer(false));
    assert_eq!(b.game.runner.credits, 16);
    assert_eq!(b.game.runner.hand.len(), 2);
    assert!(!site(&b, "hq").ice[0].faceup);
}

#[test]
fn approach_tolls_wait_for_emergency_funding() {
    for print in ["cayambe_grid", "manegarm_skunkworks"] {
        let ice = if print == "cayambe_grid" {
            vec![json!({"id":"ice_wall","rezzed":false,"counters":{"advancement":1}}); 2]
        } else {
            vec![]
        };
        let mut b = open(
            "pup",
            json!({"neighbors":[{"id":"remote1","root":[live(print)],"ice":ice}],
          "rig":[{"id":"coalescence","counters":{"power":1}}],"runner":{"credits":3}}),
            Runner,
        );
        b.run("remote1");
        let mut funded = false;
        for _ in 0..18 {
            let Some(r) = &b.game.run else { break };
            let actions = b.offers();
            let cash = actions
                .iter()
                .position(|a| r.phase.name() == "approach-server" && a["id"] == "coalescence");
            funded |= cash.is_some();
            let i = cash
                .or_else(|| actions.iter().position(|a| a["mode"] == "pay"))
                .or_else(|| {
                    actions
                        .iter()
                        .position(|a| a["kind"] == "continue" || a["access"] == "leave")
                })
                .unwrap_or(0);
            b.choose_index(i, None);
        }
        assert!(funded, "{print}");
        assert!(!b.game.this_turn.successful.is_empty(), "{print}");
        assert_eq!(
            b.game.runner.credits,
            if print == "cayambe_grid" { 1 } else { 0 }
        );
        assert_eq!(b.game.runner.clicks, 3);
    }
}

#[test]
fn spin_doctor_can_supply_both_cards_before_void_resolves() {
    let mut b = open(
        "pup",
        json!({"corp":{"hand":[]},"neighbors":[{"id":"remote1","root":[live("anoetic_void")]},{"id":"remote2","root":["spin_doctor"]}]}),
        Runner,
    );
    b.run("remote1");
    for _ in 0..12 {
        if b.game.run.is_none() {
            break;
        }
        let menu = b.offers();
        let i = menu
            .iter()
            .position(|a| a["id"] == "spin_doctor" && a["kind"] == "rez")
            .or_else(|| menu.iter().position(|a| a["answer"] == true))
            .or_else(|| menu.iter().position(|a| a["kind"] == "continue"))
            .unwrap_or(0);
        b.choose_index(i, None);
    }
    assert!(site(&b, "remote2").root[0].rezzed);
    assert!(b.game.corp.hand.is_empty());
    assert_eq!(b.game.corp.credits, 14);
    assert!(b.game.run.is_none() && b.game.this_turn.successful.is_empty());
}
