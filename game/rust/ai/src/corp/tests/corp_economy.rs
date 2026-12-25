use super::{office::Office, rez_assets::actions, upgrades::finish_run};
use crate::Seat;
use trace7_rules::{Action, Side::Runner, id};
const IDENTITY: &str = "haas_bioroid_precision_design";

#[test]
fn a_free_trash_discourages_a_last_click_mine_only_after_funding_the_reserve() {
    for bank in [6, 15] {
        let mut t = Office::new();
        t.identity(IDENTITY);
        t.game.runner.identity.id = id("rene_loup_arcemont_party_animal").unwrap();
        t.rig("gourmand");
        let mine = t.add("regolith_mining_license");
        t.add("send_a_message");
        t.game.corp.credits = bank;
        actions(&mut t, 1);
        if bank == 6 {
            assert!(t.site(mine).starts_with("remote"));
        } else {
            assert!(t.in_hq(mine));
            assert_eq!(t.game.corp.hand.len(), 3);
        }
    }
}

#[test]
fn recover_a_scoring_tool_or_a_safe_refill_before_surplus_economy() {
    for target in [
        "predictive_planogram",
        "manegarm_skunkworks",
        "hedge_fund",
        "flood_the_market",
    ] {
        let mut t = Office::new();
        t.identity(IDENTITY);
        let prize = t.put("project_ingatan", "new");
        t.put("palisade", &t.site(prize));
        t.game.piece_mut(prize).unwrap().advancement = 3;
        t.add("send_a_message");
        let mut trash = |name: &str| {
            let p = t.copy(name);
            t.game.corp.discard.insert(0, p)
        };
        if target != "hedge_fund" {
            trash("manegarm_skunkworks");
        }
        if target == "flood_the_market" {
            trash(target);
        }
        for name in ["predictive_planogram", "hedge_fund", "hansei_review"] {
            trash(name);
        }
        if matches!(target, "hedge_fund" | "manegarm_skunkworks") {
            t.game.corp.deck.truncate(5);
        }
        t.game.corp.credits = 10;
        t.game.corp.clicks = 0;
        t.apply(Action::Score(prize));
        t.settle();
        assert!(
            t.game.corp.hand.iter().any(|p| p.id.name() == target),
            "{target}"
        );
    }
}

#[test]
fn reserve_a_toll_instead_of_paying_the_rez_surcharge_for_a_breakable_layer() {
    for variant in ["toll", "agenda", "no killer", "can afford both"] {
        let mut t = Office::new();
        let gate = t.put("manegarm_skunkworks", "new");
        let room = t.site(gate);
        let ice = t.put("ansel_1_0", &room);
        if variant != "no killer" {
            t.rig("carmen");
        }
        if variant == "agenda" {
            t.put("project_ingatan", &room);
        }
        t.add("send_a_message");
        t.game.corp.credits = if variant == "can afford both" { 11 } else { 9 };
        t.game.runner.credits = 10;
        t.game.side = Runner;
        t.game.active = Runner;
        let event = t.add("tread_lightly");
        let handle = t.handle(event);
        t.choose(|a| a.kind == "play" && a.card == handle);
        if t.game.run.is_none() {
            t.choose(|a| a.mode.as_deref() == Some(room.as_str()));
        }
        finish_run(&mut t, false, |_, _| {});
        assert_eq!(t.piece(ice).rezzed, variant != "toll", "{variant}");
        if variant == "toll" {
            assert!(t.piece(gate).rezzed);
            assert_eq!(t.game.corp.credits, 7);
        }
    }
}

#[test]
fn include_the_install_tax_and_one_spare_click_before_adding_the_third_layer() {
    let mut t = Office::new();
    let inner = t.put("whitespace", "new");
    let site = t.site(inner);
    t.put("palisade", &site);
    let ice = t.add("ansel_1_0");
    t.add("send_a_message");
    t.game.corp.clicks = 2;
    let price = t.piece(ice).id.card().cost.unwrap();
    for spare in [0, 1] {
        t.game.corp.credits = price + spare;
        let v = t.observe();
        let x = Seat::new(&v, &t.memory, t.context());
        let action = v
            .offers
            .iter()
            .find(|a| a.card == t.handle(ice) && a.server.as_deref() == Some(site.as_str()))
            .unwrap();
        assert_eq!(
            x.ice_install(action, t.piece(ice).id.card(), x.server(&site)) == 0.,
            spare == 0
        );
    }
}

#[test]
fn a_funded_basic_advance_comes_before_optional_mining_income() {
    for (credits, expected) in [(7, "advance"), (0, "ability")] {
        let mut t = Office::new();
        t.level = 1;
        let mine = t.live("regolith_mining_license", "new");
        t.game.piece_mut(mine).unwrap().credits = 6;
        let target = t.put("superconducting_hub", "new");
        t.game.piece_mut(target).unwrap().advancement = 2;
        t.add("tithe");
        t.add("whitespace");
        t.game.runner.credits = 2;
        t.game.runner.points = 3;
        t.game.corp.clicks = 2;
        t.game.corp.credits = credits;
        let pick = t.pick();
        assert_eq!(pick.kind, expected, "bank {credits}");
        assert_eq!(
            pick.card,
            t.handle(if credits == 0 { mine } else { target })
        );
    }
}

#[test]
fn an_optional_credit_break_limits_ice_placement_value_to_the_live_stops() {
    let mut t = Office::new();
    t.identity(IDENTITY);
    t.game.runner.identity.id = id("zahya_sadeghi_versatile_smuggler").unwrap();
    t.game.corp.clicks = 3;
    t.game.corp.credits = 5;
    t.game.runner.credits = 5;
    for name in [
        "hansei_review",
        "bran_1_0",
        "manegarm_skunkworks",
        "n_pot",
        "manegarm_skunkworks",
        "predictive_planogram",
    ] {
        t.add(name);
    }
    for (points, tax) in [(0, 3.), (2, 6.), (4, 9.)] {
        t.game.runner.points = points;
        let v = t.observe();
        let seat = Seat::new(&v, &t.memory, t.context());
        let site = seat.server("rd");
        let card = v.hand.iter().find(|p| p.id == id("n_pot").ok()).unwrap();
        assert_eq!(seat.install_threat(card, site), tax);
        if points == 0 {
            for (name, expected) in [("n_pot", 7.7), ("bran_1_0", 7.87)] {
                let print = id(name).unwrap();
                let a = v
                    .offers
                    .iter()
                    .find(|a| a.server.as_deref() == Some("rd") && a.id == Some(print))
                    .unwrap();
                let score = seat.ice_install(a, print.card(), site);
                assert!((score - expected).abs() < 1e-9, "{name} {score}");
            }
        }
    }
}

#[test]
fn recover_a_winning_archives_prize_only_if_the_move_reduces_exposure() {
    for (cover, room, rescue) in [
        (false, true, true),
        (true, true, false),
        (false, false, false),
    ] {
        let mut t = Office::listed(&[("diesel", 3)]);
        t.identity(IDENTITY);
        t.game.runner.points = t.game.goal - 3;
        if cover {
            t.live("enigma", "archives");
        }
        if room {
            t.live("enigma", "hq");
        }
        t.live("enigma", "rd");
        let p = t.copy("send_a_message");
        let goal = p.uid;
        t.game.corp.discard.push(p);
        let p = t.copy("hedge_fund");
        let cash = p.uid;
        t.game.corp.discard.push(p);
        let scoring = t.put("offworld_office", "new");
        t.game.piece_mut(scoring).unwrap().advancement = 4;
        t.game.corp.clicks = 0;
        t.apply(Action::Score(scoring));
        t.settle();
        assert!(t.in_hq(if rescue { goal } else { cash }), "{cover} {room}");
    }
}
