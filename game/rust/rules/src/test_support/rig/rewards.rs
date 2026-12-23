//! Charge and access checks from the two match-driver suites.
use super::*;

// rigPrograms:76
#[test]
fn each_optional_extra_rd_access_spends_only_the_chosen_power() {
    for print in ["devadatta_drone", "nyashia", "exer"] {
        let paid = print != "exer";
        let rig = if paid {
            json!([{"id":print,"counters":{"power":2}}])
        } else {
            json!([print])
        };
        let mut start = table(rig, &[], json!([]), &[]);
        start.run("rd");
        start.kind("continue");
        for extra in if paid { 0..=1 } else { 1..=1 } {
            let mut b = start.reopen();
            if paid {
                b.choose(|a| a["mode"] == extra);
                assert_eq!(installed(&b, print).unwrap().power, 2 - extra);
            }
            for _ in 0..=extra {
                b.choose(|a| a["access"] == "leave");
            }
            assert_eq!(b.accesses, vec!["rd"; 1 + extra as usize], "{print}");
        }
    }
}

// rigPrograms:92
#[test]
fn trashing_an_accessed_asset_charges_both_virus_observers_then_enables_milling() {
    for print in ["imp", "lampades", "gourmand"] {
        let tool = match print {
            "imp" => json!({"id":print,"counters":{"virus":2}}),
            "lampades" => json!({"id":print,"counters":{"power":2}}),
            _ => json!(print),
        };
        let rig =
            json!(["audrey_v2","gravedigger",tool,{"id":"ghost_runner","counters":{"credit":3}}]);
        let mut p = position(rig, &[], json!([]), &[]);
        add_asset(&mut p);
        let mut b = Board::open(p);
        b.run("remote1");
        b.kind("continue");
        b.choose(|a| a["accessSource"] == print);
        assert_eq!(pile(&b.game.corp.discard), ["pad_campaign"]);
        assert_eq!(installed(&b, "audrey_v2").unwrap().virus, 1);
        assert_eq!(installed(&b, "gravedigger").unwrap().virus, 1);
        assert_eq!(
            installed(&b, "ghost_runner").unwrap().credits,
            if print == "lampades" { 1 } else { 3 }
        );
        match print {
            "imp" => assert_eq!(installed(&b, print).unwrap().virus, 1),
            "lampades" => assert_eq!(installed(&b, print).unwrap().power, 1),
            _ => assert_eq!(pile(&b.game.runner.hand), ["sure_gamble"]),
        }
        b.card("gravedigger");
        assert!(pile(&b.game.corp.discard).contains(&"hedge_fund"));
        assert_eq!(installed(&b, "gravedigger").unwrap().virus, 0);
    }
}

fn add_asset(p: &mut Value) {
    p["servers"].as_array_mut().unwrap().push(json!({
        "id":"remote1","root":[{"id":"pad_campaign","rezzed":true}]
    }));
}

// rigPrograms:111
#[test]
fn purging_expels_each_vulnerable_program_but_only_empties_the_other_virus() {
    for print in ["diwan", "ixodidae", "exer", "lamprey", "clot", "tapwrm"] {
        let mut b = Board::open(corp(
            json!([print,{"id":"cache","counters":{"virus":3}}]),
            3,
        ));
        b.until_action();
        b.kind("purge");
        assert_eq!(pile(&b.game.runner.discard), [print]);
        assert_eq!(installed(&b, "cache").unwrap().virus, 0);
    }
}

// rigPrograms:122
#[test]
fn a_successful_run_loads_each_central_observer_with_its_own_counter_type() {
    for (print, server) in [
        ("leech", "archives"),
        ("datasucker", "archives"),
        ("hemorrhage", "archives"),
        ("davinci", "archives"),
        ("chakana", "rd"),
        ("deep_thought", "rd"),
        ("pheromones", "hq"),
    ] {
        let mut b = table(json!([print]), &[], json!([]), &[]);
        b.run(server);
        b.kind("continue");
        if print == "davinci" {
            b.until_action();
            assert_eq!(installed(&b, print).unwrap().power, 1);
        } else {
            assert_eq!(installed(&b, print).unwrap().virus, 1, "{print}");
        }
    }
}

// rigPrograms:129
#[test]
fn a_run_changed_to_hq_for_success_charges_hq_triggers_and_records_the_hq_access() {
    let mut b = table(json!(["sneakdoor_beta", "lamprey"]), &[], json!([]), &[]);
    b.card("sneakdoor_beta");
    b.kind("continue");
    assert_eq!(b.accesses.first().map(String::as_str), Some("hq"));
    assert_eq!(b.game.corp.credits, 11);
}

// rigPrograms:135
#[test]
fn a_credit_and_a_draw_charge_twice_then_the_income_counts_complete_sets_of_five() {
    let mut b = Board::open(corp(json!(["tapwrm", "gorman_drip_v1"]), 2));
    b.kind("credit");
    b.kind("draw");
    b.kind("end-turn");
    assert_eq!(installed(&b, "gorman_drip_v1").unwrap().virus, 2);
    assert_eq!(b.game.runner.credits, 26);
}

// rigModifiers:75
#[test]
fn leaving_or_trashing_an_asset_changes_both_recurring_funds_and_the_pool() {
    for print in ["azimat", "paricia"] {
        let mut p = position(json!([]), &[print], json!([]), &[]);
        p["runner"]["credits"] = (cost(print) + 2).into();
        add_asset(&mut p);
        let mut start = Board::open(p);
        start.card(print);
        start.run("remote1");
        start.kind("continue");
        for trash in [true, false] {
            let mut b = start.reopen();
            b.choose(|a| a["access"] == if trash { "trash" } else { "leave" });
            let expected = if trash { 0 } else { 2 };
            assert_eq!(b.game.runner.credits, expected);
            assert_eq!(installed(&b, print).unwrap().credits, expected);
            assert_eq!(
                pile(&b.game.corp.discard),
                if trash { vec!["pad_campaign"] } else { vec![] }
            );
        }
    }
}

// rigModifiers:186
#[test]
fn losing_the_hq_credit_rewards_the_installed_loss_observer() {
    let mut b = table(json!(["ixodidae", "lamprey"]), &[], json!([]), &[]);
    b.run("hq");
    b.kind("continue");
    assert_eq!(b.game.corp.credits, 11);
    assert_eq!(b.game.runner.credits, 25);
}
