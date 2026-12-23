//! tests/matches/rig.test.ts. Effects offered at the start of the turn,
//! during a successful run, and in place of a breach.
use super::*;
use crate::{Action, Occurrence, runner::Choice};

fn begin(rig: Value) -> Board {
    let mut b = Board::open(corp(rig, 1));
    b.kind("credit");
    b.kind("end-turn");
    b
}

fn access_ids(b: &Board) -> Vec<&'static str> {
    b.game
        .activity()
        .events
        .iter()
        .filter_map(|e| match &e.fact {
            Occurrence::Accessed { card, .. } => Some(card.print.name()),
            _ => None,
        })
        .collect()
}

pub(super) fn public_reveals(b: &Board) -> Vec<&'static str> {
    b.game
        .activity()
        .events
        .iter()
        .filter_map(|e| match &e.fact {
            Occurrence::Reveal { ids, .. } => Some(ids.as_slice()),
            _ => None,
        })
        .flatten()
        .map(|p| p.name())
        .collect()
}

pub(super) fn until(b: &mut Board, check: impl Fn(&Board) -> bool) {
    for _ in 0..12 {
        if check(b) {
            return;
        }
        b.pass();
    }
    assert!(check(b));
}

// rig:215
#[test]
fn morning_click_rewards_pay_only_if_accepted() {
    for (id, fee, clicks) in [("algernon", 2, 1), ("hyperdriver", 0, 3)] {
        let start = begin(json!([id]));
        for take in [true, false] {
            let mut b = start.reopen();
            b.answer(take);
            assert_eq!(b.game.runner.credits, 24 - if take { fee } else { 0 });
            assert_eq!(b.game.runner.clicks, 4 + if take { clicks } else { 0 });
            assert_eq!(installed(&b, id).is_some(), id == "algernon" || !take);
        }
    }
}

// rig:226
#[test]
fn morning_counter_costs_and_host_destruction_follow_the_runners_answer() {
    for take in [true, false] {
        let mut b = begin(json!(["mammon"]));
        let n = if take { 3 } else { 0 };
        b.mode(n);
        assert_eq!(b.game.runner.credits, 24 - n);
        assert_eq!(installed(&b, "mammon").unwrap().power, n);

        let mut b = begin(json!(["darwin"]));
        b.answer(take);
        assert_eq!(b.game.runner.credits, if take { 23 } else { 24 });
        assert_eq!(strength(&b, "darwin"), i16::from(take));

        let mut p = corp(json!([{"id":"trypano","counters":{"virus":4}}]), 1);
        p["servers"][0]["ice"] = json!(["ice_wall"]);
        let mut b = Board::open(p);
        b.game.rig[0].host = Some(b.game.servers[0].ice[0].uid);
        b.kind("credit");
        b.kind("end-turn");
        b.answer(take);
        assert_eq!(
            pile(&b.game.corp.discard),
            if take { vec!["ice_wall"] } else { vec![] }
        );
        assert_eq!(
            pile(&b.game.runner.discard),
            if take { vec!["trypano"] } else { vec![] }
        );
    }
}

// rig:241
#[test]
fn the_turn_designation_can_be_skipped_or_start_a_paid_run_on_each_central() {
    let start = begin(json!(["tracker"]));
    for site in [None, Some("hq"), Some("rd"), Some("archives")] {
        let mut b = start.reopen();
        let menu = b.game.actions();
        let i = menu
            .iter()
            .position(|a| matches!(a,Action::Runner(Choice::Assign(s)) if s.as_deref()==site))
            .unwrap();
        b.choose_index(i, None);
        if let Some(site) = site {
            b.card("tracker");
            assert_eq!(b.game.runner.credits, 22);
            assert_eq!(b.game.run.as_ref().unwrap().server, site);
        } else {
            assert!(!b.offers().iter().any(|a| a["id"] == "tracker"));
        }
    }
}

// rig:265
#[test]
fn central_bonuses_access_each_card_once_and_spend_only_the_chosen_price() {
    for card in ["medium", "nerve_agent", "cupellation"] {
        let paid = card == "cupellation";
        let setup = if paid {
            json!([card])
        } else {
            json!([{"id":card,"counters":{"virus":2}}])
        };
        let mut p = position(setup, &[], json!([]), &[]);
        p["corp"]["hand"] = json!(["hedge_fund", "beanstalk_royalties", "ice_wall"]);
        if paid {
            p["corp"]["discard"] = json!(["pad_campaign"]);
        }
        let mut start = Board::open(p);
        if paid {
            let host = start.game.rig[0].uid;
            let card = start.game.corp.discard.pop().unwrap();
            start.game.host_card(card, host, true).unwrap();
        }
        start.run(if card == "medium" { "rd" } else { "hq" });
        start.pass();
        for n in [0usize, 2] {
            let mut b = start.reopen();
            if paid {
                b.answer(n > 0)
            } else {
                b.mode(n)
            }
            let mut cards = access_ids(&b);
            for _ in 0..3 {
                if !b.offers().iter().any(|a| a["access"] == "leave") {
                    break;
                }
                b.choose(|a| a["access"] == "leave");
                cards.extend(access_ids(&b));
            }
            assert!(b.game.run.is_none());
            assert_eq!(cards.len(), n + 1);
            assert_eq!(
                cards
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len(),
                n + 1
            );
            if paid {
                assert_eq!(b.game.runner.credits, if n > 0 { 23 } else { 24 });
                assert_eq!(installed(&b, card).is_some(), n == 0);
            } else {
                assert_eq!(installed(&b, card).unwrap().virus, 3);
            }
        }
    }
}

// rig:285
#[test]
fn rewarded_runs_can_decline_each_counter_after_the_right_milestone() {
    for (id, kind) in [
        ("upya", CounterKind::Power),
        ("bankroll", CounterKind::Credits),
        ("conduit", CounterKind::Virus),
    ] {
        let mut start = table(json!([id]), &[], json!([]), &[]);
        if id == "conduit" {
            start.card(id);
            until(&mut start, |b| {
                b.offers().iter().any(|a| a["access"] == "leave")
            });
            start.choose(|a| a["access"] == "leave");
        } else {
            start.run(if id == "bankroll" { "archives" } else { "rd" });
        }
        until(&mut start, |b| {
            b.offers().iter().any(|a| a["answer"] == true)
        });
        for take in [true, false] {
            let mut b = start.reopen();
            b.answer(take);
            let card = installed(&b, id).unwrap();
            let actual = match kind {
                CounterKind::Power => card.power,
                CounterKind::Credits => card.credits,
                CounterKind::Virus => card.virus,
                _ => unreachable!(),
            };
            assert_eq!(actual, i16::from(take));
        }
    }
}

// rig:296
#[test]
fn spending_the_last_counter_to_sabotage_removes_the_program_and_the_hq_card() {
    let mut start = table(
        json!([{"id":"nga","counters":{"power":1}}]),
        &[],
        json!([]),
        &[],
    );
    start.run("rd");
    start.pass();
    for take in [true, false] {
        let mut b = start.reopen();
        b.answer(take);
        assert_eq!(installed(&b, "nga").is_some(), !take);
        if take {
            b.card("hedge_fund");
        }
        assert_eq!(b.game.corp.hand.len(), usize::from(!take));
    }
}

#[test]
fn nga_sabotage_waits_for_runner_protection_and_resumes_once_for_the_corp() {
    let mut start = table(
        json!([{"id":"nga","counters":{"power":1}}, "sacrificial_construct"]),
        &[],
        json!([]),
        &[],
    );
    let nga = installed(&start, "nga").unwrap().uid;
    let hq = start.game.corp.hand[0].uid;
    start.run("rd");
    start.pass();
    start.answer(true);
    assert_eq!(start.game.side, crate::Side::Runner);
    assert_eq!(installed(&start, "nga").unwrap().power, 0);
    assert!(start.game.corp.discard.is_empty());
    for protect in [true, false] {
        let mut b = start.reopen();
        let action = Action::Runner(if protect {
            Choice::Pick(nga)
        } else {
            Choice::Pass
        });
        let slot = b.game.actions().iter().position(|a| a == &action).unwrap();
        b.choose_index(slot, None);
        assert_eq!(installed(&b, "nga").is_some(), protect);
        assert_eq!(installed(&b, "sacrificial_construct").is_some(), !protect);
        assert_eq!(b.game.side, crate::Side::Corp);
        assert!(b.game.corp.discard.is_empty());
        let mut b = b.reopen();
        b.card("hedge_fund");
        assert!(b.game.corp.hand.is_empty());
        assert_eq!(b.game.corp.discard.len(), 1);
        assert_eq!(b.game.corp.discard[0].uid, hq);
        assert_eq!(b.game.side, crate::Side::Runner);
        assert_eq!(b.game.accessed_card(), Some(b.game.corp.deck[0].uid));
    }
}

// rig:306
#[test]
fn optional_reveal_and_forced_draw_change_which_card_is_accessed() {
    let mut start = table(json!(["equivocation"]), &[], json!([]), &[]);
    start.run("rd");
    start.pass();
    for action in ["decline", "leave", "draw"] {
        let mut b = start.reopen();
        b.answer(action != "decline");
        assert_eq!(!public_reveals(&b).is_empty(), action != "decline");
        if action != "decline" {
            b.answer(action == "draw");
        }
        assert_eq!(b.game.corp.hand.len(), if action == "draw" { 2 } else { 1 });
        assert_eq!(
            access_ids(&b)[0],
            if action == "draw" {
                "ice_wall"
            } else {
                "hedge_fund"
            }
        );
    }
}

// rig:334
#[test]
fn a_switch_can_stop_before_the_trash_after_payment_or_finish_the_discounted_install() {
    let mut p = position(json!(["world_tree", "cache"]), &[], json!([]), &[]);
    p["runner"]["deck"] = json!(["darwin", "sure_gamble"]);
    let mut start = Board::open(p);
    start.run("hq");
    start.pass();
    for action in ["keep", "fail", "install"] {
        let mut b = start.reopen();
        if action == "keep" {
            b.decline()
        } else {
            b.card("cache");
        }
        assert_eq!(installed(&b, "cache").is_some(), action == "keep");
        match action {
            "fail" => b.decline(),
            "install" => b.card("darwin"),
            _ => {}
        }
        assert_eq!(installed(&b, "darwin").is_some(), action == "install");
        assert_eq!(b.game.runner.credits, 24);
    }
}

// rig:346
#[test]
fn the_chosen_rd_replacement_trashes_the_selected_card_and_can_feed_a_virus() {
    for card in ["keyhole", "stargate"] {
        let mut start = table(json!([card, "consume"]), &[], json!([]), &[]);
        start.card(card);
        start.pass();
        start.card("ice_wall");
        for take in [true, false] {
            let mut b = start.reopen();
            b.answer(take);
            assert_eq!(pile(&b.game.corp.discard), ["ice_wall"]);
            assert_eq!(installed(&b, "consume").unwrap().virus, i16::from(take));
            assert!(b.accesses.is_empty());
        }
    }
}

// rig:357
#[test]
fn shuffling_the_unrezzed_remote_card_replaces_only_the_accepted_breach() {
    let mut p = position(json!(["analog_dreamers"]), &[], json!([]), &[]);
    p["servers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"remote1","root":[{"id":"pad_campaign","rezzed":false}]}));
    let mut start = Board::open(p);
    start.card("analog_dreamers");
    start.pass();
    for take in [true, false] {
        let mut b = start.reopen();
        if take {
            b.choose(|a| a["kind"] == "select");
        } else {
            b.decline()
        }
        assert_eq!(pile(&b.game.corp.deck).contains(&"pad_campaign"), take);
        assert_eq!(b.accesses.len(), usize::from(!take));
    }
}

// rig:367
#[test]
fn revealing_hq_instead_of_breaching_reveals_only_when_accepted() {
    let mut start = table(json!(["expert_schedule_analyzer"]), &[], json!([]), &[]);
    start.card("expert_schedule_analyzer");
    start.pass();
    for take in [true, false] {
        let mut b = start.reopen();
        b.answer(take);
        assert_eq!(public_reveals(&b).contains(&"hedge_fund"), take);
        assert_eq!(b.accesses.len(), usize::from(!take));
    }
}

// rig:496
#[test]
fn accepting_a_morning_tag_gives_two_virus_counters() {
    let start = begin(json!(["god_of_war"]));
    for take in [true, false] {
        let mut b = start.reopen();
        b.answer(take);
        assert_eq!(b.game.runner.tags, u16::from(take));
        assert_eq!(
            installed(&b, "god_of_war").unwrap().virus,
            2 * i16::from(take)
        );
    }
}
