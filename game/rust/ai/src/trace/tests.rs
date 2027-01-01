//! tests/ai/historicalBids.test.ts
use super::*;
use crate::tests::pilot::Pilot;
use serde_json::{Value, json};
use trace7_rules::{
    Action, Phase,
    Side::{Corp, Runner},
    cards::trace::Bid,
    id,
};

fn fixture(corp: &str, runner: &str, source: &str, rig: Value, scored: Value) -> Pilot {
    let mut p = Pilot::open(json!({
      "side":"corp","clicks":3,
      "corp":{"identity":corp,"credits":30,"deck":vec!["hedge_fund";8],"hand":[source],"scored":scored},
      "runner":{"identity":runner,"credits":30,"deck":vec!["sure_gamble";8]},"rig":rig
    }));
    p.until_action();
    p
}
const NBN: &str = "nbn_making_news";
const KATE: &str = "kate_mac_mccaffrey_digital_tinker";
const BASE: &str = "the_syndicate_profit_over_principle";
const RUNNER: &str = "the_catalyst_convention_breaker";
const SEA: &str = "sea_source";
fn employee() -> Value {
    json!([{"id":"compromised_employee","counters":{"credit":1}}])
}
fn start(p: &mut Pilot, base: i16, reverse: bool) {
    let uid = p.game.corp.hand[0].uid;
    p.game
        .ask(
            if reverse { Runner } else { Corp },
            Corp,
            uid,
            Effect::Trace(Bid {
                base,
                runner_first: reverse,
                ignore_link: reverse,
                ..Bid::ABILITY
            }),
        )
        .unwrap()
}

fn settle(p: &mut Pilot, mut check: impl FnMut(&Observation, &Offer)) {
    for _ in 0..100 {
        if p.game.winner.is_some() || p.game.phase == Phase::Action && p.game.run.is_none() {
            return;
        }
        let v = p.observe();
        let i = decide(
            &v,
            &Memory::default(),
            Context {
                level: ARCHITECT,
                practice: true,
                opponent: (v.side == Runner && !p.opponent.is_empty()).then_some(&p.opponent),
                roll: Some(0.3),
                ..Default::default()
            },
        )
        .unwrap()
        .index;
        check(&v, &v.offers[i]);
        p.apply(p.game.actions()[i].clone());
    }
    panic!("unsettled decision {:?}", p.game.actions())
}

#[test]
fn reserve_net_corp_expenditure_after_both_recurring_accounts_and_link() {
    let mut p = fixture(NBN, KATE, SEA, employee(), json!([]));
    p.game.corp.identity.credits = 2;
    p.game.runner.credits = 4;
    p.game.corp.credits = 5;
    let v = p.observe();
    assert_eq!(
        Seat::new(&v, &p.memory, p.context()).trace_boost_needed(3),
        2
    );
    start(&mut p, 3, false);
    settle(&mut p, |_, _| {});
    assert_eq!(p.game.corp.credits, 3);
    assert_eq!(p.game.runner.tags, 1);
    assert_eq!(p.game.runner.credits, 4);
}

#[test]
fn spend_only_to_the_tie_against_lethal_punitive() {
    let mut p = fixture(BASE, KATE, "punitive_counterstrike", json!([]), json!([]));
    p.game.runner.credits = 10;
    p.game.last_runner.stolen_points = 3;
    start(&mut p, 5, false);
    p.apply(Action::Bid(3));
    settle(&mut p, |_, _| {});
    assert_eq!(p.game.runner.credits, 3);
    assert_eq!(p.game.winner, None);
}

#[test]
fn exceed_the_ordinary_bid_limit_only_when_the_trace_can_flatline() {
    for (stolen, override_bid, corp_bid, runner_bid, winner) in [
        (3, false, 9, 0, Some(Corp)),
        (3, true, 5, 9, None),
        (1, true, 5, 0, None),
    ] {
        let mut p = Pilot::open(json!({
            "side":"corp","clicks":3,
            "corp":{"identity":BASE,"credits":15,
                    "hand":["punitive_counterstrike"],"deck":vec!["hedge_fund";8]},
            "runner":{"identity":KATE,"credits":12,
                      "hand":["diesel"],"deck":vec!["sure_gamble";8]}
        }));
        p.until_action();
        p.game.last_runner.stolen_points = stolen;
        p.choose(|a| a.id == Some(id("punitive_counterstrike").unwrap()) && a.kind == "play");
        if override_bid {
            p.apply(Action::Bid(corp_bid));
        } else {
            assert_eq!(p.step().amount, Some(i64::from(corp_bid)));
        }
        let mut bids = Vec::new();
        settle(&mut p, |v, a| {
            if v.side == Runner && v.trace.is_some() {
                bids.push(a.amount.unwrap());
            }
        });
        assert_eq!(bids, [runner_bid]);
        assert_eq!(p.game.winner, winner);
    }
}

#[test]
fn access_bids_spend_the_temporary_purse_first_and_preserve_the_steal_fee() {
    for (bad, cash, want) in [(1, 5, 3), (4, 3, 3), (4, 2, 0)] {
        let mut p = Pilot::open(json!({
            "side":"runner","clicks":1,"rig":employee(),
            "corp":{"identity":"weyland_consortium_building_a_better_world","credits":0,"deck":vec!["hedge_fund";8]},
            "runner":{"identity":KATE,"credits":cash,"deck":vec!["sure_gamble";8]},
            "servers":[{"id":"remote1","root":[{"id":"napd_contract","counters":{"advancement":2}},{"id":"ash_2x3zb9cy","rezzed":true}]}]
        }));
        p.game.bad_pub = bad;
        let root = &p.game.server("remote1").unwrap().root;
        let agenda = root[0].uid;
        let ash = root[1].uid;
        p.opponent = List::from([
            (id("hedge_fund").unwrap(), 8),
            (id("napd_contract").unwrap(), 1),
            (id("ash_2x3zb9cy").unwrap(), 1),
        ]);
        p.until_action();
        p.apply(Action::Run("remote1".into()));
        let mut bids = vec![];
        settle(&mut p, |v, a| {
            if v.trace.is_some() && v.side == Runner {
                bids.push(a.amount.unwrap())
            }
        });
        assert_eq!(bids, [want], "purse {bad}, cash {cash}");
        assert_eq!(
            p.game.runner.scored.iter().any(|c| c.uid == agenda),
            want > 0
        );
        assert!(if want == 0 {
            p.game.corp.discard.iter().any(|c| c.uid == ash)
        } else {
            p.game
                .server("remote1")
                .unwrap()
                .root
                .iter()
                .any(|c| c.uid == ash)
        });
    }
}

#[test]
fn ash_bids_require_a_permitted_steal_after_access_damage() {
    for (prize, grip, guard, spent, deny, tie) in [
        ("obokata_protocol", 5, true, false, 0, 0),
        ("project_atlas", 5, false, true, 0, 0),
        ("fetal_ai", 1, false, false, 0, 0),
        ("fetal_ai", 2, false, false, 4, 3),
    ] {
        let mut p = Pilot::open(json!({
            "side":"runner","clicks":1,
            "corp":{"identity":"haarpsichord_studios_entertainment_unleashed","credits":8,"deck":vec!["hedge_fund";8]},
            "runner":{"identity":KATE,"credits":8,"hand":vec!["sure_gamble";grip],"deck":vec!["sure_gamble";8]},
            "rig":if guard {vec!["guru_davinder"]} else {vec![]},
            "servers":[{"id":"remote1","root":[prize,{"id":"ash_2x3zb9cy","rezzed":true}]}]
        }));
        p.until_action();
        p.game.runner.points = p.game.goal - 2;
        p.game.this_turn.stole = spent;
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        p.apply(Action::Run("remote1".into()));
        for _ in 0..16 {
            if p.observe().trace.is_some() {
                break;
            }
            p.pass();
        }
        let v = p.observe();
        assert_eq!(v.side, Corp);
        let memory = Memory::default();
        let corp = Seat::new(&v, &memory, p.context());
        assert_eq!(
            corp.trace_price(v.trace.as_ref().unwrap()),
            deny,
            "{prize} {grip}"
        );
        // Let the Runner tie an unboosted four with one link, preserving
        // two credits for Fetal AI. No registration is needed after reveal.
        p.apply(Action::Bid(0));
        assert_eq!(p.step().amount, Some(tie), "{prize} {grip}");
        settle(&mut p, |_, _| {});
        assert_eq!(p.game.winner, (tie > 0).then_some(Runner), "{prize} {grip}");
    }
}

#[test]
fn exceed_the_trace_ceiling_for_a_known_win_only_with_the_steal_fee_left() {
    for (cash, bid, winner) in [(12, 0, None), (13, 9, Some(Runner))] {
        let mut p = Pilot::open(json!({
            "side":"runner","clicks":1,
            "corp":{"identity":BASE,"credits":6,"deck":vec!["hedge_fund";8]},
            "runner":{"identity":KATE,"credits":cash,"deck":vec!["sure_gamble";8]},
            "servers":[{"id":"remote1","root":[{"id":"napd_contract","counters":{"advancement":2}},
                                                {"id":"ash_2x3zb9cy","rezzed":true}]}]
        }));
        p.until_action();
        p.game.runner.points = p.game.goal - 2;
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        p.apply(Action::Run("remote1".into()));
        for _ in 0..16 {
            if p.observe().trace.is_some() {
                break;
            }
            p.pass();
        }
        p.apply(Action::Bid(6));
        assert_eq!(p.step().amount, Some(bid));
        settle(&mut p, |_, _| {});
        assert_eq!(p.game.winner, winner);
    }
}

#[test]
fn count_the_corp_refund_before_offering_a_reversed_tie() {
    let mut p = fixture(BASE, RUNNER, SEA, json!([]), json!(["net_quarantine"]));
    p.game.runner.credits = 7;
    p.game.corp.credits = 0;
    start(&mut p, 2, true);
    settle(&mut p, |_, _| {});
    assert_eq!(p.game.runner.tags, 0);
    assert_eq!(p.game.runner.credits, 4);
    assert_eq!(p.game.corp.credits, 1);
}

fn attack(ice: &str, corp: &str, hand: Value, grip: Value, pool: i16, cash: i16) -> Pilot {
    let servers = if ice.is_empty() {
        vec![]
    } else {
        (if ice == "mind_game" {
            vec!["hq", "rd", "archives"]
        } else {
            vec!["hq"]
        })
        .into_iter()
        .map(|name| json!({"id":name,"ice":[{"id":ice,"rezzed":true}]}))
        .collect()
    };
    let mut p = Pilot::open(json!({
        "side":"runner","clicks":4,"servers":servers,
        "corp":{"identity":corp,"credits":pool,"deck":vec!["hedge_fund";8],"hand":hand},
        "runner":{"identity":RUNNER,"credits":cash,"hand":grip,"deck":vec!["sure_gamble";8]}
    }));
    p.until_action();
    p.apply(Action::Run("hq".into()));
    p
}

#[test]
fn a_last_click_trace_that_enables_lethal_damage_is_worth_more_than_a_tag_clear() {
    let mut p = attack("turnpike", BASE, json!(["boom"]), json!(["diesel"]), 7, 9);
    p.opponent = serde_json::from_value(json!({"turnpike":1,"boom":1})).unwrap();
    p.game.runner.clicks = 0;
    p.game.runner.tags = 1;
    for _ in 0..16 {
        if p.observe().trace.is_some() {
            break;
        }
        p.pass();
    }
    p.apply(Action::Bid(0));
    assert_eq!(p.step().amount, Some(5));
    assert_eq!(p.game.runner.tags, 1);
}

#[test]
fn repeat_at_five_can_deal_damage_despite_an_unbeatable_link() {
    let mut p = attack("gemini", BASE, json!([]), json!(["diesel"]), 4, 20);
    settle(&mut p, |_, _| {});
    assert_eq!(p.game.corp.credits, 1);
    assert!(p.game.runner.hand.is_empty());
    assert!(p.game.winner.is_none());
}

#[test]
fn deny_the_future_perfect_by_exceeding_the_last_credit() {
    let mut p = attack("", BASE, json!(["the_future_perfect"]), json!([]), 30, 1);
    p.game.runner.points = p.game.goal - 3;
    let mut seen = false;
    settle(&mut p, |v, a| {
        if v.side == Corp && v.psi.is_some() {
            assert_eq!(a.amount, Some(2));
            seen = true;
        }
        if v.accessing.is_some() {
            assert_ne!(a.access, Some(AccessKind::Steal));
        }
    });
    assert!(seen);
    assert!(p.game.runner.scored.is_empty());
    assert_eq!(p.game.corp.hand[0].id.name(), "the_future_perfect");
}

#[test]
fn redirect_only_once_when_every_central_can_redirect_again() {
    let mut p = attack(
        "mind_game",
        "nisei_division_the_next_generation",
        json!(["nisei_mk_ii"]),
        json!([]),
        9,
        0,
    );
    let mut bids = vec![];
    settle(&mut p, |v, a| {
        if v.side == Corp && v.psi.is_some() {
            assert!(bids.len() < 2);
            bids.push((v.run.as_ref().unwrap().server.clone(), a.amount.unwrap()));
        }
    });
    assert_eq!(bids, [("hq".into(), 1), ("archives".into(), 0)]);
    assert!(p.game.runner.scored.is_empty());
}

fn name(operation: &str, corp: Value, runner: Value) -> Pilot {
    let mut p = Pilot::open(json!({
        "side":"corp","clicks":3,
        "corp":{"identity":BASE,"credits":6,"deck":vec!["hedge_fund";8],"hand":[operation],"discard":corp},
        "runner":{"identity":RUNNER,"credits":30,"deck":vec!["sure_gamble";8],"discard":runner}
    }));
    p.until_action();
    p.choose(|a| a.kind == "play" && a.id == id(operation).ok());
    settle(&mut p, |_, _| {});
    p
}

#[test]
fn lockdown_names_a_recoverable_breaker_in_the_heap() {
    let p = name("ark_lockdown", json!([]), json!(["corroder"]));
    assert!(p.game.runner.discard.is_empty());
    assert_eq!(p.game.runner.removed[0].id.name(), "corroder");
}

#[test]
fn reclamation_names_the_two_recoverable_copies_in_archives() {
    let p = name(
        "reclamation_order",
        json!(["hedge_fund", "hedge_fund"]),
        json!([]),
    );
    assert_eq!(
        p.game
            .corp
            .hand
            .iter()
            .filter(|c| c.id.name() == "hedge_fund")
            .count(),
        2
    );
}

#[test]
fn neither_seat_funds_a_trace_that_cannot_affect_the_board() {
    // The opponent can still initiate a legal trace with no valid target.
    // With $8 each, a Corp boost of 2 would guarantee success. Unboosted,
    // the Runner could match 7. Neither purchase buys anything.
    let mut p = fixture(BASE, RUNNER, "scapenet", json!(["corroder"]), json!([]));
    p.game.last_runner.successful.ensure_total(1);
    p.game.runner.credits = 8;
    p.game.corp.credits = 9;
    p.choose(|o| o.kind == "play" && o.id == id("scapenet").ok());
    let mut bids = Vec::new();
    settle(&mut p, |v, a| {
        if let Some(t) = &v.trace {
            assert!(t.empty_stake);
            bids.push((v.side, a.amount));
        }
    });
    assert_eq!(bids, vec![(Corp, Some(0)), (Runner, Some(0))]);
}

#[test]
fn a_global_trace_reward_survives_an_empty_removal_target() {
    let mut p = Pilot::open(json!({
        "side":"corp","clicks":3,"corp":{"identity":BASE,"credits":10,"hand":["scapenet"]},
        "runner":{"identity":RUNNER,"credits":4},"rig":["corroder"],
        "servers":[{"id":"remote1","root":[{"id":"aryabhata_tech","rezzed":true}]}]
    }));
    p.until_action();
    p.game.last_runner.successful.ensure_total(1);
    let a = p.choose(|o| o.kind == "play" && o.id == id("scapenet").ok());
    assert!(!a.play_warning);
    settle(&mut p, |v, _| {
        if let Some(t) = &v.trace {
            assert!(!t.empty_stake);
        }
    });
    assert_eq!(p.game.runner.credits, 3);
}

#[test]
fn a_last_click_tag_bid_preserves_the_exact_winning_advance_price() {
    let memory = Memory::default();
    let mut v = crate::tests::position(Corp, "choice");
    v.active = Runner;
    v.corp.credits = 3;
    v.corp.points = 5;
    v.corp.deck = 8;
    v.servers.push(Server {
        id: "remote1".into(),
        root: vec![Seen {
            uid: "finish".into(),
            id: Some(id("project_vitruvius").unwrap()),
            ..Default::default()
        }],
        ..Default::default()
    });
    v.offers = (0..=3)
        .map(|n| Offer {
            amount: Some(n),
            ..Default::default()
        })
        .collect();
    let trace = Trace {
        single_tag: true,
        ..Default::default()
    };
    let price = |v: &Observation| {
        let ctx = Context {
            level: ARCHITECT,
            ..Default::default()
        };
        Seat::new(v, &memory, ctx).trace_price(&trace)
    };
    assert_eq!(price(&v), 0);
    v.servers[0].root[0].counters.advancement = 1;
    assert_eq!(price(&v), 1);
}

#[test]
fn the_corp_only_buys_access_denial_that_can_save_another_installation() {
    for (campaign, other, expected) in [
        (false, None, 0),
        (true, None, 1),
        (true, Some("encryption_protocol"), 0),
        (false, Some("aryabhata_tech"), 4),
    ] {
        let mut root = vec![json!({"id":"ash_2x3zb9cy","rezzed":true})];
        if campaign {
            root.push(json!({"id":"adonis_campaign","rezzed":true,"counters":{"credit":12}}));
        }
        let mut servers = vec![json!({"id":"remote1","root":root})];
        if let Some(card) = other {
            servers.push(json!({"id":"remote2","root":[{"id":card,"rezzed":true}]}));
        }
        // Seven credits can tie four and pay a three-credit trash.
        // One point of strength or one point of extra trash cost closes it.
        let mut p = Pilot::open(json!({
            "side":"runner","clicks":1,
            "corp":{"identity":BASE,"credits":8,"deck":vec!["hedge_fund";8]},
            "runner":{"identity":RUNNER,"credits":7,"deck":vec!["sure_gamble";8]},
            "servers":servers
        }));
        p.until_action();
        p.apply(Action::Run("remote1".into()));
        let mut bids = vec![];
        settle(&mut p, |v, a| {
            if v.trace.is_some() {
                bids.push((v.side, a.amount.unwrap()));
            }
        });
        assert_eq!(
            bids,
            [(Corp, expected), (Runner, 0)],
            "{campaign} {other:?}"
        );
        // The Runner can still trash the source. Only the campaign
        // and any independent success reward depend on the trace.
        assert!(
            !p.game
                .corp
                .discard
                .iter()
                .any(|p| p.id.name() == "adonis_campaign")
        );
        if other == Some("aryabhata_tech") {
            assert_eq!(p.game.runner.credits, 6);
        }
    }
}

#[test]
fn defend_a_last_click_prize_by_bidding_against_the_funded_steal() {
    for (card, bid) in [("project_atlas", 13), ("napd_contract", 9)] {
        let mut p = Pilot::open(json!({
            "side":"runner","clicks":1,
            "corp":{"identity":BASE,"credits":16,"deck":vec!["hedge_fund";8]},
            "runner":{"identity":RUNNER,"credits":16,"deck":vec!["sure_gamble";8]},
            "servers":[{"id":"remote1","root":[card,{"id":"ash_2x3zb9cy","rezzed":true}]}]
        }));
        p.until_action();
        p.apply(Action::Run("remote1".into()));
        let mut bids = vec![];
        settle(&mut p, |v, a| {
            if v.trace.is_some() && v.side == Corp {
                bids.push(a.amount.unwrap())
            }
        });
        assert_eq!(bids, [bid]);
        assert!(p.game.runner.scored.is_empty());
    }
}
