//! tests/matches/rig.test.ts. The speed and payment of an encounter
//! interaction come from the selected menu on the restored branch.
use super::*;
use crate::{Side, run::Window};

fn phase(b: &Board) -> Window {
    b.game.run.as_ref().unwrap().phase
}

// rig:387
#[test]
fn the_removal_bypass_opens_at_threat_even_if_power_is_insufficient() {
    let name = "malandragem";
    let mut b = table(
        json!([{"id":name,"counters":{"power":2}}]),
        &[],
        json!(["wall_of_thorns"]),
        &["send_a_message", "project_atlas"],
    );
    b.run("hq");
    assert!(!b.offers().iter().any(|a| a["mode"] == "spend"));
    b.mode("remove");
    assert_eq!(phase(&b), Window::Movement);
    assert!(pile(&b.game.runner.removed).contains(&name));
}

// rig:427
#[test]
fn purchasing_a_subtype_enables_the_corresponding_break_only_after_payment() {
    for (id, name) in [("laamb", "barrier"), ("engolo", "code gate")] {
        let mut start = table(json!([id]), &[], json!(["rototurret"]), &[]);
        start.run("hq");
        for take in [true, false] {
            let mut b = start.reopen();
            b.answer(take);
            assert_eq!(b.game.ice_has_type(&b.game.servers[0].ice[0], name), take);
            assert_eq!(b.game.runner.credits, if take { 22 } else { 24 });
            assert_eq!(
                b.offers()
                    .iter()
                    .any(|a| a["breakCount"].as_u64().is_some_and(|n| n > 0)),
                take
            );
        }
    }
}

// rig:439
#[test]
fn bypasses_consume_the_selected_source_only_on_acceptance() {
    for card in [
        "afterimage",
        "curupira",
        "laser_pointer",
        "femme_fatale",
        "physarum_entangler",
    ] {
        let target = if card == "curupira" {
            "ice_wall"
        } else {
            "rototurret"
        };
        let rig = match card {
            "afterimage" => json!([card,{"id":"ghost_runner","counters":{"credit":3}}]),
            "curupira" => json!([{"id":card,"counters":{"power":3}}]),
            "femme_fatale" => json!([]),
            _ => json!([card]),
        };
        let hand: Vec<_> = (card == "femme_fatale")
            .then_some(card)
            .into_iter()
            .collect();
        let mut start = table(rig, &hand, json!(["vanilla", target]), &[]);
        if card == "femme_fatale" {
            start.card(card);
            start.card(target);
        }
        if card == "physarum_entangler" {
            start.game.rig[0].host = Some(start.game.servers[0].ice[1].uid);
        }
        start.run("hq");
        for take in [true, false] {
            let mut b = start.reopen();
            b.answer(take);
            let cost = if take && matches!(card, "femme_fatale" | "physarum_entangler") {
                2
            } else {
                0
            };
            assert_eq!(
                phase(&b),
                if take {
                    Window::Movement
                } else {
                    Window::EncounterIce
                },
                "{card}"
            );
            assert_eq!(
                b.game.runner.credits,
                start.game.runner.credits - cost,
                "{card}"
            );
            match card {
                "curupira" => {
                    assert_eq!(installed(&b, card).unwrap().power, if take { 0 } else { 3 })
                }
                "afterimage" => assert_eq!(
                    installed(&b, "ghost_runner").unwrap().credits,
                    if take { 1 } else { 3 }
                ),
                "laser_pointer" => assert_eq!(installed(&b, card).is_some(), !take),
                _ => {}
            }
        }
    }
}

// rig:459
#[test]
fn a_heap_breaker_can_join_the_encounter_and_pump_without_breaking() {
    for (id, ice) in [
        ("paperclip", "wall_of_static"),
        ("mkultra", "rototurret"),
        ("black_orchestra", "yagura"),
    ] {
        let mut p = position(json!([]), &[], json!([ice]), &[]);
        p["runner"]["discard"] = json!([id]);
        let mut start = Board::open(p);
        start.run("hq");
        for take in [true, false] {
            let mut b = start.reopen();
            b.answer(take);
            assert_eq!(installed(&b, id).is_some(), take);
            assert_eq!(b.game.runner.credits, 24 - if take { cost(id) } else { 0 });
            if take && id == "paperclip" {
                let before = strength(&b, id);
                b.card(id);
                b.mode(1);
                assert_eq!(strength(&b, id), before + 1);
                assert!(b.game.run.as_ref().unwrap().subs[0].by.is_none());
            }
        }
    }
}

// rig:475
#[test]
fn variable_strength_uses_stealth_before_ordinary_credits() {
    let mut start = table(
        json!(["fawkes",{"id":"ghost_runner","counters":{"credit":1}}]),
        &[],
        json!(["rototurret"]),
        &[],
    );
    start.run("hq");
    start.card("fawkes");
    for n in [1i16, 3] {
        let mut b = start.reopen();
        b.mode(n);
        assert_eq!(b.game.runner.credits, 25 - n);
        assert!(pile(&b.game.runner.discard).contains(&"ghost_runner"));
        assert_eq!(
            strength(&b, "fawkes"),
            b.game.rig[0].id.card().strength.unwrap() + n
        );
    }
}

// rig:487
#[test]
fn swapping_a_deva_leaves_the_other_grip_card_and_never_charges_an_install_fee() {
    let devas = ["aghora", "sadyojata", "vamadeva"];
    for card in devas {
        let hand = devas.into_iter().filter(|&c| c != card).collect::<Vec<_>>();
        let mut b = table(json!([card]), &hand, json!([]), &[]);
        b.card(card);
        b.card(hand[1]);
        assert_eq!(b.game.runner.credits, 22);
        assert_eq!(pile(&b.game.rig), [hand[1]]);
        let mut expected = vec![hand[0], card];
        expected.sort();
        let mut grip = pile(&b.game.runner.hand);
        grip.sort();
        assert_eq!(grip, expected);
    }
}

// rig:506
#[test]
fn a_success_reward_and_the_later_boost_can_use_different_virus_sources() {
    for card in ["yusuf", "musaazi"] {
        let mut start = table(json!([card]), &[], json!([]), &[]);
        start.run("archives");
        super::reactions::until(&mut start, |b| {
            b.offers().iter().any(|a| a["answer"] == true)
        });
        for take in [true, false] {
            let mut b = start.reopen();
            b.answer(take);
            assert_eq!(installed(&b, card).unwrap().virus, i16::from(take));
        }
        let mut start = table(
            json!([{"id":card,"counters":{"virus":2}},{"id":"imp","counters":{"virus":2}}]),
            &[],
            json!(["ice_wall"]),
            &[],
        );
        start.run("hq");
        super::reactions::until(&mut start, |b| phase(b) == Window::EncounterIce);
        assert_eq!(phase(&start), Window::EncounterIce);
        let before = strength(&start, card);
        start.choose(|a| {
            let effect = &a["terms"]["effect"];
            a["id"] == card && effect["key"] == "+{0} strength" && effect["args"]["0"] == 1
        });
        for source in [card, "imp"] {
            let mut b = start.reopen();
            b.card(source);
            assert_eq!(strength(&b, card), before + 1);
            assert_eq!(
                installed(&b, card).unwrap().virus,
                if source == card { 1 } else { 2 }
            );
            assert_eq!(
                installed(&b, "imp").unwrap().virus,
                if source == card { 2 } else { 1 }
            );
        }
    }
}

// rig:526
#[test]
fn the_first_full_break_can_replace_one_grip_card() {
    let mut start = table(json!(["abaasy"]), &["diesel"], json!(["quandary"]), &[]);
    start.run("hq");
    start.burst("abaasy");
    for take in [true, false] {
        let mut b = start.reopen();
        if take {
            b.card("diesel")
        } else {
            b.decline()
        }
        assert_eq!(
            pile(&b.game.runner.hand),
            [if take { "sure_gamble" } else { "diesel" }]
        );
        assert_eq!(
            pile(&b.game.runner.discard),
            if take { vec!["diesel"] } else { vec![] }
        );
    }
}

// rig:535
#[test]
fn returning_a_program_after_a_break_includes_the_source_but_not_viruses() {
    let mut start = table(
        json!(["brahman", "imp", "corroder"]),
        &[],
        json!(["ice_wall"]),
        &[],
    );
    start.run("hq");
    start.burst("brahman");
    assert!(!start.offers().iter().any(|a| a["id"] == "imp"));
    for id in ["corroder", "brahman"] {
        let mut b = start.reopen();
        b.card(id);
        assert!(installed(&b, id).is_none());
        assert_eq!(b.game.runner.deck[0].id.name(), id);
    }
}

// rig:545
#[test]
fn paying_a_virus_keeps_the_breaker_while_declining_trashes_it() {
    let mut start = table(
        json!([{"id":"crypsis","counters":{"virus":1}}]),
        &[],
        json!(["ice_wall"]),
        &[],
    );
    start.run("hq");
    start.burst("crypsis");
    let mut keep = start.reopen();
    keep.mode("virus");
    assert_eq!(installed(&keep, "crypsis").unwrap().virus, 0);
    start.mode("trash");
    assert_eq!(pile(&start.game.runner.discard), ["crypsis"]);
}

// rig:552
#[test]
fn paying_the_breaker_itself_as_a_trash_cost_keeps_row_attribution() {
    let id = "endless_hunger";
    let mut start = table(json!([id, "imp"]), &[], json!(["ice_wall"]), &[]);
    start.run("hq");
    start.card(id);
    for payment in [id, "imp"] {
        let mut b = start.reopen();
        b.card(payment);
        assert_eq!(pile(&b.game.runner.discard), [payment]);
        let by = b.game.run.as_ref().unwrap().subs[0].by.unwrap();
        assert_eq!(b.game.piece(by).unwrap().id.name(), id);
        assert_eq!(phase(&b), Window::Movement);
    }
}

// rig:563
#[test]
fn runner_and_corp_can_independently_take_or_decline_their_break_draws() {
    let mut start = table(
        json!(["umbrella", "botulus"]),
        &[],
        json!(["quandary"]),
        &[],
    );
    start.game.rig[1].host = Some(start.game.servers[0].ice[0].uid);
    start.run("hq");
    start.burst("umbrella");
    for runner in [true, false] {
        for corp in [true, false] {
            let mut b = start.reopen();
            b.answer(runner);
            assert_eq!(b.game.side, Side::Corp);
            b.answer(corp);
            assert_eq!(b.game.runner.hand.len(), usize::from(runner));
            assert_eq!(b.game.corp.hand.len(), 1 + usize::from(corp));
        }
    }
}

// rig:587
#[test]
fn accepting_the_pass_reward_adds_one_click_and_preserves_the_host() {
    let mut start = table(
        json!(["corroder", "pichacao"]),
        &[],
        json!(["ice_wall"]),
        &[],
    );
    let host = start.game.servers[0].ice[0].uid;
    start.game.rig[1].host = Some(host);
    start.run("hq");
    start.burst("corroder");
    for take in [true, false] {
        let mut b = start.reopen();
        b.answer(take);
        assert_eq!(b.game.runner.clicks, if take { 4 } else { 3 });
        assert_eq!(installed(&b, "pichacao").unwrap().host, Some(host));
    }
}
