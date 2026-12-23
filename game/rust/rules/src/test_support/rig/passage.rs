//! tests/matches/rig.test.ts. Physical copies, hidden targets and movement
//! across the remainder of a run.
use super::*;
use crate::{Action, Occurrence, Side, run::Window};

mod cordyceps;

fn hidden(name: &str) -> Value {
    json!({"id":name,"rezzed":false})
}

fn katana(card: &str) -> Board {
    let mut b = table(
        json!([card]),
        &["diesel", "sure_gamble", "dirty_laundry"],
        json!(["neural_katana"]),
        &[],
    );
    b.run("hq");
    b.pass();
    b
}

// rig:597
#[test]
fn accepting_an_ice_swap_exchanges_copies_before_access_while_skipping_leaves_them_in_place() {
    for card in ["sipa", "inversificator", "cordyceps"] {
        let own = card == "inversificator";
        let ice = if own { "quandary" } else { "ice_wall" };
        let cards = if own {
            json!([card])
        } else {
            json!([{"id":card,"counters":{"virus":1}},"corroder"])
        };
        let mut p = position(cards, &[], json!([ice]), &[]);
        p["servers"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"rd","ice":["rototurret","vanilla"]}));
        let mut start = Board::open(p);
        start.run("hq");
        start.burst(if own { card } else { "corroder" });
        if card == "cordyceps" {
            start.pass();
        }
        for take in [true, false] {
            let mut b = start.reopen();
            if take {
                if card == "cordyceps" {
                    b.card(ice);
                    assert!(b.accesses.is_empty());
                }
                b.card("rototurret");
            } else {
                b.decline();
            }
            assert_eq!(
                pile(&b.game.servers[0].ice),
                [if take { "rototurret" } else { ice }]
            );
            assert_eq!(
                pile(&b.game.server("rd").unwrap().ice),
                [if take { ice } else { "rototurret" }, "vanilla"]
            );
            if card == "cordyceps" {
                assert_eq!(installed(&b, card).unwrap().virus, i16::from(!take));
                let cards = b
                    .game
                    .activity()
                    .events
                    .iter()
                    .filter_map(|e| match &e.fact {
                        Occurrence::Accessed { card, .. } => Some(card.print.name()),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                assert_eq!(cards, ["hedge_fund"]);
            }
        }
    }
}

// rig:624
#[test]
fn selecting_the_rd_copy_redirects_to_that_server_or_preserves_the_program_on_decline() {
    let mut p = position(
        json!(["copycat", "corroder"]),
        &[],
        json!(["ice_wall"]),
        &[],
    );
    for site in ["rd", "archives"] {
        p["servers"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":site,"ice":["ice_wall"]}));
    }
    let mut start = Board::open(p);
    start.run("hq");
    start.burst("corroder");
    for take in [true, false] {
        let mut b = start.reopen();
        b.answer(take);
        assert_eq!(installed(&b, "copycat").is_some(), !take);
        if take {
            let rd = b.game.uid(b.game.server("rd").unwrap().ice[0].uid);
            b.choose(|a| a["card"] == rd);
        }
        let r = b.game.run.unwrap();
        assert_eq!(r.server, if take { "rd" } else { "hq" });
        assert_eq!(r.phase, Window::Movement);
    }
}

// rig:637
#[test]
fn moving_a_barrier_in_either_direction_moves_the_encounter_with_it() {
    let mut start = table(
        json!(["surfer", "corroder"]),
        &[],
        json!(["ice_wall", "wall_of_static", "vanilla"]),
        &[],
    );
    start.run("hq");
    start.burst("corroder");
    start.pass();
    start.pass();
    start.card("surfer");
    for inward in [true, false] {
        let mut b = start.reopen();
        b.card(if inward { "ice_wall" } else { "vanilla" });
        let pos = if inward { 1 } else { 3 };
        assert_eq!(b.game.run.as_ref().unwrap().position, pos);
        assert_eq!(b.game.servers[0].ice[pos - 1].id.name(), "wall_of_static");
        assert_eq!(b.game.runner.credits, 21);
    }
}

// rig:649
#[test]
fn the_optional_stack_trade_only_happens_after_the_damage_empties_the_grip() {
    let start = katana("persephone");
    assert!(start.game.runner.hand.is_empty());
    for take in [true, false] {
        let mut b = start.reopen();
        b.answer(take);
        assert_eq!(b.game.runner.discard.len(), if take { 4 } else { 3 });
        assert_eq!(
            pile(&b.game.corp.discard),
            if take { vec!["hedge_fund"] } else { vec![] }
        );
    }
}

// rig:659
#[test]
fn blocking_net_damage_can_cost_one_credit_or_the_prevention_program() {
    for card in ["net_shield", "deus_x"] {
        let shield = card == "net_shield";
        let start = katana(card);
        let choices: &[i16] = if shield { &[0, 1] } else { &[0, 1, 3] };
        for &n in choices {
            let mut b = start.reopen();
            if shield {
                b.answer(n > 0);
            } else {
                b.mode(n);
            }
            assert_eq!(b.game.runner.hand.len(), n as usize);
            assert_eq!(b.game.runner.credits, if shield { 24 - n } else { 24 });
            assert_eq!(installed(&b, card).is_some(), shield || n == 0);
        }
    }
}

// rig:672
#[test]
fn spending_the_trace_reduction_changes_the_result_before_either_bid() {
    let mut start = table(json!(["disrupter"]), &[], json!(["shadow"]), &[]);
    start.run("hq");
    start.pass();
    for take in [true, false] {
        let mut b = start.reopen();
        b.answer(take);
        b.mode(0);
        b.mode(0);
        assert_eq!(b.game.runner.tags, u8::from(!take));
        assert_eq!(installed(&b, "disrupter").is_some(), !take);
    }
}

// rig:682
#[test]
fn a_chosen_exposure_precedes_the_decision_to_escape() {
    let mut start = table(json!(["snitch"]), &[], json!([hidden("ice_wall")]), &[]);
    start.run("hq");
    for act in ["decline", "expose", "escape"] {
        let mut b = start.reopen();
        b.answer(act != "decline");
        assert_eq!(
            super::reactions::public_reveals(&b).contains(&"ice_wall"),
            act != "decline"
        );
        if act != "decline" {
            b.answer(act == "escape");
        }
        assert_eq!(b.game.run.is_some(), act != "escape");
    }
}

// rig:692
#[test]
fn the_corp_can_pay_for_the_passed_ice_or_return_it_after_the_runners_choice() {
    let mut start = table(json!(["false_echo"]), &[], json!([hidden("ice_wall")]), &[]);
    start.run("hq");
    start.pass();
    for act in ["decline", "rez", "return"] {
        let mut b = start.reopen();
        b.answer(act != "decline");
        if act != "decline" {
            assert_eq!(b.game.side, Side::Corp);
            b.answer(act == "rez");
        }
        assert_eq!(installed(&b, "false_echo").is_some(), act == "decline");
        assert_eq!(b.game.corp.credits, if act == "rez" { 11 } else { 12 });
        assert_eq!(
            pile(&b.game.corp.hand).contains(&"ice_wall"),
            act == "return"
        );
    }
}

// rig:706
#[test]
fn all_three_hidden_targets_stay_anonymous_until_the_exposed_class_matches() {
    let mut p = position(json!(["wari"]), &[], json!([]), &[]);
    p["servers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"rd","ice":(["ice_wall","rototurret","yagura"].map(hidden))}));
    let mut start = Board::open(p);
    start.run("hq");
    start.pass();
    let mut no = start.reopen();
    no.answer(false);
    assert!(installed(&no, "wari").is_some());
    assert_eq!(no.game.corp.hand.len(), 1);
    for (name, index) in [("barrier", 2), ("code gate", 1), ("sentry", 0)] {
        let mut named = start.reopen();
        named.answer(true);
        assert!(installed(&named, "wari").is_none());
        let action = Action::Runner(crate::runner::Choice::Amount(index));
        let select = named
            .game
            .actions()
            .iter()
            .position(|a| *a == action)
            .unwrap();
        named.choose_index(select, None);
        let targets = named.offers();
        assert_eq!(targets.len(), 3);
        assert!(targets.iter().all(|a| a.get("id").is_none()));
        for matched in [true, false] {
            let mut b = named.reopen();
            // As with #match and #miss in the TS test, the fixture knows
            // the chosen slot's type, but the menu cannot disclose it.
            let slot = b
                .game
                .actions()
                .iter()
                .position(|a| {
                    matches!(a,Action::Select(uid)
                if b.game.piece(*uid).unwrap().id.card().has_subtype(name)==matched)
                })
                .unwrap();
            b.choose_index(slot, None);
            assert!(installed(&b, "wari").is_none());
            assert_eq!(b.game.corp.hand.len(), if matched { 2 } else { 1 });
            if matched {
                assert!(
                    b.game
                        .corp
                        .hand
                        .iter()
                        .any(|c| c.id.card().has_subtype(name))
                );
            }
        }
    }
}
