//! Triggered installs use the remaining budget, eligible copies and
//! destination as they stand when that instruction resolves.
use super::super::roots::finish;
use super::{Action, Board, boolean, choose, has, installed};
use crate::{Occurrence, Phase, id, test_support::rig::position};
use serde_json::{Value, json};

fn corp(sites: Value, clicks: u8) -> Value {
    let mut p = position(json!([]), &[], json!([]), &[]);
    p["active"] = "corp".into();
    p["clicks"] = clicks.into();
    p["servers"]
        .as_array_mut()
        .unwrap()
        .extend(sites.as_array().unwrap().clone());
    p
}

#[test]
fn either_heap_breaker_spends_the_last_credits_and_closes_the_other_offer() {
    for (print, ice) in [
        ("paperclip", "wall_of_static"),
        ("mkultra", "rototurret"),
        ("black_orchestra", "yagura"),
    ] {
        let mut p = position(json!([]), &[], json!([ice]), &[]);
        p["runner"]["discard"] = json!([print, print]);
        p["runner"]["credits"] = id(print).unwrap().card().cost.unwrap().into();
        let mut b = Board::open(p);
        let first = b.game.runner.discard[0].uid;
        let second = b.game.runner.discard[1].uid;
        b.run("hq");
        let mut declined = b.reopen();
        declined.choose(|a| a["mode"] == "skip-encounter");
        assert_eq!(declined.game.runner.credits, b.game.runner.credits);
        assert!(declined.game.rig.is_empty());
        assert_eq!(declined.game.runner.discard.len(), 2);
        choose(&mut b, first);
        assert!(!b.offers().iter().any(|a| a["mode"] == "skip-encounter"));
        for take_first in [true, false] {
            let mut branch = b.reopen();
            boolean(&mut branch, take_first);
            if !take_first {
                boolean(&mut branch, true);
            }
            assert_eq!(branch.game.window(), Some("encounter-ice"), "{print}");
            assert!(branch.game.actions().contains(&Action::Continue));
            assert_eq!(branch.game.runner.credits, 0);
            for (uid, taken) in [(first, take_first), (second, !take_first)] {
                assert_eq!(installed(&branch, uid), taken);
                assert_eq!(has(&branch.game.runner.discard, uid), !taken);
            }
        }
    }
}

fn newly_rezzed_sentry(credits: i16) -> Board {
    let mut p = position(
        json!([]),
        &[],
        json!([{"id":"neural_katana","rezzed":false}]),
        &[],
    );
    p["runner"]["identity"] = "nasir_meidan_cyber_explorer".into();
    p["runner"]["credits"] = credits.into();
    p["runner"]["discard"] = json!(["mkultra"]);
    let mut b = Board::open(p);
    b.run("hq");
    b.kind("rez");
    b
}

#[test]
fn nasir_and_the_heap_breaker_resolve_in_either_order_after_restore() {
    for credits in [2, 5] {
        let b = newly_rezzed_sentry(credits);
        let program = b.game.runner.discard[0].uid;
        let identity = b.game.runner.identity.uid;
        let rows = b.offers();
        assert_eq!(rows.len(), 2, "{rows:?}");
        assert!(
            rows.iter()
                .all(|a| a["trigger"] == "encounter" && a["pickPurpose"] == "order")
        );
        for first in [program, identity] {
            let mut selected = b.reopen();
            choose(&mut selected, first);
            assert_eq!(
                selected.game.runner.credits,
                if first == program { credits } else { 4 }
            );
            for install in [true, false] {
                let mut answered = selected.reopen();
                boolean(&mut answered, install);
                let settled = answered.reopen();
                assert_eq!(installed(&settled, program), install);
                assert_eq!(
                    settled.game.runner.credits,
                    if first == identity && install { 2 } else { 4 }
                );
                assert_eq!(settled.game.window(), Some("encounter-ice"));
            }
        }
    }
}

#[test]
fn nasir_can_fund_an_initially_unaffordable_heap_install() {
    let mut b = newly_rezzed_sentry(0);
    let program = b.game.runner.discard[0].uid;
    boolean(&mut b, true);
    assert_eq!(
        b.game.rig.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [program]
    );
    assert_eq!(b.game.runner.credits, 2);
}

#[test]
fn sonia_reprices_the_second_heap_install_in_the_same_score_window() {
    for credits in [0, 1] {
        let mut p = corp(
            json!([{"id":"remote1","root":[{"id":"project_atlas","counters":{"advancement":3}}]}]),
            1,
        );
        p["runner"]["identity"] = "reboot_sonia_nahar_steadfast_salvager".into();
        p["runner"]["credits"] = credits.into();
        p["runner"]["discard"] = json!(["reboot_vipaka", "reboot_vipaka"]);
        let mut b = Board::open(p);
        let first = b.game.runner.discard[0].uid;
        b.kind("score");
        choose(&mut b, first);
        boolean(&mut b, true);
        if credits != 0 {
            boolean(&mut b, true);
        }
        finish(&mut b);
        assert_eq!(b.game.runner.credits, 0);
        assert_eq!(b.game.rig.len(), 1 + credits);
        assert_eq!(b.game.runner.identity.power, b.game.rig.len() as i16);
    }
}

#[test]
fn a_pending_sponsorship_needs_uninterrupted_activity_until_chosen() {
    for (first, second, earns_install) in [
        ("new", "nico_campaign", true),
        ("remote2", "nico_campaign", false),
        ("remote2", "reboot_team_sponsorship", false),
    ] {
        let mut p = corp(
            json!([
                {"id":"remote1","root":[{"id":"reboot_license_acquisition","counters":{"advancement":5}}]},
                {"id":"remote2","root":[{"id":"reboot_team_sponsorship","rezzed":true}]}
            ]),
            3,
        );
        p["corp"]["hand"] = json!(["pad_campaign", "nico_campaign", "ice_wall"]);
        let mut b = Board::open(p);
        let sponsor = b.game.server("remote2").unwrap().root[0].uid;
        let wall = b.game.corp.hand[2].uid;
        b.kind("score");
        b.card("reboot_license_acquisition");
        b.card("pad_campaign");
        b.choose(|a| a["server"] == first || a["mode"] == first);
        let mut b = b.reopen();
        b.card(second);
        b.choose(|a| a["server"] == "new" || a["mode"] == "new");
        let mut b = b.reopen();
        assert_eq!(
            installed(&b, sponsor),
            second != "nico_campaign" || first == "new"
        );
        assert_eq!(
            b.offers()
                .iter()
                .any(|a| a["kind"] == "select" && a["id"] == "ice_wall"),
            earns_install,
            "{first} then {second}"
        );
        if earns_install {
            let mut declined = b.reopen();
            declined.choose(|a| a["mode"] == "decline");
            assert!(has(&declined.game.corp.hand, wall));
            b.card("ice_wall");
            b.choose(|a| a["server"] == "hq" || a["mode"] == "hq");
        }
        assert_eq!(installed(&b, wall), earns_install);
    }
}

#[test]
fn installing_thistle_with_sponsorship_exhausts_its_archives_option() {
    let mut p = corp(
        json!([
            {"id":"remote1","root":[{"id":"project_atlas","counters":{"advancement":3}}]},
            {"id":"remote2","root":[{"id":"reboot_team_sponsorship","rezzed":true}]}
        ]),
        1,
    );
    p["corp"]["discard"] = json!(["reboot_thistle"]);
    let mut b = Board::open(p);
    let thistle = b.game.corp.discard[0].uid;
    b.kind("score");
    b.card("project_atlas");
    b.card("reboot_team_sponsorship");
    b.card("reboot_thistle");
    b.choose(|a| a["server"] == "new" || a["mode"] == "new");
    finish(&mut b);
    assert!(installed(&b, thistle));
    assert_eq!(b.installs.iter().filter(|&&uid| uid == thistle).count(), 1);
}

// The TS fixture passes Diwan's chosen servers as printed marks. In a
// native position the designation is attached to the physical source.
fn taxed(mut p: Value, servers: &[&str]) -> Board {
    p["rig"] = json!(vec!["diwan"; servers.len()]);
    let mut b = Board::open(p);
    for (source, server) in b.game.rig.iter().zip(servers) {
        b.game
            .runner_state
            .designated
            .push((source.uid, (*server).into()));
    }
    b
}

#[test]
fn asa_cannot_substitute_a_free_destination_for_the_triggering_server() {
    for pool in [crate::CURRENT_CARD_POOL, 5] {
        let mut p = corp(json!([]), 3);
        p["corp"]["identity"] = "asa_group_security_through_vigilance".into();
        p["corp"]["credits"] = 1.into();
        p["corp"]["hand"] = json!(["ice_wall", "enigma"]);
        let mut b = taxed(p, &["rd"]);
        b.game.pool_version = pool;
        b.choose(|a| a["kind"] == "play" && a["id"] == "ice_wall" && a["server"] == "rd");
        finish(&mut b);
        assert_eq!(b.game.corp.credits, 0);
        assert_eq!(
            b.game
                .corp
                .hand
                .iter()
                .map(|p| p.id.name())
                .collect::<Vec<_>>(),
            ["enigma"]
        );
    }
}

fn draw(sites: Value, credits: i16, deck: &[&str], servers: &[&str]) -> Board {
    let mut p = corp(sites, 3);
    p["corp"]["identity"] = "earth_station_sea_headquarters".into();
    p["corp"]["credits"] = credits.into();
    p["corp"]["hand"] = json!(["anonymous_tip"]);
    p["corp"]["deck"] = json!(deck);
    let mut b = taxed(p, servers);
    b.card("anonymous_tip");
    b
}

// Check public facts after every decision, including the draw and the
// interrupting choice. A later hidden hand cannot undo a public reveal.
fn private(b: &Board, print: &str) {
    let card = id(print).unwrap();
    assert!(!b.game.revealed.contains(&card));
    assert!(
        !b.game
            .activity()
            .events
            .iter()
            .any(|event| matches!(&event.fact,
        Occurrence::Reveal{ids,..} if ids.contains(&card)))
    );
}

fn still_in_hq(b: &mut Board, print: &str) {
    for _ in 0..16 {
        private(b, print);
        if b.game.phase == Phase::Action {
            assert!(b.game.run.is_none());
            assert!(
                b.game
                    .corp
                    .hand
                    .iter()
                    .any(|p| p.id.name() == print && !p.runner_seen)
            );
            return;
        }
        b.kind("continue");
    }
    panic!("unresolved draw reactions")
}

#[test]
fn political_dealings_keeps_the_draw_private_if_its_install_would_remove_the_bank() {
    let mut b = draw(
        json!([
            {"id":"rd","root":[{"id":"political_dealings","rezzed":true}]},
            {"id":"remote1","root":[{"id":"the_root","rezzed":true,"counters":{"credit":3}}]}
        ]),
        0,
        &["project_beale", "hedge_fund", "hedge_fund", "hedge_fund"],
        &["remote1"],
    );
    still_in_hq(&mut b, "project_beale");
}

#[test]
fn the_first_reveal_spends_the_only_credit_and_keeps_the_other_draw_private() {
    let start = draw(
        json!([
            {"id":"rd","root":[{"id":"jinja_city_grid","rezzed":true}]},
            {"id":"remote1","root":[{"id":"political_dealings","rezzed":true}]}
        ]),
        1,
        &["enigma", "project_beale", "hedge_fund", "hedge_fund"],
        &["rd", "remote1"],
    );
    for (effect, selected, hidden) in [
        ("jinja_city_grid", "enigma", "project_beale"),
        ("political_dealings", "project_beale", "enigma"),
    ] {
        private(&start, hidden);
        let mut b = start.reopen();
        b.card(effect);
        private(&b, hidden);
        boolean(&mut b, true);
        private(&b, hidden);
        if selected == "project_beale" {
            b.choose(|a| a["server"] == "remote1");
        }
        still_in_hq(&mut b, hidden);
        assert_eq!(b.game.corp.credits, 0);
        assert!(b.game.installed().any(|p| p.id.name() == selected));
    }
}

#[test]
fn two_reactions_from_one_grid_name_only_the_owners_drawn_card() {
    let start = draw(
        json!([{"id":"rd","root":[{"id":"jinja_city_grid","rezzed":true}]}]),
        1,
        &["enigma", "ice_wall", "hedge_fund", "hedge_fund"],
        &["rd"],
    );
    let menu = start.game.actions();
    let offers = start.offers();
    assert_eq!(offers.len(), 2);
    let draw = start
        .game
        .activity()
        .events
        .iter()
        .find(|e| matches!(e.fact, Occurrence::Draw { .. }))
        .unwrap()
        .id;
    assert!(
        start
            .reopen()
            .game
            .pending_receipts()
            .any(|r| r == crate::Receipt::Event(draw))
    );
    let runner = crate::view::view(&start.game, crate::Side::Runner, &menu);
    assert_eq!(runner["actions"], json!([]));
    for (action, offer) in menu.iter().zip(offers) {
        let print = start.game.ordered_draw_subject(action).unwrap();
        assert_eq!(offer["trigger"], "cardDrawn");
        assert_eq!(
            offer["labelMessage"]["args"]["1"],
            crate::view::printed_title(print)
        );
        assert!(offer["triggerSubject"].is_null());
        let selected = start
            .game
            .corp
            .hand
            .iter()
            .find(|p| p.id == print)
            .unwrap()
            .uid;
        let mut b = start.reopen();
        super::exact(&mut b, action.clone());
        boolean(&mut b, true);
        finish(&mut b);
        assert_eq!(b.game.server("rd").unwrap().ice[0].uid, selected);
        assert_eq!(b.game.corp.credits, 0);
    }
}

#[test]
fn non_program_heap_installs_do_not_trigger_either_exile_draw() {
    for print in ["exile_streethawk", "reboot_exile_streethawk"] {
        let mut p = corp(
            json!([{"id":"remote1","root":[{"id":"project_atlas","counters":{"advancement":3}}]}]),
            1,
        );
        p["runner"]["identity"] = print.into();
        p["runner"]["discard"] = json!(["reboot_vipaka"]);
        let mut b = Board::open(p);
        b.kind("score");
        boolean(&mut b, true);
        finish(&mut b);
        assert_eq!(b.game.rig[0].id.name(), "reboot_vipaka");
        assert!(b.game.runner.hand.is_empty());
        assert_eq!(b.game.runner.deck.len(), 3);
    }
}
