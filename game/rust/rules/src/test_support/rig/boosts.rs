//! tests/matches/rigModifiers.test.ts:36-64 and rigPrograms.test.ts:146-198.
use super::*;

fn burst(b: &mut Board) {
    b.choose(|a| a["id"] == "corroder" && a["dynamic"] == "auto-pump-and-break");
}

// rigModifiers:36
#[test]
fn a_stealth_consumer_keeps_the_option_to_reserve_both_hosted_credits() {
    for print in [
        "afterimage",
        "baker",
        "blackstone",
        "corsair",
        "dagger",
        "dai_v",
        "fawkes",
        "houdini",
        "lampades",
        "penrose",
        "refractor",
        "switchblade",
    ] {
        let mut b = table(
            json!([print, "corroder", {"id":"ghost_runner","counters":{"credit":2}}]),
            &[],
            json!(["ice_wall"]),
            &[],
        );
        b.run("hq");
        burst(&mut b);
        b.choose(|a| a["mode"] == 0);
        assert_eq!(installed(&b, "ghost_runner").unwrap().credits, 2, "{print}");
        assert_eq!(b.game.runner.credits, 23, "{print}");
    }
}

// rigModifiers:45
#[test]
fn a_breaker_spends_one_eligible_recurring_credit_when_the_pool_is_empty() {
    for (print, refill) in [
        ("cezve", 2),
        ("cloak", 1),
        ("mantle", 1),
        ("multithreader", 2),
    ] {
        let mut p = position(json!(["corroder"]), &[print], json!(["ice_wall"]), &[]);
        p["runner"]["credits"] = cost(print).into();
        let mut b = Board::open(p);
        b.card(print);
        assert_eq!(installed(&b, print).unwrap().credits, refill, "{print}");
        b.run("hq");
        burst(&mut b);
        assert_eq!(installed(&b, print).unwrap().credits, refill - 1, "{print}");
        assert_eq!(b.game.runner.credits, 0);
        assert_eq!(
            b.game.run.as_ref().unwrap().subs[0].by,
            Some(installed(&b, "corroder").unwrap().uid)
        );
    }
}

// rigModifiers:56
#[test]
fn hq_only_recurring_funds_refill_from_virus_counters_and_cannot_pay_on_rd() {
    let mut p = corp(
        json!([{"id":"pheromones","counters":{"virus":2}}, "corroder"]),
        1,
    );
    p["runner"]["credits"] = 0.into();
    p["servers"] = json!([{"id":"hq","ice":["ice_wall"]},{"id":"rd","ice":["ice_wall"]}]);
    let mut b = Board::open(p);
    b.kind("credit");
    b.kind("end-turn");
    assert_eq!(installed(&b, "pheromones").unwrap().credits, 2);
    let mut rd = b.reopen();
    rd.run("rd");
    assert!(
        !rd.offers()
            .iter()
            .any(|a| a["id"] == "corroder" && a["dynamic"] == "auto-pump-and-break")
    );
    b.run("hq");
    burst(&mut b);
    assert_eq!(installed(&b, "pheromones").unwrap().credits, 1);
}

// rigModifiers:178
#[test]
fn paying_to_break_turns_the_sacrifice_facedown_without_removing_it_from_the_rig() {
    let mut b = table(
        json!(["endless_hunger", "harbinger"]),
        &[],
        json!(["ice_wall"]),
        &[],
    );
    b.run("hq");
    b.card("endless_hunger");
    b.card("harbinger");
    assert!(!installed(&b, "harbinger").unwrap().faceup);
    assert!(b.game.runner.discard.is_empty());
    assert!(b.game.run.as_ref().unwrap().subs[0].broken);
}

// rigPrograms:146
#[test]
fn a_stealth_pump_spends_the_last_hosted_credit_and_only_the_remaining_pool_cost() {
    for (print, bonus, price) in [
        ("afterimage", 2, 1),
        ("dagger", 5, 1),
        ("refractor", 3, 1),
        ("switchblade", 7, 1),
        ("penrose", 3, 1),
        ("blackat", 2, 2),
        ("blackstone", 4, 3),
        ("houdini", 4, 2),
    ] {
        let mut b = table(
            json!([print, {"id":"ghost_runner","counters":{"credit":1}}]),
            &[],
            json!(["ice_wall"]),
            &[],
        );
        b.run("hq");
        let before = strength(&b, print);
        b.choose(|a| a["id"] == print && a["dynamic"] == "pump");
        if print == "blackat" {
            let mut ordinary = b.reopen();
            ordinary.choose(|a| a["mode"] == 0);
            assert_eq!(strength(&ordinary, print), before + 1);
            assert_eq!(ordinary.game.runner.credits, 22);
            b.choose(|a| a["mode"] == 1);
        }
        assert_eq!(strength(&b, print), before + bonus, "{print}");
        assert_eq!(b.game.runner.credits, 25 - price, "{print}");
        assert!(installed(&b, "ghost_runner").is_none());
    }
}

// rigPrograms:162
#[test]
fn threat_four_unlocks_the_larger_boost_just_once_per_run() {
    let mut b = table(
        json!(["unity", "pressure_spike"]),
        &[],
        json!(["ice_wall"]),
        &["send_a_message", "project_atlas"],
    );
    let large = |a: &Value| a["abilityMode"] == "threat-pump";
    // At initiation, the alternative follows this copy's ordinary boost.
    // Spending it then must leave the ordinary one on offer after restore.
    let mut early = b.reopen();
    early.hold(crate::Side::Runner, "initiation");
    early.run("hq");
    let pumps = early.offers();
    assert_eq!(
        pumps
            .iter()
            .filter(|a| a["dynamic"] == "pump")
            .map(|a| (a["id"].as_str().unwrap(), large(a)))
            .collect::<Vec<_>>(),
        [
            ("unity", false),
            ("pressure_spike", false),
            ("pressure_spike", true)
        ]
    );
    early.choose(large);
    let early = early.reopen();
    assert!(!early.offers().iter().any(large));
    assert!(
        early
            .offers()
            .iter()
            .any(|a| a["id"] == "pressure_spike" && a["dynamic"] == "pump")
    );
    b.run("hq");
    let before = strength(&b, "pressure_spike");
    b.choose(|a| a["dynamic"] == "pump" && large(a));
    assert_eq!(strength(&b, "pressure_spike"), before + 9);
    assert_eq!(b.game.runner.credits, 22);
    assert!(!b.offers().iter().any(large));
}

// rigPrograms:172
#[test]
fn boosts_paid_in_grip_and_power_preserve_credits() {
    let mut b = table(
        json!(["faust",{"id":"propeller","counters":{"power":3}}]),
        &["diesel"],
        json!(["ice_wall"]),
        &[],
    );
    b.run("hq");
    for print in ["faust", "propeller"] {
        let before = strength(&b, print);
        b.choose(|a| a["id"] == print && a["dynamic"] == "pump");
        if print == "faust" {
            b.card("diesel");
        }
        assert_eq!(strength(&b, print), before + 2);
    }
    assert_eq!(installed(&b, "propeller").unwrap().power, 2);
    assert_eq!(pile(&b.game.runner.discard), ["diesel"]);
    assert_eq!(b.game.runner.credits, 24);
}

// rigPrograms:186
#[test]
fn each_strength_reduction_expires_after_the_encounter() {
    for print in ["datasucker", "leech", "wyrm", "corsair"] {
        let rig = match print {
            "corsair" => json!([print, {"id":"ghost_runner","counters":{"credit":2}}]),
            "datasucker" | "leech" => json!([{"id":print,"counters":{"virus":1}}]),
            _ => json!([print]),
        };
        let mut b = table(rig, &[], json!(["ice_wall"]), &[]);
        b.run("hq");
        let wall = b.game.servers[0].ice[0].uid;
        b.card(print);
        assert_eq!(
            run::strength(&b.game, wall),
            Some(if print == "corsair" { -2 } else { 0 }),
            "{print}"
        );
        if print == "corsair" {
            assert_eq!(installed(&b, "ghost_runner").unwrap().credits, 1);
        }
        if print == "datasucker" {
            assert_eq!(installed(&b, print).unwrap().virus, 0);
        }
        assert_eq!(b.game.runner.credits, if print == "wyrm" { 23 } else { 24 });
        b.kind("continue");
        assert_eq!(run::strength(&b.game, wall), Some(1), "{print}");
    }
}
