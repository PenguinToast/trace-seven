//! Decisions at surviving a hit, a lethal continuation, and a scoring race.
//! A list bounds possibilities. Only a public reveal can supply a location.
use super::{
    historical_damage::{attack, listed_position},
    *,
};
use trace7_rules::Side::Corp;
use trace7_rules::observation::{AccessKind, PickPurpose};

#[test]
fn budget_the_post_steal_buyout_before_committing_to_access() {
    for (clicks, cash, core, grip, points, steal) in [
        (1, 2, 5, 3, 0, false), // Survives the hit but loses at discard.
        (2, 1, 5, 3, 0, false),
        (2, 2, 5, 3, 0, true),
        (1, 2, 0, 0, 0, false), // Cannot survive even the hit.
        (1, 2, 4, 1, 0, true),
        (1, 0, 5, 0, 4, true), // Winning precedes retaliation.
    ] {
        let mut p = listed_position(
            json!({
                "clicks":clicks,
                "corp":{"identity":"thule_subsea_safety_below","hand":[]},
                "runner":{"credits":cash,"hand":vec!["sure_gamble";grip]},
                "servers":[{"id":"remote1","root":[{"id":"offworld_office","rezzed":false}]}]
            }),
            &[("offworld_office", 1), ("hedge_fund", 8)],
        );
        p.game.runner.core = core;
        p.game.runner.points = points;
        if !steal {
            assert_ne!(p.pick().server.as_deref(), Some("remote1"));
        }
        // Exercise the last exit even when Hard would not launch.
        p.apply(Action::Run("remote1".into()));
        settle(&mut p);
        assert_eq!(
            p.game.runner.scored.len(),
            usize::from(steal),
            "clicks {clicks}, cash {cash}, core {core}, grip {grip}, points {points}"
        );
        assert_eq!(
            p.game.runner.core,
            core + u8::from(steal && points == 0 && clicks == 1)
        );
        assert_eq!(
            p.game.runner.credits,
            if steal && clicks == 2 { 0 } else { cash }
        );
        assert_eq!(p.game.winner, (points == 4).then_some(Runner));
    }
}

#[test]
fn the_immediate_steal_response_can_still_spend_run_credits() {
    use crate::runner::access::{Breach, Funding, Outcome};
    let mut p = listed_position(
        json!({
            "clicks":2,
            "corp":{"identity":"thule_subsea_safety_below","deck":["offworld_office"]},
            "runner":{"credits":1,"hand":["sure_gamble"]}
        }),
        &[("offworld_office", 1), ("hedge_fund", 8)],
    );
    p.game.bad_pub = 2;
    p.game.runner.core = 5;
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let mut b = Breach::start(
        &s,
        Funding {
            cash: 1,
            temporary: 2,
            cards: 1,
            ..Default::default()
        },
        1,
    );
    let top = Seen {
        id: id("offworld_office").ok(),
        ..Default::default()
    };
    assert_eq!(
        b.visit(&s, s.server("rd"), &top, false),
        Some(Outcome::Steal)
    );
    assert_eq!(
        (b.clicks, b.funds.cash, b.funds.temporary, b.funds.cards),
        (0, 1, 0, 1)
    );
    p.apply(Action::Run("rd".into()));
    settle(&mut p);
    assert_eq!(p.game.runner.scored.len(), 1);
    assert_eq!(
        (
            p.game.runner.clicks,
            p.game.runner.credits,
            p.game.runner.core
        ),
        (0, 1, 5)
    );
}

#[test]
fn a_paid_steal_can_be_declined_without_abandoning_the_breach() {
    let mut p = listed_position(
        json!({
            "clicks":1,
            "corp":{"identity":"thule_subsea_safety_below","deck":["bellona"]},
            "runner":{"credits":10,"hand":["sure_gamble","sure_gamble"]}
        }),
        &[("bellona", 1), ("hedge_fund", 8)],
    );
    p.game.runner.core = 5;
    p.apply(Action::Run("rd".into()));
    settle(&mut p);
    assert_eq!(p.game.this_turn.successful.servers(), ["rd"]);
    assert!(p.game.runner.scored.is_empty());
    assert_eq!((p.game.runner.core, p.game.runner.credits), (5, 10));
}

#[test]
fn a_revealed_clean_stop_can_preserve_a_second_contest() {
    for cash in [4, 5] {
        let mut p = listed_position(
            json!({
                "clicks":2,"rig":["corroder"],
                "runner":{"credits":cash,"hand":["easy_mark","sure_gamble"]},
                "corp":{"credits":8,"hand":[],"deck":["project_atlas","hedge_fund","hedge_fund","hedge_fund"]},
                "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":false}]},
                    {"id":"remote1","root":[{"id":"napd_contract","counters":{"advancement":1}}]}]
            }),
            &[
                ("ice_wall", 1),
                ("project_atlas", 1),
                ("napd_contract", 1),
                ("hedge_fund", 3),
            ],
        );
        p.game.corp.deck.truncate(4);
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        p.apply(Action::Run("rd".into()));
        for _ in 0..12 {
            if p.game.side == Corp && p.observe().offers.iter().any(|a| a.kind == "rez") {
                p.choose(|a| a.kind == "rez");
                break;
            }
            p.pass();
        }
        settle(&mut p);
        assert!(p.game.server("rd").unwrap().ice[0].rezzed);
        assert_eq!(p.game.runner.credits, 4);
        assert_eq!(p.game.runner.points, if cash == 4 { 0 } else { 2 });
        assert_eq!(p.step().server.as_deref(), Some("remote1"));
        settle(&mut p);
        assert_eq!(p.game.runner.points, if cash == 4 { 2 } else { 4 });
    }
}

#[test]
fn a_toll_saves_the_last_card_unless_it_would_cost_the_steal() {
    for (cash, agenda, retained) in [
        (16, "napd_contract", 1),
        (4, "napd_contract", 0),
        (0, "project_vitruvius", 0),
    ] {
        let mut p = listed_position(
            json!({
                "clicks":2,"rig":["reboot_faust"],
                "runner":{"credits":cash,"hand":["sure_gamble"]},
                "servers":[{"id":"remote1",
                    "ice":[{"id":"pop_up_window","rezzed":true}],
                    "root":[agenda]}]
            }),
            &[("pop_up_window", 1), (agenda, 1)],
        );
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let site = seat.server("remote1");
        assert_eq!(seat.known_steal_cost(site).unwrap().credits, cash.min(4));
        let quote = seat
            .approach_cost(
                &site.id,
                site.ice.iter(),
                cash,
                1,
                0,
                Some(routes::Entry {
                    event: None,
                    cash,
                    clicks: 2,
                    setup: Default::default(),
                    pending_install: false,
                }),
            )
            .unwrap();
        assert_eq!((quote.grip, quote.credits), (retained, cash - retained));
        attack(&mut p, "remote1");
        assert_eq!(p.game.runner.points, 2);
        assert_eq!(p.game.runner.hand.len() as i64, retained);
        assert_eq!(
            i64::from(p.game.runner.credits),
            cash - retained - cash.min(4)
        );
    }
}

#[test]
fn paying_the_outer_toll_frees_the_grip_for_an_inner_stop() {
    let mut p = listed_position(
        json!({
            "clicks":2,"rig":["reboot_faust"],
            "runner":{"credits":1,"hand":["sure_gamble"]},
            "servers":[{"id":"remote1",
                "ice":[{"id":"ice_wall","rezzed":true},{"id":"pop_up_window","rezzed":true}],
                "root":["project_vitruvius"]}]
        }),
        &[
            ("ice_wall", 1),
            ("pop_up_window", 1),
            ("project_vitruvius", 1),
        ],
    );
    p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let site = seat.server("remote1");
    let quote = seat
        .approach_cost(
            &site.id,
            site.ice.iter(),
            1,
            1,
            0,
            Some(routes::Entry {
                event: None,
                cash: 1,
                clicks: 2,
                setup: Default::default(),
                pending_install: false,
            }),
        )
        .unwrap();
    assert_eq!((quote.grip, quote.credits), (0, 0));
    attack(&mut p, "remote1");
    assert_eq!(p.game.runner.points, 2);
    assert!(p.game.runner.hand.is_empty());
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn accept_a_clean_stop_before_spending_the_grip_to_reach_a_forced_retreat() {
    for (grip, known_win) in [(2, false), (3, false), (2, true)] {
        let mut p = listed_position(
            json!({
                "clicks":1,"rig":["faust"],
                "runner":{"hand":vec!["sure_gamble";grip]},
                "corp":{"identity":"jinteki_personal_evolution","credits":11,
                        "hand":["neural_emp"],"deck":["project_vitruvius","fetal_ai","fetal_ai"]},
                "servers":[{"id":"rd","ice":[{"id":"kakugo","rezzed":false}]}]
            }),
            &[
                ("kakugo", 1),
                ("neural_emp", 1),
                ("fetal_ai", 2),
                ("project_vitruvius", 1),
            ],
        );
        p.game.runner.points = p.game.goal - if known_win { 2 } else { 3 };
        if known_win {
            p.memory = p.memory.observed(&p.observe());
            p.memory
                .knowledge
                .remember_public(&["project_vitruvius"], &[]);
        }
        p.apply(Action::Run("rd".into()));
        for _ in 0..12 {
            if p.game.side == Corp && p.observe().offers.iter().any(|a| a.kind == "rez") {
                p.choose(|a| a.kind == "rez");
                break;
            }
            p.pass();
        }
        settle(&mut p);
        assert!(p.game.server("rd").unwrap().ice[0].rezzed);
        assert_eq!(p.game.winner, known_win.then_some(Runner));
        assert_eq!(p.game.runner.hand.len(), if known_win { 0 } else { grip });
    }
}

#[test]
fn a_break_paid_from_grip_keeps_income_and_one_copy_of_the_permanent_answer() {
    for breaker in ["faust", "reboot_faust"] {
        let mut p = listed_position(
            json!({
                "clicks":3,"rig":[breaker],
                "runner":{"credits":5,"hand":["sure_gamble","corroder","corroder"]},
                "corp":{"deck":["project_vitruvius","hedge_fund"]},
                "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]
            }),
            &[("ice_wall", 2), ("project_vitruvius", 1), ("hedge_fund", 1)],
        );
        attack(&mut p, "rd");
        assert_eq!(p.game.runner.points, 2);
        assert_eq!(p.game.runner.hand.len(), 2);
        for name in ["corroder", "sure_gamble"] {
            assert!(
                p.game
                    .runner
                    .hand
                    .iter()
                    .any(|c| Some(c.id) == id(name).ok())
            );
        }
    }
}

#[test]
fn a_grip_payment_preserves_an_affordable_immediate_ice_removal() {
    for (console, cash, target) in [(true, 6, true), (false, 6, false), (true, 0, false)] {
        let mut rig = vec!["reboot_faust"];
        if console {
            rig.push("grimoire");
        }
        let mut p = listed_position(
            json!({
                "clicks":3,"rig":rig,
                "runner":{"credits":cash,"hand":["reboot_parasite","forked","spooned"]},
                "corp":{"deck":["project_vitruvius","hedge_fund"]},
                "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]
            }),
            &[("ice_wall", 1), ("project_vitruvius", 1), ("hedge_fund", 1)],
        );
        attack(&mut p, "rd");
        assert_eq!(p.game.runner.points, 2);
        let card = id("reboot_parasite").unwrap();
        assert_eq!(p.game.runner.hand.iter().any(|c| c.id == card), target);
        if target {
            p.choose(|a| a.id == Some(card));
            settle(&mut p);
            assert!(p.game.server("rd").unwrap().ice.is_empty());
        }
    }
}

fn finish(p: &mut Pilot) {
    for _ in 0..24 {
        if p.game.winner.is_some() || p.game.runner.clicks == 0 {
            return;
        }
        p.step();
        settle(p);
    }
    panic!("unfinished Runner turn: {:?}", p.game.actions())
}

#[test]
fn the_outer_hit_trashes_the_only_breaker_so_the_next_lethal_ice_forces_an_exit() {
    let mut p = listed_position(
        json!({"runner":{"credits":3,"hand":vec!["sure_gamble";5]},"rig":["sang_kancil"],"servers":[{"id":"archives","ice":[{"id":"empiricist","rezzed":true},{"id":"cloud_eater","rezzed":true}]}]}),
        &[("cloud_eater", 1), ("empiricist", 1)],
    );
    let breaker = p.game.rig[0].uid;
    attack(&mut p, "archives");
    assert!(p.game.runner.discard.iter().any(|c| c.uid == breaker));
    assert_eq!(p.game.runner.hand.len(), 2);
    assert!(p.game.winner.is_none() && p.game.this_turn.successful.is_empty());
}

#[test]
fn the_same_ice_can_hit_twice_if_the_runner_breaches_a_visible_forced_encounter() {
    let mut p = listed_position(
        json!({"runner":{"hand":vec!["sure_gamble";5]},"servers":[{"id":"remote1","root":[{"id":"ganked","rezzed":true}],"ice":[{"id":"empiricist","rezzed":true}]}]}),
        &[("empiricist", 1), ("ganked", 1)],
    );
    attack(&mut p, "remote1");
    assert_eq!(p.game.runner.hand.len(), 2);
    assert!(p.game.winner.is_none() && p.game.this_turn.successful.is_empty());
}

fn empty_grip(hq: &str, top: &[&str], list: &[(&str, u16)]) -> Pilot {
    let mut p = listed_position(
        json!({"runner":{"hand":vec!["sure_gamble";3]},"corp":{"hand":[hq],"deck":top},"servers":[{"id":"hq","ice":[{"id":"empiricist","rezzed":true}]}]}),
        list,
    );
    if !top.is_empty() {
        p.game.corp.deck.truncate(top.len());
    }
    p
}

const RACE: &[(&str, u16)] = &[("byte", 1), ("empiricist", 1), ("send_a_message", 2)];

#[test]
fn deploy_and_cash_out_a_refunded_tag_clear_without_consuming_the_last_two_clicks() {
    let mut p = access_position(json!({
        "clicks":2, "runner":{"tags":1,"credits":2,
        "hand":["hannah_wheels_pilintra","tread_lightly","tread_lightly"]},
        "corp":{"credits":5,"hand":["scorched_earth"]}
    }));
    p.opponent.insert(id("scorched_earth").unwrap(), 1);
    assert_eq!(p.step().id, Some(id("hannah_wheels_pilintra").unwrap()));
    settle(&mut p);
    assert_eq!(p.game.runner.clicks, 1);
    assert_eq!(p.step().kind, "ability");
    settle(&mut p);
    assert_eq!((p.game.runner.tags, p.game.runner.clicks), (0, 2));
}

#[test]
fn byte_after_the_last_ice_requires_a_winning_steal_or_no_remaining_copies() {
    for copies in [0, 1] {
        let mut p = empty_grip(
            "hedge_fund",
            &[],
            &[("byte", copies), ("empiricist", 1), ("hedge_fund", 3)],
        );
        attack(&mut p, "hq");
        assert!(p.game.runner.hand.is_empty());
        assert_eq!(p.game.this_turn.successful.is_empty(), copies > 0);
    }
    let mut p = empty_grip("send_a_message", &["send_a_message", "byte"], RACE);
    p.game.runner.points = p.game.goal - 3;
    p.game.runner.clicks = 0;
    attack(&mut p, "hq");
    assert_eq!(p.game.winner, Some(Runner));
    assert!(p.game.runner.hand.is_empty());
}

#[test]
fn the_runner_refills_before_an_unknown_return_to_rd_can_end_the_game() {
    for top in ["byte", "send_a_message"] {
        let mut p = empty_grip("byte", &["send_a_message", "send_a_message"], RACE);
        p.game.runner.points = p.game.goal - 3;
        p.game.runner.clicks += 1;
        p.apply(Action::Run("hq".into()));
        for _ in 0..32 {
            if p.game.side == Corp
                && p.observe()
                    .offers
                    .iter()
                    .any(|a| a.id == id(top).ok() && a.kind == "select")
            {
                break;
            }
            if p.game.side == Runner {
                p.step();
            } else {
                p.pass();
            }
        }
        assert_eq!(p.game.side, Corp);
        p.choose(|a| a.id == id(top).ok());
        settle(&mut p);
        assert!(p.game.runner.scored.is_empty());
        finish(&mut p);
        if top == "send_a_message" {
            assert_eq!(p.game.winner, Some(Runner));
        } else {
            assert!(p.game.winner.is_none());
            assert!(p.game.this_turn.ran.servers().iter().any(|s| s == "rd"));
            assert!(p.game.runner.hand.is_empty());
        }
    }
}

#[test]
fn an_old_central_exit_does_not_spend_the_two_clicks_needed_for_a_root_toll() {
    let mut p = listed_position(
        json!({
            "clicks": 3, "runner":{"credits":5, "hand":vec!["sure_gamble"; 2]},
            "rig":["curupira"],
            "servers":[{"id":"remote1",
              "ice":[{"id":"hafrun","rezzed":true}],
              "root":[{"id":"offworld_office","counters":{"advancement":1}},
                      {"id":"manegarm_skunkworks","rezzed":true}]}]
        }),
        &[
            ("offworld_office", 3),
            ("manegarm_skunkworks", 1),
            ("byte", 1),
            ("hafrun", 1),
        ],
    );
    let mut v = p.observe();
    v.run_events
        .push(trace7_rules::observation::RunEvent::Outcome {
            server: "hq".into(),
            success: false,
            stopped_by_ice: false,
        });
    let decision = crate::decide(&v, &p.memory, p.context()).unwrap();
    assert_eq!(v.offers[decision.index].server.as_deref(), Some("remote1"));
    p.step();
    settle(&mut p);
    assert_eq!(p.game.runner.scored.len(), 1);
}

#[test]
fn measured_response_changes_the_last_ice_decision_unless_the_steal_ends_the_game() {
    for ice in ["empiricist", "semak_samun"] {
        for wins in [false, true] {
            let mut p = listed_position(
                json!({"runner":{"credits":0,"hand":vec!["sure_gamble";5]},"servers":[{"id":"remote1","ice":[{"id":ice,"rezzed":true}],"root":["sericulture_expansion"]}]}),
                &[("sericulture_expansion", 2), ("measured_response", 1)],
            );
            p.game.runner.points = if wins { p.game.goal - 2 } else { 2 };
            p.game.runner.clicks = 0;
            attack(&mut p, "remote1");
            if wins {
                assert_eq!(p.game.winner, Some(Runner), "{ice}");
            } else {
                assert_eq!(
                    p.game.runner.hand.len(),
                    if ice == "semak_samun" { 5 } else { 2 },
                    "{ice}"
                );
            }
            assert_eq!(p.game.runner.scored.len(), usize::from(wins));
        }
    }
}

#[test]
fn a_wide_breach_can_reach_past_a_known_miss_for_the_win() {
    for wide in [false, true] {
        let server = if wide { "archives" } else { "rd" };
        let mut p = listed_position(
            json!({"corp":{"deck":["hedge_fund","sericulture_expansion"],"hand":["measured_response"]},"runner":{"credits":0,"hand":vec!["sure_gamble";5]},"rig":["eru_ayase_pessoa"],"servers":[{"id":server,"ice":[{"id":"semak_samun","rezzed":true}]}]}),
            &[("sericulture_expansion", 1), ("measured_response", 1)],
        );
        p.game.runner.points = p.game.goal - 2;
        p.game.runner.clicks = 1;
        p.game.corp.deck.truncate(9);
        p.memory.knowledge.observe(&p.observe(), ARCHITECT, true);
        p.memory.knowledge.remember_public(&["hedge_fund"], &[]);
        if wide {
            let uid = p.game.rig[0].uid;
            p.apply(Action::Ability { uid, index: 0 });
            settle(&mut p);
            assert_eq!(p.game.winner, Some(Runner));
        } else {
            p.apply(Action::Run("rd".into()));
            settle(&mut p);
            assert_eq!(p.game.runner.hand.len(), 5);
        }
    }
}

#[test]
fn pay_the_last_ice_toll_only_if_the_blind_winning_steal_fee_is_payable() {
    for credits in [4, 5] {
        let mut p = listed_position(
            json!({"corp":{"hand":["bellona"]},"runner":{"credits":credits,"hand":vec!["sure_gamble";5]},"servers":[{"id":"hq","ice":[{"id":"semak_samun","rezzed":true}]}]}),
            &[("bellona", 1), ("measured_response", 1)],
        );
        p.game.runner.points = p.game.goal - 2;
        p.game.runner.clicks = 0;
        attack(&mut p, "hq");
        if credits == 5 {
            assert_eq!(p.game.winner, Some(Runner));
        } else {
            assert_eq!(p.game.runner.hand.len(), 5);
        }
    }
}

#[test]
fn rebuild_before_paying_a_steal_cost_when_a_damage_upgrade_will_follow() {
    for clicks in [0, 4] {
        let mut p = listed_position(
            json!({"runner":{"hand":["sure_gamble","sure_gamble"]},"servers":[{"id":"remote1","root":["send_a_message",{"id":"angelique_garza_correa","rezzed":true},{"id":"daniela_jorge_inacio","rezzed":true}]}]}),
            &[
                ("send_a_message", 1),
                ("angelique_garza_correa", 1),
                ("daniela_jorge_inacio", 1),
            ],
        );
        p.game.runner.clicks = clicks;
        attack(&mut p, "remote1");
        assert!(p.game.runner.scored.is_empty());
        if clicks > 0 {
            assert_eq!(p.game.runner.hand.len(), 2);
            finish(&mut p);
            assert_eq!(p.game.runner.scored.len(), 1);
        } else {
            assert!(p.game.runner.hand.is_empty());
        }
        assert!(p.game.winner.is_none());
    }
}

#[test]
fn tutor_only_installs_the_breaker_when_the_runner_keeps_response_money() {
    for credits in [10, 11] {
        let mut p = listed_position(
            json!({"runner":{"deck":["sang_kancil"],"hand":["mutual_favor","sure_gamble","sure_gamble","sure_gamble"]}}),
            &[("measured_response", 1)],
        );
        p.game.runner.points = 4;
        let uid = p.game.runner.deck[0].uid;
        attack(&mut p, "archives");
        p.game.runner.clicks = 1;
        p.game.runner.credits = credits;
        p.choose(|a| a.kind == "play" && a.id == id("mutual_favor").ok());
        settle(&mut p);
        assert_eq!(
            p.game.runner.hand.iter().any(|c| c.uid == uid),
            credits == 10
        );
        assert_eq!(p.game.rig.iter().any(|c| c.uid == uid), credits == 11);
    }
}

#[test]
fn scored_recovery_and_visible_income_can_fund_the_second_response() {
    let mut p = listed_position(
        json!({"corp":{"credits":5,"scored":[{"id":"the_basalt_spire","counters":{"agenda":1}}]},"runner":{"hand":["sure_gamble","sure_gamble"]},"servers":[{"id":"remote1","root":[{"id":"anthill_excavation_contract","rezzed":true,"counters":{"credit":8}}]}]}),
        &[("measured_response", 1)],
    );
    p.game.runner.points = 4;
    attack(&mut p, "archives");
    p.game.runner.credits = 12;
    p.game.runner.tags = 1;
    p.game.runner.clicks = 2;
    let v = p.observe();
    p.memory.knowledge.observe(&v, ARCHITECT, true);
    let x = Seat::new(&v, &p.memory, p.context());
    assert!(x.response_risk(2, 12, x.steal_threat()));
    // Without an income event, draw twice to absorb one hit and
    // buy out the other. With it, both buyouts fit after one click.
    let hand = p.game.runner.hand.clone();
    for card in &mut p.game.runner.hand {
        card.id = id("surfer").unwrap();
    }
    assert_eq!(p.pick().kind, "draw");
    p.game.runner.hand = hand;
    assert_eq!(p.step().id, id("sure_gamble").ok());
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 16);
    let v = p.observe();
    let x = Seat::new(&v, &p.memory, p.context());
    assert!(!x.response_risk(1, 16, x.steal_threat()));
}

#[test]
fn tag_damage_orders_the_per_tag_hit_before_the_spend_on_a_last_chance() {
    let mut p = listed_position(
        json!({"corp":{"credits":3,"hand":["hedge_fund"]}}),
        &[("mindscaping", 1), ("end_of_the_line", 1)],
    );
    let risk = |p: &mut Pilot, last| {
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        Seat::new(&v, &p.memory, p.context()).tag_damage_at(1, last)
    };
    assert_eq!(risk(&mut p, true), 4);
    p.game.corp.credits = 4;
    assert_eq!(risk(&mut p, false), 4);
    assert_eq!(risk(&mut p, true), 5);
    let mut card = p.game.corp.deck.pop().unwrap();
    card.id = id("mindscaping").unwrap();
    card.faceup = true;
    p.game.corp.discard.push(card);
    assert_eq!(risk(&mut p, true), 4);
}

#[test]
fn declining_prevention_on_the_final_click_preserves_a_payable_archives_win() {
    for (cash, n, boosted, pay) in [
        (8, 4, false, false),
        (10, 4, false, true),
        (8, 3, false, true),
        (8, 4, true, true),
        (8, 5, true, false),
    ] {
        let scored = if boosted {
            vec!["the_cleaners"]
        } else {
            vec![]
        };
        let mut p = listed_position(
            json!({"corp":{"hand":["measured_response"],"scored":scored},
                "runner":{"credits":cash,"hand":vec!["sure_gamble";n]}}),
            &[("bellona", 1), ("measured_response", 1)],
        );
        if boosted {
            p.opponent.insert(id("the_cleaners").unwrap(), 1);
        }
        p.game.runner.points = p.game.goal - 2;
        let mut card = p.game.corp.deck.pop().unwrap();
        card.id = id("bellona").unwrap();
        card.faceup = true;
        p.game.corp.discard.push(card);
        p.game.active = Corp;
        p.game.side = Corp;
        p.game.last_runner.successful.ensure_total(1);
        p.game.corp.clicks = 1;
        p.choose(|a| a.kind == "play" && a.id == id("measured_response").ok());
        settle(&mut p);
        assert!(p.game.winner.is_none());
        assert_eq!(p.game.runner.credits, if pay { cash - 8 } else { cash });
        if !pay {
            p.game.active = Runner;
            p.game.side = Runner;
            p.game.runner.clicks = 4;
            attack(&mut p, "archives");
            assert_eq!(p.game.winner, Some(Runner));
        }
    }
}

#[test]
fn save_the_prevention_fee_when_another_card_cannot_cover_a_pair() {
    let mut p = listed_position(
        json!({"runner":{"credits":7,"hand":vec!["surfer";4],"deck":vec!["sure_gamble";8]},
            "corp":{"credits":9,"hand":["measured_response"],"deck":["measured_response","offworld_office"]}}),
        &[("measured_response", 2), ("offworld_office", 1)],
    );
    p.game.corp.points = 4;
    assert_eq!(p.pick().kind, "credit");
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    // A blind threat justifies saving up without treating the pair as
    // certain when deciding whether to keep running.
    assert!(!seat.response_risk(4, 7, 4));
    p.game.runner.credits = 8;
    p.game.runner.hand.pop();
    assert_eq!(p.pick().kind, "draw");
    p.game.corp.credits = 8;
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    assert_eq!(seat.response_reserve(true), None);
}

#[test]
fn repeated_meat_hits_need_a_retention_payment_or_a_permanent_shield() {
    for (guard, cash, lethal) in [
        ("guru_davinder", 3, true),
        ("guru_davinder", 4, false),
        ("paparazzi", 0, false),
    ] {
        let mut p = listed_position(
            json!({"runner":{"credits":cash,"hand":vec!["surfer";3]},"rig":[guard],
                "corp":{"credits":10,"hand":["measured_response","measured_response"]}}),
            &[("measured_response", 2)],
        );
        p.game.runner.points = 4;
        let v = p.observe();
        let runner = Seat::new(&v, &p.memory, p.context());
        assert_eq!(runner.success_damage(3, cash, 4, true), lethal);

        p.game.active = Corp;
        p.game.side = Corp;
        p.game.last_runner.successful.ensure_total(1);
        p.game.corp.clicks = 2;
        let v = p.observe();
        let m = Memory::default();
        let list = List::from([(id(guard).unwrap(), 1)]);
        let corp = Seat::new(
            &v,
            &m,
            Context {
                own: Some(&p.opponent),
                opponent: Some(&list),
                ..p.context()
            },
        );
        assert_eq!(corp.lethal_response().is_some(), lethal);
        for _ in 0..2 {
            p.choose(|a| a.kind == "play" && a.id == id("measured_response").ok());
            settle(&mut p);
        }
        assert_eq!(p.game.winner == Some(Corp), lethal);
    }
}

#[test]
fn cover_a_payable_after_run_hit_before_using_the_income_engine() {
    for copies in [0, 1] {
        let mut p = listed_position(
            json!({"clicks":1,"rig":["magnum_opus"],"runner":{"credits":0,"hand":[]},
                 "corp":{"credits":5,"hand":["hedge_fund"]}}),
            &[("hedge_fund", 9), ("neural_emp", copies)],
        );
        attack(&mut p, "archives");
        assert_eq!(p.pick().kind.key() == "draw", copies > 0);
    }
}

#[test]
fn spend_the_credit_reserve_to_remove_a_lethal_score_trigger() {
    let mut p = listed_position(
        json!({"clicks":3,
        "runner":{"credits":4,"hand":["cleaver","cleaver"]},
        "corp":{"credits":6,"hand":["breaking_news"]},
        "servers":[{"id":"remote1","root":[{"id":"phat_gioan_baotixita","rezzed":true,"counters":{"power":2}}]}]}),
        &[
            ("breaking_news", 2),
            ("phat_gioan_baotixita", 1),
            ("hedge_fund", 8),
        ],
    );
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert!(
        p.game
            .corp
            .discard
            .iter()
            .any(|c| c.id == id("phat_gioan_baotixita").unwrap())
    );
}

#[test]
fn remove_a_revealed_payable_damage_source_before_risking_grip_elsewhere() {
    let mut p = listed_position(
        json!({"clicks":2,
        "runner":{"credits":1,"hand":vec!["sure_gamble";3]},
        "corp":{"credits":6,"hand":["hedge_fund"]},
        "servers":[{"id":"remote1","root":[{"id":"ronin","rezzed":false,"counters":{"advancement":3}}]}]}),
        &[("ronin", 1), ("hedge_fund", 9)],
    );
    attack(&mut p, "remote1");
    assert_eq!(p.step().kind, "credit");
    settle(&mut p);
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert!(
        p.game
            .corp
            .discard
            .iter()
            .any(|q| q.id == id("ronin").unwrap())
    );
}

#[test]
fn a_survivable_remote_ambush_can_leave_too_few_draws_to_cover_a_known_hit() {
    let p = listed_position(
        json!({"runner":{"hand":vec!["unity";4],"deck":vec!["sure_gamble";5]},
            "corp":{"credits":6,"hand":["hedge_fund"]},
            "servers":[{"id":"remote1","root":[{"id":"ronin","rezzed":true,"counters":{"advancement":2}}]},
                       {"id":"remote2","root":[{"id":"snare","rezzed":false}]}]}),
        &[("ronin", 1), ("snare", 1), ("hedge_fund", 9)],
    );
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    assert!(s.ambush_reply(s.server("remote2"), 4, 1, 6));
    assert!(!s.ambush_reply(s.server("remote2"), 4, 1, 5));
    assert!(!s.ambush_reply(s.server("remote2"), 4, 2, 6));
}

#[test]
fn a_last_click_remote_probe_prices_the_tag_and_hit_on_one_trap() {
    for trap in ["snare", "byte"] {
        let mut p = listed_position(
            json!({"clicks":1,
                "runner":{"credits":17,"hand":vec!["sure_gamble";6]},
                "corp":{"credits":9,"hand":["scorched_earth"],"deck":["project_atlas"]},
                "servers":[{"id":"remote1","root":[{"id":trap,"rezzed":false}]}]}),
            &[(trap, 1), ("scorched_earth", 1), ("project_atlas", 2)],
        );
        p.game.runner.points = p.game.goal - 3;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let site = s.server("remote1");
        assert!(s.ambush_reply(site, 6, 0, 5));
        assert!(!s.ambush_reply(site, 6, 0, 4));
        assert!(!s.ambush_reply(site, 7, 0, 9));
        assert!(!s.ambush_reply(site, 6, 1, 9));
        assert!(s.run("remote1", 0) <= 0);
        p.apply(Action::Run("remote1".into()));
        settle(&mut p);
        assert!(p.game.this_turn.successful.is_empty());
        assert_eq!(p.game.runner.hand.len(), 6);
    }
}

#[test]
fn access_and_its_possible_response_share_the_corp_bank() {
    let mut p = listed_position(
        json!({"runner":{"credits":4,"hand":vec!["surfer";4],"deck":vec!["sure_gamble";8]},
           "corp":{"credits":7,"hand":["snare","neural_emp"],"deck":["neural_emp","offworld_office"]}}),
        &[("snare", 1), ("neural_emp", 2), ("offworld_office", 1)],
    );
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    assert!(seat.draw_for_response(4));
    assert!(!seat.draw_for_response(5));
    assert_eq!(p.pick().kind, "draw");
    // Paying four for the trap and clicking for one leaves enough for
    // just one operation. Four cards now survive the entire sequence.
    p.game.corp.credits = 6;
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    assert!(!seat.draw_for_response(4));
}

#[test]
fn a_single_blind_discard_does_not_justify_another_known_hit() {
    let mut p = listed_position(
        json!({"runner":{"credits":4,"hand":vec!["surfer";5]},
             "corp":{"credits":10,"hand":["hedge_fund"],"deck":["offworld_office"],
                "discard":["shock",{"id":"offworld_office","faceup":false}]},
             "servers":[{"id":"rd","ice":["wall_of_static"]},{"id":"hq","ice":["wall_of_static"]}]}),
        &[
            ("offworld_office", 2),
            ("wall_of_static", 2),
            ("hedge_fund", 1),
            ("shock", 1),
        ],
    );
    assert_ne!(p.pick().server.as_deref(), Some("archives"));
    p.game.corp.discard[1].faceup = true;
    assert_eq!(p.pick().server.as_deref(), Some("archives"));
}

#[test]
fn remove_an_open_start_of_turn_damage_source_before_it_fires_again() {
    let mut p = listed_position(
        json!({"runner":{"credits":4,"hand":vec!["surfer";5]},
             "corp":{"credits":10,"hand":["hedge_fund"],"deck":["offworld_office"]},
             "servers":[{"id":"remote1","root":[{"id":"bio_ethics_association","rezzed":true}]}]}),
        &[
            ("offworld_office", 1),
            ("hedge_fund", 1),
            ("bio_ethics_association", 1),
        ],
    );
    let offer = p.step();
    assert_eq!(offer.server.as_deref(), Some("remote1"), "{offer:?}");
    settle(&mut p);
    assert!(
        p.game
            .corp
            .discard
            .iter()
            .any(|p| p.id.name() == "bio_ethics_association")
    );
}

#[test]
fn prepare_for_a_tag_and_attack_before_risking_a_successful_run() {
    let mut p = listed_position(
        json!({"runner":{"credits":7,"hand":vec!["surfer";3],"deck":vec!["sure_gamble";8]},
            "corp":{"credits":7,"hand":["public_trail"],"deck":["end_of_the_line","offworld_office"]}}),
        &[
            ("public_trail", 1),
            ("end_of_the_line", 1),
            ("offworld_office", 1),
        ],
    );
    assert_eq!(p.pick().kind, "draw");
    p.game.runner.credits = 8;
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    assert_eq!(seat.response_reserve(true), None);
    p.game.runner.credits = 7;
    p.game.corp.credits = 5;
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    assert_eq!(seat.response_reserve(true), None);
}

#[test]
fn one_draw_cannot_supply_both_the_tag_and_the_attack() {
    let mut p = listed_position(
        json!({"runner":{"credits":5,"hand":vec!["surfer";3],"deck":vec!["sure_gamble";8]},
            "corp":{"credits":6,"hand":["hedge_fund"],"deck":["public_trail","end_of_the_line"]}}),
        &[
            ("public_trail", 1),
            ("end_of_the_line", 1),
            ("hedge_fund", 1),
        ],
    );
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    assert!(seat.response_risk(3, 5, 0));
    attack(&mut p, "hq");
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    // The Corp needs its spare click to bank. HQ has been revealed,
    // and either operation could still be the next mandatory draw.
    assert_eq!(
        p.memory.knowledge.known_hq().collect::<Vec<_>>(),
        [id("hedge_fund").unwrap()]
    );
    assert!(!seat.response_risk(3, 5, 0));
}

#[test]
fn pay_for_a_lethal_response_even_on_the_first_corp_click() {
    let mut p = listed_position(
        json!({"runner":{"credits":13,"hand":vec!["surfer";3]},
            "corp":{"credits":7,"hand":["measured_response"]}}),
        &[("measured_response", 1)],
    );
    p.game.runner.points = 4;
    p.game.active = Corp;
    p.game.side = Corp;
    p.game.last_runner.successful.ensure_total(1);
    p.game.corp.clicks = 3;
    p.choose(|a| a.kind == "play" && a.id == id("measured_response").ok());
    settle(&mut p);
    assert!(p.game.winner.is_none());
    assert_eq!(p.game.runner.credits, 5);
    assert_eq!(p.game.runner.hand.len(), 3);
}

#[test]
fn faceup_agenda_and_funded_upgrade_use_the_same_grip_after_ice() {
    // With five cards a basic run can take the hit on ice and both roots.
    // Paying for a run event removes the vital last card.
    let mut p = access_position(json!({
        "corp":{"identity":"bangun_when_disaster_strikes","credits":6},
        "runner":{"credits":6,"hand":["bravado","unity","unity","unity","unity"]},
        "rig":["sang_kancil"],
        "servers":[{"id":"remote1","ice":[{"id":"syailendra","rezzed":true}],
                    "root":["above_the_law",{"id":"angelique_garza_correa","rezzed":true}]}]
    }));
    p.game.server_mut("remote1").unwrap().root[0].faceup = true;
    let view = p.observe();
    let seat = Seat::new(&view, &p.memory, p.context());
    let event = view
        .offers
        .iter()
        .find(|a| a.id == id("bravado").ok())
        .unwrap();
    assert!(seat.run("remote1", 0) > seat.offered_route(event, "remote1"));
    // Entering anyway on four cards, exit after the ice even without a list.
    p.game.runner.hand.pop();
    attack(&mut p, "remote1");
    assert!(p.game.this_turn.successful.is_empty() && p.game.winner.is_none());
    // When it wins, take the agenda first and never pay the later hit.
    p.game.runner.points = p.game.goal - 2;
    attack(&mut p, "remote1");
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn spend_bad_publicity_on_manual_credit_breaks_without_a_stealth_bonus() {
    for (advances, cash) in [(0, 0), (3, 2)] {
        let mut p = access_position(json!({
            "runner":{"credits":cash,"hand":["sure_gamble"]},
            "rig":["reboot_blackat","r_d_interface"],
            "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true},
                {"id":"ice_wall","rezzed":true,"counters":{"advancement":advances}},
                {"id":"reboot_bailiff","rezzed":true}]}]
        }));
        p.game.bad_pub = 3;
        attack(&mut p, "rd");
        assert!(!p.game.this_turn.successful.is_empty());
        assert_eq!(p.game.runner.credits, 0);
    }
}

#[test]
fn price_the_last_click_like_the_final_movement_window() {
    let p = listed_position(
        json!({
            "clicks":1,"runner":{"hand":["dirty_laundry","unity","unity","unity","unity"]},
            "rig":["r_d_interface"],
            "servers":[{"id":"rd","ice":[{"id":"neural_katana","rezzed":true}]}]
        }),
        &[("neural_katana", 1), ("snare", 3), ("project_atlas", 3)],
    );
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let laundry = v
        .offers
        .iter()
        .find(|a| a.id == id("dirty_laundry").ok())
        .unwrap();
    assert!(seat.run("rd", 0) <= 0);
    assert!(seat.offered_route(laundry, "rd") <= 0);

    // A funded scored ability can cause the same shortfall before
    // access. Exhausting its last counter changes the next run.
    let mut p = listed_position(
        json!({
            "clicks":1,"runner":{"hand":["unity","unity","unity"]},
            "corp":{"scored":[{"id":"house_of_knives","counters":{"agenda":1}}]},
            "rig":["r_d_interface"]
        }),
        &[("house_of_knives", 1), ("snare", 3), ("project_atlas", 3)],
    );
    let quote = |p: &Pilot| Seat::new(&p.observe(), &p.memory, p.context()).run("rd", 0);
    assert!(quote(&p) <= 0);
    p.game.corp.scored[0].agenda = 0;
    assert!(quote(&p) > 0);
}

#[test]
fn a_seen_success_trace_must_still_fund_the_second_operation() {
    let mut p = listed_position(
        json!({
            "runner":{"credits":4,"hand":vec!["surfer";3],"deck":vec!["sure_gamble";8]},
            "corp":{"credits":10,"hand":["sea_source"],"deck":["reboot_scorched_earth"]}
        }),
        &[("sea_source", 1), ("reboot_scorched_earth", 1)],
    );
    let risk = |p: &Pilot, cash| {
        let v = p.observe();
        Seat::new(&v, &p.memory, p.context()).response_risk(3, cash, 0)
    };
    assert!(!risk(&p, 0));
    attack(&mut p, "hq");
    assert!(risk(&p, 0));
    assert!(!risk(&p, 11));
}

#[test]
fn refill_to_pay_a_blind_damaging_steal_and_survive_a_post_run_reply() {
    for (grip, reply, reserve) in [(3, true, true), (4, true, false), (3, false, false)] {
        let op = if reply { "neural_emp" } else { "hedge_fund" };
        let p = listed_position(
            json!({
                "clicks":1, "rig":["r_d_interface"],
                "corp":{"identity":"jinteki_personal_evolution","credits":3,
                        "deck":["clone_retirement","fetal_ai","hedge_fund"],"hand":[op]},
                "runner":{"credits":5,"hand":vec!["unity";grip]}
            }),
            &[("fetal_ai", 3), ("clone_retirement", 3), (op, 1)],
        );
        let v = p.observe();
        let m = p.memory.observed(&v);
        let s = Seat::new(&v, &m, p.context());
        let run = v
            .offers
            .iter()
            .position(|a| a.kind == "run" && a.server.as_deref() == Some("rd"))
            .unwrap();
        let proposed = s.prepare_blind_steal(run).map(|i| v.offers[i].kind.key());
        assert_eq!(proposed, reserve.then_some("draw"), "{grip} {reply}");
    }
}

#[test]
fn weigh_a_last_blind_winning_access_against_an_active_reply() {
    for hits in [1, 2] {
        let mut deck = vec!["offworld_office"; 3];
        if hits == 2 {
            deck.push("measured_response");
        }
        let mut p = listed_position(
            json!({
                "corp":{"hand":["measured_response"],"deck":deck},
                "runner":{"hand":["surfer"]},
                "rig":["corroder"],
                "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]
            }),
            &[
                ("offworld_office", 3),
                ("measured_response", hits),
                ("hedge_fund", 8),
                ("ice_wall", 1),
            ],
        );
        p.game.runner.points = 4;
        attack(&mut p, "archives");
        p.game.runner.credits = 8;
        p.game.runner.clicks = 1;
        let v = p.observe();
        let m = p.memory.observed(&v);
        let s = Seat::new(&v, &m, p.context());
        let rd = s.server("rd");
        let funds = crate::runner::access::Funding {
            cash: 7,
            cards: 1,
            ..Default::default()
        };
        let sample = s
            .central_sample(rd, crate::runner::Access::None, None, funds, 0)
            .unwrap();
        // Three winning cards in one sample. One or two lethal cards
        // in two slots (HQ and the mandatory draw), with visible funds.
        assert_eq!(
            s.win_before_reply(rd, 1, funds, 7, 0, Some(sample)),
            hits == 1
        );
    }
}

#[test]
fn a_second_approach_must_leave_the_defense_for_the_first_success() {
    let mut p = listed_position(
        json!({
            "corp":{"hand":["measured_response"],"deck":["offworld_office"]},
            "runner":{"hand":["surfer"]},
            "rig":["corroder"],
            "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]
        }),
        &[("offworld_office", 2), ("measured_response", 1)],
    );
    p.game.corp.points = 4;
    attack(&mut p, "archives");
    p.game.runner.clicks = 1;
    // One credit to pass. Avoid a lethal expenditure, but take the
    // chance if survival was already impossible or remains funded.
    for (cash, decline) in [(1, false), (8, true), (9, false)] {
        p.game.runner.credits = cash;
        let v = p.observe();
        let m = p.memory.observed(&v);
        let s = Seat::new(&v, &m, p.context());
        assert!(s.exposed_to_response());
        let rd = s.server("rd");
        assert_eq!(
            s.withdraw_for_reply(rd, 1, s.credits - 1, 0, v.runner.deck, || false),
            decline
        );
        assert!(!s.withdraw_for_reply(rd, 1, s.credits - 1, 0, v.runner.deck, || true));
    }
}

#[test]
fn removing_a_score_trigger_must_leave_cover_for_the_new_response() {
    for (credits, response, remove) in [(3, true, false), (12, true, true), (3, false, true)] {
        let mut p = listed_position(
            json!({"clicks":4,
                "runner":{"credits":credits,"hand":[]},
                "corp":{"credits":12,"hand":["breaking_news"]},
                "servers":[{"id":"remote1","root":[{"id":"phat_gioan_baotixita","rezzed":true,"counters":{"power":1}}]}]}),
            &[
                ("breaking_news", 2),
                ("phat_gioan_baotixita", 1),
                ("hedge_fund", 8),
            ],
        );
        p.game.corp.points = 4;
        if response {
            p.opponent.insert(id("measured_response").unwrap(), 2);
        }
        let a = p.step();
        if remove {
            assert_eq!(a.server.as_deref(), Some("remote1"));
            settle(&mut p);
            assert!(
                p.game
                    .corp
                    .discard
                    .iter()
                    .any(|c| c.id == id("phat_gioan_baotixita").unwrap())
            );
        } else {
            assert_eq!(a.kind, "draw");
            settle(&mut p);
            assert_eq!(p.game.runner.hand.len(), 1);
        }
    }
}

#[test]
fn decline_a_discard_install_that_spends_the_last_response_buyout() {
    for (cash, successful, install) in [(10, true, false), (11, true, true), (10, false, true)] {
        let mut p = listed_position(
            json!({
                "corp":{"credits":10,"hand":["measured_response"],
                    "scored":[{"id":"the_basalt_spire","counters":{"agenda":1}}]},
                "runner":{"identity":"magdalene_keino_chemutai_cryptarchitect", "credits":cash,
                    "hand":["unity","sure_gamble","sure_gamble","sure_gamble","sure_gamble","sure_gamble"]}
            }),
            &[("measured_response", 1)],
        );
        p.game.runner.points = 4;
        p.game.runner.clicks = 0;
        if successful {
            p.game.this_turn.successful.push("rd".into());
        }
        p.apply(Action::EndTurn);
        p.choose(|a| a.id == id("unity").ok());
        assert!(
            p.observe()
                .offers
                .iter()
                .any(|a| a.pick_purpose == Some(PickPurpose::Install))
        );
        let offer = p.step();
        assert_eq!(offer.id == id("unity").ok(), install);
    }
}

#[test]
fn finish_a_breach_when_a_held_income_event_covers_the_reply() {
    for cash in [4, 5] {
        let mut p = listed_position(
            json!({"runner":{"credits":cash, "hand":["sure_gamble","surfer"]},
                   "corp":{"credits":7, "deck":["offworld_office","hedge_fund"],
                           "hand":["measured_response"]}}),
            &[
                ("offworld_office", 1),
                ("hedge_fund", 1),
                ("measured_response", 1),
            ],
        );
        p.game.corp.points = 4;
        p.game.runner.clicks = 1;
        attack(&mut p, "rd");
        assert_eq!(p.game.runner.scored.len(), usize::from(cash == 5));
        if cash == 5 {
            assert_eq!(p.step().id, id("sure_gamble").ok());
            settle(&mut p);
            assert_eq!(p.game.runner.credits, 9);
        }
    }
}

#[test]
fn one_spare_click_can_collect_only_the_visible_income_balance() {
    for (loaded, lethal) in [(2, false), (9, true)] {
        let mut p = listed_position(
            json!({"runner":{"credits":14,"hand":vec!["surfer";3]},
                "corp":{"credits":7,"hand":["measured_response","measured_response"]},
                "servers":[{"id":"remote1","root":[{"id":"regolith_mining_license","rezzed":true,
                    "counters":{"credit":loaded}}]}]}),
            &[("measured_response", 2), ("regolith_mining_license", 1)],
        );
        p.game.runner.points = 4;
        let v = p.observe();
        let runner = Seat::new(&v, &p.memory, p.context());
        assert_eq!(runner.success_damage(3, 14, 4, true), lethal);
    }
}

#[test]
fn reserve_buyout_money_on_access_unless_another_click_can_restore_it() {
    for (clicks, bank, asset, trash) in [
        (1, 10, "the_powers_that_be", false),
        (2, 10, "the_powers_that_be", true),
        (1, 7, "regolith_mining_license", true),
        (1, 10, "regolith_mining_license", false),
    ] {
        let mut p = listed_position(
            json!({
                "clicks": clicks,
                "corp":{"credits":bank, "hand":["measured_response"],
                    "scored":[{"id":"the_basalt_spire","counters":{"agenda":1}}]},
                "runner":{"credits":10, "hand":vec!["unity";5]},
                "servers":[{"id":"remote1","root":[{"id":asset,"rezzed":true,"counters":{"credit":9}}]}]
            }),
            &[("measured_response", 1)],
        );
        p.game.runner.points = 4;
        p.apply(Action::Run("remote1".into()));
        for _ in 0..20 {
            if p.game.side == Runner
                && p.observe()
                    .offers
                    .iter()
                    .any(|a| a.access == Some(AccessKind::Trash))
            {
                break;
            }
            p.pass();
        }
        assert_eq!(
            p.pick().access.map(|k| k.key()),
            Some(if trash { "trash" } else { "leave" }),
            "{clicks} {bank} {asset}"
        );
    }
}

#[test]
fn a_blind_pair_does_not_preempt_setup_but_a_seen_copy_restores_the_reserve() {
    let mut deck = vec!["offworld_office"; 10];
    deck.extend(["hedge_fund"; 33]);
    deck.push("measured_response");
    let mut p = listed_position(
        json!({"runner":{"credits":7,"hand":vec!["surfer";4]},
            "corp":{"credits":9,"hand":["measured_response"],"deck":deck}}),
        &[
            ("measured_response", 2),
            ("offworld_office", 10),
            ("hedge_fund", 33),
        ],
    );
    p.game.corp.points = 4;
    p.game.corp.deck.truncate(44);
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    assert!(seat.success_damage(4, 7, 4, true));
    assert_eq!(seat.response_reserve(false), None);
    attack(&mut p, "hq");
    assert_eq!(
        p.memory.knowledge.known_hq().next(),
        id("measured_response").ok()
    );
    // Ask about the original turn budget with the HQ sighting only.
    let mut memory = p.memory.clone();
    memory.runs = Default::default();
    assert!(
        Seat::new(&v, &memory, p.context())
            .response_reserve(false)
            .is_some()
    );
}

#[test]
fn the_steal_follow_up_preserves_the_last_two_tag_clearance_clicks() {
    let mut p = listed_position(
        json!({
            "corp":{"hand":["end_of_the_line"],"deck":["hedge_fund","offworld_office","offworld_office"]},
            "runner":{"hand":["surfer","surfer"]},
            "servers":[{"id":"remote1","root":["offworld_office"]}]
        }),
        &[
            ("offworld_office", 3),
            ("end_of_the_line", 1),
            ("hedge_fund", 9),
        ],
    );
    p.game.runner.points = 2;
    attack(&mut p, "remote1");
    p.game.runner.tags = 2;
    p.game.runner.clicks = 2;
    for _ in 0..2 {
        assert_eq!(p.step().kind, "remove-tag");
        settle(&mut p);
    }
    assert_eq!(p.game.runner.tags, 0);
}

#[test]
fn retain_a_funded_reply_after_success_instead_of_paying_for_a_second_room() {
    for (cash, contest) in [(17, false), (18, true)] {
        let mut p = listed_position(
            json!({
                "clicks":1,
                "runner":{"credits":cash,"hand":vec!["surfer";3]},
                "corp":{"credits":8,"hand":["hedge_fund"],"deck":["measured_response"]},
                "rig":["corroder"],
                "servers":[{"id":"remote1",
                    "ice":[{"id":"ice_wall","rezzed":true,"counters":{"advancement":10}}],
                    "root":[{"id":"offworld_office","rezzed":false}]}]
            }),
            &[
                ("hedge_fund", 9),
                ("measured_response", 1),
                ("offworld_office", 1),
                ("ice_wall", 1),
            ],
        );
        p.game.runner.core = 2;
        p.game.corp.points = 5;
        attack(&mut p, "rd");
        assert_eq!(p.memory.knowledge.top(), id("measured_response").ok());
        let v = p.observe();
        assert_eq!(v.runner.clicks, 1);
        assert_eq!(v.runner.limit, 3);
        let m = p.memory.observed(&v);
        let s = Seat::new(&v, &m, p.context());
        let remote = v
            .offers
            .iter()
            .position(|a| a.kind == "run" && a.server.as_deref() == Some("remote1"))
            .unwrap();
        let bank = v.offers.iter().position(|a| a.kind == "credit").unwrap();
        // Ten credits to pass. At the grip limit the only defense
        // against the Corp's observed next draw costs eight more.
        assert_eq!(
            s.runner_forecast(remote, 20., None, false) > s.runner_forecast(bank, 1., None, false),
            contest
        );
        let played = p.step();
        assert_eq!(
            played.server.as_deref() == Some("remote1"),
            contest,
            "{played:?}"
        );
        settle(&mut p);
        assert!(p.game.runner.credits >= 8);
        assert_eq!(p.game.runner.points, if contest { 2 } else { 0 });
    }
}

#[test]
fn an_install_and_attack_must_leave_the_same_defense_as_immediate_passage() {
    for (cash, funded) in [(19, false), (20, true)] {
        let mut p = listed_position(
            json!({
                "clicks":2,
                "runner":{"credits":cash,"hand":["corroder","corroder","surfer","surfer"]},
                "corp":{"credits":8,"hand":["hedge_fund"],"deck":["measured_response"]},
                "servers":[{"id":"remote1",
                    "ice":[{"id":"ice_wall","rezzed":true,"counters":{"advancement":10}}],
                    "root":[{"id":"offworld_office","rezzed":false}]}]
            }),
            &[
                ("hedge_fund", 9),
                ("measured_response", 1),
                ("offworld_office", 1),
                ("ice_wall", 1),
            ],
        );
        p.game.runner.core = 2;
        p.game.corp.points = 5;
        attack(&mut p, "rd");
        let v = p.observe();
        let m = p.memory.observed(&v);
        let s = Seat::new(&v, &m, p.context());
        let install = v
            .offers
            .iter()
            .position(|a| a.kind == "play" && a.id == id("corroder").ok())
            .unwrap();
        let credit = v.offers.iter().position(|a| a.kind == "credit").unwrap();
        let mut attacks = crate::runner::preparation::Proposals::default();
        s.contest_line(None, &crate::Menu::default(), Some(&mut attacks));
        // Installing alone leaves a safe reserve on either board. A
        // complete proposal must also pay ten credits for the wall.
        let bank = s.runner_forecast(credit, 1., None, false);
        let price = attacks
            .0
            .iter()
            .find(|p| p.first == install)
            .map(|p| p.value);
        assert_eq!(
            price.is_some_and(|v| v > bank),
            funded,
            "{price:?} {bank:?}"
        );
        if funded {
            // The two physical copies can produce the same finish.
            assert_eq!(
                attacks.0.iter().filter(|p| Some(p.value) == price).count(),
                2
            );
        }
        for _ in 0..2 {
            let mut plans = crate::plans::Plans::default();
            plans.add(credit, bank);
            for p in &attacks.0 {
                plans.add(p.first, p.value);
            }
            assert_eq!(plans.best() == Some(install), funded);
            attacks.0.reverse();
        }
        finish(&mut p);
        assert!(p.game.runner.credits >= 8);
        assert_eq!(p.game.runner.points, if funded { 2 } else { 0 });
    }
}

#[test]
fn an_entry_tag_on_the_last_click_requires_a_win_against_a_tag_finisher() {
    for need in [2, 3] {
        let mut p = listed_position(
            json!({
                "clicks":1, "rig":["eru_ayase_pessoa"],
                "runner":{"credits":2,"hand":["mimic","unity"]},
                "corp":{"credits":10,"hand":["end_of_the_line"],
                    "deck":["project_atlas","hedge_fund"]},
                "servers":[
                    {"id":"rd","ice":[{"id":"wall_of_static","rezzed":true}]},
                    {"id":"hq","ice":[{"id":"wall_of_static","rezzed":true}]}
                ]
            }),
            &[
                ("end_of_the_line", 2),
                ("project_atlas", 7),
                ("hedge_fund", 30),
                ("wall_of_static", 2),
            ],
        );
        p.game.runner.points = p.game.goal - need;
        p.memory.knowledge.observe(&p.observe(), ARCHITECT, true);
        p.memory
            .knowledge
            .remember_public(&["project_atlas", "hedge_fund"], &[]);
        if need == 2 {
            assert_eq!(p.step().id, id("eru_ayase_pessoa").ok());
            settle(&mut p);
            assert_eq!(p.game.winner, Some(Runner));
        } else {
            assert_ne!(p.pick().id, id("eru_ayase_pessoa").ok());
        }
    }
}

#[test]
fn draw_for_a_single_reply_until_a_public_sighting_makes_a_second_hit_credible() {
    let mut deck = vec!["hedge_fund"; 21];
    deck.extend(["project_atlas"; 7]);
    deck.extend(["measured_response"; 2]);
    let mut p = listed_position(
        json!({
            "clicks":4, "runner":{"credits":5,"hand":["mimic","mimic"]},
            "corp":{"credits":10, "hand":["hedge_fund","measured_response","hedge_fund"],
                    "deck":deck}
        }),
        &[
            ("measured_response", 3),
            ("hedge_fund", 31),
            ("project_atlas", 7),
        ],
    );
    p.game.runner.points = 3;
    let v = p.observe();
    p.memory.knowledge.observe(&v, ARCHITECT, true);
    // Two basic draws cover one hit and reveal two options before spending
    // the other two clicks. The unseen pair is below the reserve threshold.
    assert_eq!(p.pick().kind, "draw");
    p.memory
        .knowledge
        .remember_public(&[], &["measured_response"]);
    // A second hit now needs just one unseen operation. A larger grip
    // alone will not cover that pair. Begin saving for prevention.
    assert_eq!(p.pick().kind, "credit");
}

#[test]
fn a_blind_hit_can_leave_the_runner_alive_but_exposed_to_a_known_reply() {
    for (clicks, reply, points, attack_now) in [
        (1, "neural_emp", 0, false),
        (2, "neural_emp", 0, true),
        (1, "hedge_fund", 0, true),
        (1, "neural_emp", 5, true),
    ] {
        let mut p = listed_position(
            json!({
                "clicks":clicks, "corp":{"identity":"weyland_consortium_building_a_better_world",
                     "credits":3,"hand":[reply],"deck":["fetal_ai","beanstalk_royalties"]},
                "runner":{"credits":4,"hand":["unity","unity"]}
            }),
            &[("fetal_ai", 3), (reply, 1), ("beanstalk_royalties", 12)],
        );
        p.game.runner.points = points;
        let v = p.observe();
        let mut m = p.memory.observed(&v);
        m.knowledge.remember_public(&[], &[reply]);
        let s = Seat::new(&v, &m, p.context());
        let run = v
            .offers
            .iter()
            .position(|a| a.kind == "run" && a.server.as_deref() == Some("rd"))
            .unwrap();
        let credit = v.offers.iter().position(|a| a.kind == "credit").unwrap();
        // Taking a two-card hit is survivable. A recovery click, a
        // harmless reply or an immediate win each remove the danger.
        let strike = s.runner_forecast(run, 1.5, None, false);
        let save = s.runner_forecast(credit, 1., None, false);
        assert_eq!(
            strike > save,
            attack_now,
            "{clicks} {reply} {points}: {strike:?} {save:?}"
        );
    }
}

#[test]
fn surviving_an_ambush_can_cost_the_cards_saved_for_a_later_steal() {
    for (prize, delay) in [("obokata_protocol", true), ("priority_requisition", false)] {
        let p = listed_position(
            json!({
                "clicks":1,
                "corp":{"identity":"palana_foods_sustainable_growth","credits":4},
                "runner":{"hand":vec!["unity";5]}
            }),
            &[(prize, 2), ("snare", 3), ("hedge_fund", 9)],
        );
        let v = p.observe();
        let m = p.memory.observed(&v);
        let s = Seat::new(&v, &m, p.context());
        assert_eq!(s.lost_preparation(5, 3) > 0., delay);
        assert_eq!(s.lost_preparation(8, 3), 0.);
        let strike = v
            .offers
            .iter()
            .position(|a| a.kind == "run" && a.server.as_deref() == Some("rd"))
            .unwrap();
        let bank = v.offers.iter().position(|a| a.kind == "credit").unwrap();
        let attack = s.runner_forecast(strike, 1.5, None, false);
        let save = s.runner_forecast(bank, 1., None, false);
        assert_eq!(attack < save, delay, "{prize}: {attack:?} {save:?}");
    }
}

#[test]
fn a_known_net_operation_and_charged_root_share_the_next_turn() {
    let emp = id("neural_emp").unwrap();
    let cost = i64::from(emp.card().cost.unwrap());
    for (counters, credits, lethal) in [(3, cost + 1, true), (3, cost, false), (2, cost + 2, false)]
    {
        let p = listed_position(
            json!({
                "runner":{"hand":vec!["unity";3]},
                "corp":{"credits":credits, "hand":["neural_emp"]},
                "servers":[{"id":"remote1","root":[{"id":"ronin","rezzed":true,
                    "counters":{"advancement":counters}}]}]
            }),
            &[("ronin", 1), ("neural_emp", 1), ("hedge_fund", 9)],
        );
        let v = p.observe();
        let mut memory = p.memory.observed(&v);
        memory.knowledge.remember_public(&[], &["neural_emp"]);
        let seat = Seat::new(&v, &memory, p.context());
        assert!(!seat.net_exposed(3, false));
        assert_eq!(seat.net_exposed(3, true), lethal);
        assert_eq!(seat.reply_chance(3, credits), if lethal { 1. } else { 0. });
        assert!(!seat.net_exposed(4, true));
    }
}

#[test]
fn the_steal_cannot_borrow_the_credit_it_spent_for_next_turn_prevention() {
    let p = listed_position(
        json!({
            "runner":{"hand":["unity"],"credits":1, "deck":[]},
            "rig":["net_shield"],
            "corp":{"credits":5, "hand":["neural_emp"]},
        }),
        &[("neural_emp", 1), ("hedge_fund", 9)],
    );
    let v = p.observe();
    let mut memory = p.memory.observed(&v);
    memory.knowledge.remember_public(&[], &["neural_emp"]);
    let seat = Seat::new(&v, &memory, p.context());
    assert!(!seat.exposed_after_steal(0, 0, 1));
    assert!(seat.exposed_after_steal(0, 0, 0));
    // With the stack empty the spare action can still pay for prevention.
    assert!(!seat.exposed_after_steal(0, 1, 0));
}
