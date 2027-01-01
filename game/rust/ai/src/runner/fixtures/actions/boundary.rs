//! Play actual prompts from the Runner's seat. A forced move or opposing
//! decision must not count as another policy observation.
use super::*;
use trace7_rules::runner::Choice;

fn register(p: &mut Pilot, site: &str) {
    let v = p.observe();
    let run = v
        .offers
        .iter()
        .find(|o| o.kind == "run" && o.server.as_deref() == Some(site))
        .unwrap();
    p.memory.runs.observe(&v, p.level);
    p.memory.runs.remember(&v, p.level, run);
    p.apply(Action::Run(site.into()));
}

fn record(p: &mut Pilot) -> Observation {
    let v = p.observe();
    p.memory.runs.observe(&v, p.level);
    v
}

// runRetries:93
#[test]
fn losing_a_psi_bid_does_not_teach_a_failed_route() {
    for defense in ["letheia_nisei", "caprice_nisei"] {
        let mut p = access_position(json!({
            "servers":[{"id":"hq","root":[{"id":defense,"rezzed":true}]}]
        }));
        register(&mut p, "hq");
        let mut bids = 0;
        for _ in 0..30 {
            if p.game.phase == Phase::Action {
                break;
            }
            let v = p.observe();
            if v.psi.is_some() {
                p.apply(Action::Bid(bids));
                bids += 1;
            } else if p.game.actions().contains(&Action::Answer(true)) {
                // Letheia redirects and the Runner jacks out. Caprice can instead
                // end the run itself. Neither result means the route was too dear.
                p.apply(Action::Answer(true));
            } else {
                p.pass();
            }
        }
        assert_eq!(bids, 2);
        assert_eq!(p.game.phase, Phase::Action);
        let v = record(&mut p);
        let hq = v.servers.iter().find(|s| s.id == "hq").unwrap();
        assert!(!p.memory.runs.reached_server("hq"));
        assert_eq!(p.memory.runs.stopped_count(), 0);
        assert!(!p.memory.runs.repeats_stop(&v, hq, None, 1), "{defense}");
    }
}

fn mark(p: &mut Pilot, server: &str) {
    let uid = p
        .game
        .rig
        .iter()
        .find(|p| p.id == id("security_testing").unwrap())
        .unwrap()
        .uid;
    p.game
        .runner_state
        .turn_effects
        .chosen_breach
        .push((uid, server.into(), p.game.serial));
}

fn route_value(p: &Pilot, name: &str) -> i64 {
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    s.run(name, 0)
}

#[test]
fn fired_rows_redirect_to_archives_only_if_the_encounter_is_not_answered() {
    for (site, ice) in [
        ("hq", "susanoo_no_mikoto"),
        ("rd", "reboot_susanoo_no_mikoto"),
    ] {
        let mut p = access_position(json!({
            "runner":{"credits":0,"hand":["inside_job"]},
            "corp":{"hand":["project_atlas"]},
            "servers":[{"id":site,"ice":[{"id":ice,"rezzed":true}]}]
        }));
        assert_eq!(route_value(&p, site), route_value(&p, "archives"));
        assert_ne!(p.pick().server.as_deref(), Some(site));

        // A real bypass keeps the original successful run and breach.
        p.game.runner.credits = 3;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let event = v.offers.iter().find(|a| a.kind == "play").unwrap();
        assert!(s.offered_route(event, site) > s.run(site, 0));
    }
}

#[test]
fn hard_does_not_refill_a_dwindling_rd_for_lamprey_alone() {
    for count in [1, 2] {
        let hand = vec!["project_atlas"; count];
        let mut p = super::historical_damage::listed_position(
            json!({
                "runner":{"credits":5},
                "corp":{"credits":3,"hand":hand},
                "rig":["lamprey"],
                "servers":[{"id":"hq","ice":[{"id":"miraju","rezzed":true}]},
                           {"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]
            }),
            &[
                ("miraju", 1),
                ("ice_wall", 1),
                ("project_atlas", count as u16),
                ("hedge_fund", 3),
            ],
        );
        p.game.corp.deck.truncate(3);
        p.game.runner.points = p.game.goal - 2;
        p.memory.knowledge.remember_public(&[], &hand);

        // The Corp can decline the draw and shuffle one card out of HQ.
        // With two known agendas the Runner can still steal the other.
        if count == 1 {
            let v = p.observe();
            let seat = Seat::new(&v, &p.memory, p.context());
            assert!(seat.finishing_run().is_none());
        }
        let pick = p.pick();
        assert_eq!(
            pick.kind == "run" && pick.server.as_deref() == Some("hq"),
            count == 2,
            "HQ size {count}, HQ value {}",
            route_value(&p, "hq")
        );
    }
}

#[test]
fn a_blind_hq_run_should_not_supply_the_next_mandatory_draw() {
    let mut p = super::historical_damage::listed_position(
        json!({
            "clicks":1, "runner":{"credits":10,"hand":["inside_job"]},
            "corp":{"hand":["project_atlas","hostile_takeover","hedge_fund"]},
            "servers":[{"id":"hq","ice":[{"id":"miraju","rezzed":true}]},
                       {"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]
        }),
        &[
            ("miraju", 1),
            ("ice_wall", 1),
            ("project_atlas", 1),
            ("hostile_takeover", 1),
            ("hedge_fund", 3),
        ],
    );
    p.game.corp.deck.truncate(4);
    assert!(route_value(&p, "hq") > 0);
    // The Corp can sustain the cycle even with more than a hand left
    // if the Runner keeps returning cards as fast as the Corp draws.
    p.game.corp.deck.truncate(3);
    assert_eq!(route_value(&p, "hq"), 0);
    p.game.corp.deck.truncate(1);
    assert_eq!(route_value(&p, "hq"), 0);
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let event = v.offers.iter().find(|a| a.kind == "play").unwrap();
    assert!(seat.offered_route(event, "hq") > 0);

    // One return can hide either title, but not both agendas.
    p.memory.knowledge.remember_public(&[], &["project_atlas"]);
    assert_eq!(route_value(&p, "hq"), 0);
    p.memory
        .knowledge
        .remember_public(&[], &["project_atlas", "hostile_takeover"]);
    assert!(route_value(&p, "hq") > 0);
}

#[test]
fn a_shuffle_can_hide_only_as_many_prizes_as_the_live_rows_allow() {
    let hand = ["project_atlas", "hostile_takeover"];
    let mut p = super::historical_damage::listed_position(
        json!({
            "clicks":1, "runner":{"credits":10,"hand":["inside_job"]},
            "corp":{"hand":hand},
            "servers":[{"id":"hq","ice":[{"id":"next_sapphire","rezzed":true}]},
                       {"id":"archives","ice":[{"id":"next_bronze","rezzed":false}]}]
        }),
        &[
            ("next_sapphire", 1),
            ("next_bronze", 1),
            ("project_atlas", 1),
            ("hostile_takeover", 1),
            ("hedge_fund", 3),
        ],
    );
    p.game.runner.points = p.game.goal - 1;
    p.game.corp.deck.truncate(2);
    p.memory.knowledge.remember_public(&[], &hand);
    assert!(route_value(&p, "hq") > 0);
    p.game.server_mut("archives").unwrap().ice[0].rezzed = true;
    assert_eq!(route_value(&p, "hq"), 0);

    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let bypass = v.offers.iter().find(|a| a.kind == "play").unwrap();
    assert!(seat.offered_route(bypass, "hq") > 0);
    assert!(!seat.changes_known_pile(seat.server("hq"), bypass.id));
}

#[test]
fn a_shuffle_can_keep_refilling_rd_beyond_the_last_hand() {
    use trace7_rules::observation::{HqChange, RunEvent};
    let p = super::historical_damage::listed_position(
        json!({
            "clicks":1,
            "corp":{"hand":["hedge_fund","project_atlas","hostile_takeover"]},
            "servers":[{"id":"hq","ice":[{"id":"next_sapphire","rezzed":true}]}]
        }),
        &[
            ("next_sapphire", 1),
            ("hedge_fund", 3),
            ("project_atlas", 2),
            ("hostile_takeover", 2),
        ],
    );
    let mut v = p.observe();
    v.corp.deck = 7;
    v.corp_draws = 10;
    v.corp_shuffles = 2;
    v.runner.points = i64::from(p.game.goal - 1);
    let value = |v: &Observation| Seat::new(v, &p.memory, p.context()).run("hq", 0);
    let seen = HqChange::Seen(id("hedge_fund").unwrap());
    v.hq_changes.recent = vec![(8, seen), (9, seen)];
    v.run_events = vec![
        RunEvent::Outcome {
            server: "hq".into(),
            success: true,
            stopped_by_ice: false,
        };
        2
    ];
    assert_eq!(value(&v), 0, "two blind visits just replaced the draw");
    v.corp_shuffles = 0;
    assert!(
        value(&v) > 0,
        "two misses without shuffling are ordinary variance"
    );
    v.corp_shuffles = 2;
    v.hq_changes.recent.push((10, HqChange::Arrived(None)));
    assert!(value(&v) > 0, "an extra hidden arrival reopens the sample");
    v.hq_changes.recent.pop();
    v.hq_changes.recent[0].0 = 9;
    assert!(value(&v) > 0, "multiaccess is a single sample period");
    v.hq_changes.recent[0] = (8, HqChange::Seen(id("project_atlas").unwrap()));
    assert!(value(&v) > 0, "a prize breaks the streak");
    v.hq_changes.recent[0] = (8, seen);
    v.run_events.pop();
    assert!(value(&v) > 0, "reveals alone are insufficient");
}

#[test]
fn a_replaced_or_spent_shuffle_does_not_change_the_breach() {
    let p = access_position(json!({
        "servers":[{"id":"hq","ice":[{"id":"next_sapphire","rezzed":true}]}]
    }));
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let site = seat.server("hq");
    assert!(seat.changes_known_pile(site, None));
    for case in ["broken", "fired", "suppressed", "replaced"] {
        let mut site = site.clone();
        let ice = &mut site.ice[0];
        let row = &mut ice.subs[2];
        match case {
            "broken" => row.broken = true,
            "fired" => row.fired = true,
            "suppressed" => ice.suppressed = true,
            _ => {
                row.effect = trace7_rules::observation::row::Consequence {
                    damage: Some(1),
                    ..Default::default()
                }
            }
        }
        assert!(!seat.changes_known_pile(&site, None), "{case}");
    }
}

#[test]
fn a_dynamic_shuffle_allows_a_full_rd_breach_and_a_funded_break() {
    let mut p = super::historical_damage::listed_position(
        json!({
            "clicks":1, "runner":{"credits":10},
            "corp":{"hand":["hedge_fund"]},
            "rig":["r_d_interface","zu_13_key_master"],
            "servers":[{"id":"rd","ice":[{"id":"next_sapphire","rezzed":true}]}]
        }),
        &[
            ("next_sapphire", 1),
            ("project_atlas", 1),
            ("hedge_fund", 2),
        ],
    );
    p.game.runner.points = p.game.goal - 2;
    p.game.corp.deck.truncate(2);
    p.memory.knowledge.remember_public(&["project_atlas"], &[]);
    assert_eq!(route_value(&p, "rd"), 0);
    p.game.runner.credits = 60;
    assert!(
        route_value(&p, "rd") > 0,
        "a funded break protects the known top"
    );
    p.game.runner.credits = 10;
    p.game.corp.deck.truncate(1);
    assert!(
        route_value(&p, "rd") > 0,
        "two accesses cover the shuffled deck"
    );
}

#[test]
fn bypassing_one_shuffle_still_leaves_the_other_and_its_extra_rows() {
    let p = access_position(json!({
        "runner":{"credits":10,"hand":["inside_job"]},
        "corp":{"hand":["project_atlas","hedge_fund","hostile_takeover"]},
        "servers":[{"id":"hq","ice":[{"id":"next_sapphire","rezzed":true},
                                    {"id":"next_sapphire","rezzed":true}]}]
    }));
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let site = seat.server("hq");
    let bypass = id("inside_job").unwrap();
    assert_eq!(seat.hq_returns_on_path(site, None), 4);
    assert_eq!(seat.hq_returns_on_path(site, Some(bypass)), 2);
    let mut site = site.clone();
    let mut stop = trace7_rules::observation::Row::default();
    stop.granted = true;
    stop.effect.end = Some("run");
    stop.passage = trace7_rules::observation::row::Passage::EndRun;
    site.ice[0].subs.push(stop);
    assert!(seat.bypass_arrival(&site, bypass).is_none());
}

#[test]
fn a_cheap_complete_break_still_needs_funding_before_it_protects_hq() {
    let mut p = super::historical_damage::listed_position(
        json!({
            "clicks":1, "runner":{"credits":1},
            "corp":{"hand":["project_atlas"]},
            "rig":["amina"],
            "servers":[{"id":"hq","ice":[{"id":"next_sapphire","rezzed":true}]}]
        }),
        &[
            ("next_sapphire", 1),
            ("project_atlas", 1),
            ("hedge_fund", 2),
        ],
    );
    p.game.corp.deck.truncate(2);
    p.game.runner.points = p.game.goal - 2;
    p.memory.knowledge.remember_public(&[], &["project_atlas"]);
    // Amina breaks all three for two credits. Its refund comes later.
    assert_eq!(route_value(&p, "hq"), 0);
    p.game.runner.credits = 2;
    assert!(route_value(&p, "hq") > 0);
}

#[test]
fn a_remote_bluff_only_justifies_racing_a_refill_at_game_point() {
    let mut p = super::historical_damage::listed_position(
        json!({
            "clicks":1, "runner":{"credits":10},
            "corp":{"hand":["project_atlas","hedge_fund","hedge_fund"]},
            "servers":[{"id":"hq","ice":[{"id":"miraju","rezzed":true}]},
                       {"id":"remote1","root":[{"id":"cerebral_overwriter",
                                                "counters":{"advancement":3}}]}]
        }),
        &[
            ("miraju", 1),
            ("project_atlas", 2),
            ("hedge_fund", 3),
            ("cerebral_overwriter", 1),
        ],
    );
    p.game.corp.deck.truncate(1);
    // The same hidden card could be a two-point agenda in either case.
    p.game.corp.points = p.game.goal - 3;
    assert_eq!(route_value(&p, "hq"), 0);
    p.game.corp.points += 1;
    assert!(route_value(&p, "hq") > 0);
}

#[test]
fn a_standing_bluff_does_not_keep_funding_blind_central_runs() {
    for listed in [false, true] {
        let mut p = super::historical_damage::listed_position(
            json!({
                "clicks":1, "runner":{"credits":10},
                "corp":{"hand":["hedge_fund","hedge_fund"]},
                "servers":[{"id":"hq","ice":[{"id":"miraju","rezzed":true}]},
                           {"id":"remote1","root":[{"id":"cerebral_overwriter",
                                                "counters":{"advancement":4}}]}]
            }),
            &[
                ("miraju", 1),
                ("project_atlas", 1),
                ("hedge_fund", 2),
                ("cerebral_overwriter", 1),
            ],
        );
        if !listed {
            p.opponent.clear();
            p.practice = false;
        }
        p.game.corp.deck.truncate(usize::from(!listed));
        let see = |p: &mut Pilot| {
            let v = p.observe();
            p.memory.knowledge.observe(&v, p.level, listed);
        };
        see(&mut p);
        see(&mut p);
        assert!(route_value(&p, "hq") > 0, "new threat, listed={listed}");
        let saved = serde_json::to_value(&p.memory).unwrap();
        p.memory = serde_json::from_value(saved).unwrap();
        p.game.turn += 1;
        see(&mut p);
        assert_eq!(route_value(&p, "hq"), 0, "unchanged, listed={listed}");
        assert_ne!(p.pick().server.as_deref(), Some("hq"));

        // A score or a newly placed counter changes the race.
        p.game.corp.points += 1;
        see(&mut p);
        assert!(route_value(&p, "hq") > 0);
        p.game.turn += 1;
        see(&mut p);
        assert_eq!(route_value(&p, "hq"), 0);
        p.game.server_mut("remote1").unwrap().root[0].advancement += 1;
        see(&mut p);
        assert!(route_value(&p, "hq") > 0);
    }
}

#[test]
fn success_income_alone_should_not_keep_replacing_a_dwindling_rd() {
    for (identity, rig) in [
        ("gabriel_santiago_consummate_professional", vec![]),
        ("kate_mac_mccaffrey_digital_tinker", vec!["desperado"]),
    ] {
        let mut p = super::historical_damage::listed_position(
            json!({
                "clicks":1, "runner":{"identity":identity,"credits":10},
                "corp":{"hand":["hedge_fund","project_atlas","project_atlas"]},
                "rig":rig,
                "servers":[{"id":"hq","ice":[{"id":"miraju","rezzed":true}]}]
            }),
            &[("miraju", 1), ("hedge_fund", 3), ("project_atlas", 2)],
        );
        // A payout still matters when the Corp cannot hold the pool.
        p.game.corp.deck.truncate(3);
        assert!(route_value(&p, "hq") > 0, "{identity}");
        p.game.corp.deck.truncate(2);
        assert_eq!(route_value(&p, "hq"), 0, "{identity}");
        assert_ne!(p.pick().server.as_deref(), Some("hq"));
        p.memory
            .knowledge
            .remember_public(&[], &["project_atlas", "project_atlas"]);
        assert!(route_value(&p, "hq") > 0);
    }
}

#[test]
fn wait_out_an_unchanged_bluff_even_when_a_run_would_earn_credits() {
    let mut p = super::historical_damage::listed_position(
        json!({
            "clicks":1,
            "runner":{"identity":"gabriel_santiago_consummate_professional","credits":9},
            "corp":{"hand":["hedge_fund","hedge_fund"]},
            "servers":[{"id":"hq","ice":[{"id":"miraju","rezzed":true}]},
                       {"id":"remote1","ice":[{"id":"ice_wall","rezzed":true}],
                        "root":[{"id":"project_junebug","counters":{"advancement":5}}]}]
        }),
        &[
            ("miraju", 1),
            ("ice_wall", 1),
            ("project_junebug", 1),
            ("project_atlas", 1),
            ("hedge_fund", 2),
        ],
    );
    p.game.corp.deck.clear();
    p.game.runner.deck.clear();
    p.game.corp.points = p.game.goal - 2;
    let first = p.observe();
    p.memory.knowledge.observe(&first, ARCHITECT, true);
    assert!(
        Seat::new(&first, &p.memory, p.context())
            .protect_last_draw()
            .is_none()
    );

    // The Corp has passed a scoring opportunity without changing the remote.
    p.game.turn += 1;
    let pick = p.step();
    assert_eq!(pick.kind, "credit", "target {:?}", pick.server);
    settle(&mut p);
    if p.game.winner.is_none() {
        p.apply(Action::EndTurn);
        settle(&mut p);
    }
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn an_identified_agenda_still_matters_after_a_missed_score() {
    let mut p = access_position(json!({
        "clicks":1, "runner":{"credits":10},
        "corp":{"hand":["hedge_fund","hedge_fund"]},
        "servers":[{"id":"hq","ice":[{"id":"miraju","rezzed":true}]},
                   {"id":"remote1","root":[{"id":"project_atlas",
                                             "counters":{"advancement":4}}]}]
    }));
    p.game.corp.deck.clear();
    p.game.corp.points = p.game.goal - 2;
    p.memory = p.memory.observed(&p.observe());
    p.game.turn += 1;
    let v = p.observe();
    p.memory = p.memory.observed(&v);
    assert_eq!(route_value(&p, "hq"), 0);
    let site = v.servers.iter().find(|s| s.id == "remote1").unwrap();
    p.memory
        .knowledge
        .observed_roots()
        .insert(site.root[0].uid.clone(), id("project_atlas").unwrap());
    assert!(route_value(&p, "hq") > 0);
}

#[test]
fn a_blind_rd_run_should_not_supply_the_next_mandatory_draw() {
    let mut p = super::historical_damage::listed_position(
        json!({
            "clicks":1, "runner":{"credits":10},
            "corp":{"hand":["hedge_fund","hedge_fund"]},
            "rig":["r_d_interface"],
            "servers":[{"id":"rd","ice":[{"id":"miraju","rezzed":true}]},
                       {"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]
        }),
        &[
            ("miraju", 1),
            ("ice_wall", 1),
            ("project_atlas", 2),
            ("hedge_fund", 3),
        ],
    );
    p.game.corp.deck.truncate(3);
    assert_eq!(route_value(&p, "rd"), 0);
    assert_ne!(p.pick().server.as_deref(), Some("rd"));

    // The same pool still circulates after one return, but empty HQ
    // cannot add another card to R&D.
    let extra = p.game.corp.hand.pop().unwrap();
    p.game.corp.deck.push(extra);
    assert_eq!(route_value(&p, "rd"), 0);
    p.game.corp.deck.push(p.game.corp.hand.pop().unwrap());
    assert!(route_value(&p, "rd") > 0);
}

#[test]
fn refilling_a_central_needs_a_root_the_runner_would_actually_remove() {
    for site in ["hq", "rd"] {
        let mut p = super::historical_damage::listed_position(
            json!({
                "clicks":1, "runner":{"credits":2},
                "corp":{"hand":["hedge_fund","hedge_fund"]},
                "servers":[{"id":site,"ice":[{"id":"miraju","rezzed":true}],
                            "root":[{"id":"caprice_nisei","rezzed":true}]}]
            }),
            &[
                ("miraju", 1),
                ("caprice_nisei", 1),
                ("project_atlas", 2),
                ("hedge_fund", 3),
            ],
        );
        p.game.corp.deck.truncate(1);
        // The trash fee fits, but spending down to one would violate
        // the same reserve the Runner keeps during access.
        assert_eq!(route_value(&p, site), 0, "{site}");
        assert_ne!(p.pick().server.as_deref(), Some(site));
        p.game.runner.credits = 20;
        assert!(route_value(&p, site) > 0, "{site}");
        // An unknown upgrade alone cannot justify another refill.
        p.game.server_mut(site).unwrap().root[0].rezzed = false;
        assert_eq!(route_value(&p, site), 0, "{site}");
    }
}

#[test]
fn a_known_rd_agenda_can_survive_a_shuffle_with_full_coverage_or_a_bypass() {
    let mut p = super::historical_damage::listed_position(
        json!({
            "clicks":1, "runner":{"credits":10,"hand":["inside_job"]},
            "corp":{"hand":["hedge_fund"]},
            "rig":["r_d_interface"],
            "servers":[{"id":"rd","ice":[{"id":"miraju","rezzed":true}]}]
        }),
        &[("miraju", 1), ("project_atlas", 1), ("hedge_fund", 2)],
    );
    p.game.runner.points = p.game.goal - 2;
    p.game.corp.deck.truncate(2);
    p.memory.knowledge.remember_public(&["project_atlas"], &[]);
    assert_eq!(route_value(&p, "rd"), 0);
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let event = v.offers.iter().find(|a| a.kind == "play").unwrap();
    assert!(s.offered_route(event, "rd") > 0);
    p.game.corp.deck.truncate(1);
    assert!(route_value(&p, "rd") > 0);
}

#[test]
fn a_central_read_survives_a_bypass_but_not_an_unbroken_shuffle() {
    for site in ["hq", "rd"] {
        let mut p = super::historical_damage::listed_position(
            json!({
                "runner":{"credits":5,"hand":["inside_job"]},
                "corp":{"hand":["project_atlas"]},
                "servers":[{"id":site,"ice":[{"id":"miraju","rezzed":true}]}]
            }),
            &[("miraju", 1), ("project_atlas", 2), ("hedge_fund", 15)],
        );
        p.game.runner.points = p.game.goal - 2;
        let agenda = ["project_atlas"];
        if site == "hq" {
            p.memory.knowledge.remember_public(&[], &agenda);
        } else {
            p.memory.knowledge.remember_public(&agenda, &[]);
        }
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let event = v.offers.iter().find(|a| a.kind == "play").unwrap();
        assert!(seat.known_rd_finish().is_none());
        assert!(!seat.changes_known_pile(seat.server(site), event.id));
        assert!(
            seat.offered_route(event, site) > seat.run(site, 0),
            "{site}"
        );
    }
}

#[test]
fn keep_the_breach_when_breaking_the_native_row_would_redirect_the_run() {
    for (rig, credits) in [
        (vec!["always_be_running", "mayfly"], 2),
        (vec!["gordian_blade"], 6),
    ] {
        let mut p = access_position(json!({
            "runner":{"credits":credits},
            "corp":{"hand":["hedge_fund","ipo"]},
            "rig":rig,
            "servers":[{"id":"remote1","ice":[{"id":"miraju","rezzed":true}],
                        "root":["project_atlas"]}]
        }));
        let agenda = p.game.server("remote1").unwrap().root[0].uid;
        register(&mut p, "remote1");
        settle(&mut p);
        assert!(
            p.game.runner.scored.iter().any(|c| c.uid == agenda),
            "{rig:?}"
        );
        assert_eq!(p.game.runner.clicks, 3);
        assert_eq!(p.game.runner.credits, credits);
        assert_eq!(p.game.rig.len(), rig.len());
    }
}

#[test]
fn hard_pays_to_keep_the_hq_breach_when_a_redirect_would_miss_the_agenda() {
    // Strength 7 needs three combined boosts from MKUltra, or five boosts
    // and a break from an unmarked Femme. A cheaper Eater denies access.
    for (rig, price) in [
        (vec!["mkultra"], 9),
        (vec!["femme_fatale"], 11),
        (vec!["eater", "mkultra"], 9),
    ] {
        let mut p = access_position(json!({
            "runner":{"credits":price},
            "rig":rig,
            "corp":{"hand":["project_atlas"]},
            "servers":[{"id":"hq","ice":[{"id":"susanoo_no_mikoto","rezzed":true}]}]
        }));
        let agenda = p.game.corp.hand[0].uid;
        register(&mut p, "hq");
        settle(&mut p);
        assert!(
            p.game.runner.scored.iter().any(|c| c.uid == agenda),
            "{rig:?}"
        );
        assert_eq!(p.game.runner.credits, 0, "{rig:?}");
    }
}

#[test]
fn hard_installs_an_access_preserving_answer_to_a_redirect() {
    let mut p = access_position(json!({
        "runner":{"credits":11,"discard":["mkultra"]},
        "rig":["eater"],
        "corp":{"hand":["project_atlas"]},
        "servers":[{"id":"hq","ice":[{"id":"susanoo_no_mikoto","rezzed":true}]}]
    }));
    let answer = p.game.runner.discard[0].uid;
    register(&mut p, "hq");
    settle(&mut p);
    assert!(p.game.rig.iter().any(|c| c.uid == answer));
    assert_eq!(p.game.runner.points, 2);
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn hard_preserves_access_with_a_funded_decoder_but_still_breaks_to_survive() {
    for (credits, grip, access) in [(19, 5, true), (7, 2, false)] {
        let mut p = access_position(json!({
            "runner":{"credits":credits,"hand":vec!["sure_gamble";grip],
                "discard":["black_orchestra","black_orchestra"]},
            "rig":["paperclip","mkultra","eater"],
            "corp":{"deck":["project_atlas","hedge_fund"]},
            "servers":[{"id":"rd","ice":[{"id":"dna_tracker","rezzed":true}]}]
        }));
        register(&mut p, "rd");
        settle(&mut p);
        assert_eq!(p.game.runner.hand.len(), grip);
        assert_eq!(p.game.rig.len(), if access { 4 } else { 3 });
        assert_eq!(p.game.runner.points, if access { 2 } else { 0 });
    }
}

#[test]
fn hard_draws_on_stored_funds_only_for_a_complete_redirect_break() {
    for (credits, paid) in [(7, true), (6, false)] {
        let mut p = super::historical_damage::listed_position(
            json!({
                "runner":{"credits":credits},
                "rig":["mkultra",{"id":"coalescence","counters":{"power":1}}],
                "corp":{"hand":["project_atlas"]},
                "servers":[{"id":"hq","ice":[{"id":"susanoo_no_mikoto","rezzed":true}]}]
            }),
            &[
                ("susanoo_no_mikoto", 1),
                ("project_atlas", 1),
                ("hedge_fund", 8),
            ],
        );
        register(&mut p, "hq");
        // The Runner may cash in unused counters after the run. Check the
        // decision at the ice, while the full break still costs nine.
        for _ in 0..20 {
            if p.game.side == Runner && p.observe().phase == "encounter-ice" {
                break;
            }
            p.pass();
        }
        assert_eq!(p.observe().phase, "encounter-ice");
        let offer = p.step();
        if paid {
            assert_eq!(offer.id, id("coalescence").ok());
        } else {
            assert_eq!(offer.kind, "continue");
            assert_eq!(p.game.runner.credits, credits);
        }
        settle(&mut p);
        assert_eq!(p.game.runner.points, if paid { 2 } else { 0 });
        if paid {
            assert_eq!(p.game.runner.credits, 0);
        }
    }
}

#[test]
fn hard_keeps_the_break_fee_when_the_redirect_is_inert_on_archives() {
    let mut p = access_position(json!({
        "runner":{"credits":9},
        "rig":["mkultra"],
        "corp":{"discard":[{"id":"project_atlas","faceup":true}]},
        "servers":[{"id":"archives","ice":[{"id":"susanoo_no_mikoto","rezzed":true}]}]
    }));
    let agenda = p.game.corp.discard[0].uid;
    register(&mut p, "archives");
    settle(&mut p);
    assert!(p.game.runner.scored.iter().any(|c| c.uid == agenda));
    assert_eq!(p.game.runner.credits, 9);
}

#[test]
fn fired_rows_redirect_the_breach_without_an_hq_only_transfer() {
    let p = access_position(json!({
        "runner":{"credits":3,"hand":["account_siphon","sure_gamble"]},
        "corp":{"credits":5},
        "servers":[{"id":"hq","ice":[{"id":"susanoo_no_mikoto","rezzed":true}]}]
    }));
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let play = v
        .offers
        .iter()
        .find(|o| o.kind == "play" && o.id == id("account_siphon").ok())
        .unwrap();
    let mut visit = None;
    s.quote_offer(play, "hq", 0, Launch::Now, Some(&mut visit));
    let visit = visit.unwrap();
    assert_eq!(visit.site, "archives");
    assert!(visit.access.is_some());
    assert_eq!(
        (visit.wallet.corp, visit.wallet.cash, visit.wallet.tags),
        (5, 3, 0)
    );
}

#[test]
fn fired_rows_reduce_the_entire_breach_but_keep_independent_success_rewards() {
    let mut p = access_position(json!({
        "runner":{"credits":0},
        "corp":{"credits":0,"hand":["project_atlas","project_atlas"]},
        "rig":["hq_interface","security_testing"],
        "servers":[{"id":"hq","ice":[{"id":"sync_bre","rezzed":true},
                                     {"id":"sync_bre","rezzed":true}]}]
    }));
    p.game.runner.points = p.game.goal - 2;
    p.opponent = serde_json::from_value(
        json!({"project_atlas":2, "hedge_fund":8, "sync_bre":2, "crisium_grid":1}),
    )
    .unwrap();
    p.memory
        .knowledge
        .remember_public(&[], &["project_atlas", "project_atlas"]);
    let denied = route_value(&p, "hq");
    assert!(denied <= 0, "{denied}");
    assert_ne!(p.pick().server.as_deref(), Some("hq"));
    // A third option can be omitted instead of losing the last HQ access.
    let mut root = p.game.corp.deck.pop().unwrap();
    root.id = id("crisium_grid").unwrap();
    p.game.server_mut("hq").unwrap().root.push(root);
    let win = route_value(&p, "hq");
    assert!(win > 0, "{win}");
    p.game.server_mut("hq").unwrap().root.clear();
    mark(&mut p, "hq");
    // The trace penalties still apply to access, but the independent
    // payout improves the bid even when two possible tags are expensive.
    let replacement = route_value(&p, "hq");
    assert!(replacement > denied, "{replacement} vs {denied}");
}

#[test]
fn fired_rows_cap_installed_multiaccess_before_valuing_the_known_second_agenda() {
    let mut p = access_position(json!({
        "runner":{"identity":"noise_hacker_extraordinaire"},
        "corp":{"credits":0,"deck":["ice_wall","project_atlas","hedge_fund"]},
        "rig":["r_d_interface"],
        "servers":[{"id":"rd","ice":[{"id":"sync_bre","rezzed":true}]}]
    }));
    p.memory
        .knowledge
        .remember_public(&["ice_wall", "project_atlas"], &[]);
    for (credits, width, points) in [(1, 1, None), (2, 2, Some(2))] {
        p.game.runner.credits = credits;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let run = v
            .offers
            .iter()
            .find(|o| o.kind == "run" && o.server.as_deref() == Some("rd"))
            .unwrap();
        let mut visit = None;
        s.quote_offer(run, "rd", 0, Launch::Now, Some(&mut visit));
        let quota = visit.unwrap().access.unwrap();
        assert_eq!(s.access_width(true, quota, None), width);
        assert_eq!(
            s.known_rd_points(s.server("rd"), quota, None, 0, 1, 0),
            points
        );
    }
}

#[test]
fn fired_rows_lose_an_access_only_when_the_runner_cannot_tie_the_trace() {
    let mut p = access_position(json!({
        "runner":{"credits":1,"identity":"noise_hacker_extraordinaire"},
        "corp":{"credits":0},
        "servers":[{"id":"remote1","root":["oaktown_renovation"],
                    "ice":[{"id":"sync_bre","rezzed":true}]}]
    }));
    p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
    p.game.runner.points = p.game.goal - 2;
    assert!(route_value(&p, "remote1") <= 0);
    p.game.runner.credits = 2;
    assert!(route_value(&p, "remote1") > 0);
}

#[test]
fn security_testing_keeps_success_income_and_central_charges_without_access() {
    // RP vs Andromeda, compare-0, decision 65. The extra R&D access
    // competes with an unobstructed Security Testing assignment.
    let mut p = access_position(json!({
        "runner":{"identity":"andromeda_dispossessed_ristie",
            "credits":14,"hand":["infiltration","corroder","account_siphon"]},
        "corp":{"identity":"jinteki_replicating_perfection",
            "credits":3,"hand":["hedge_fund","mental_health_clinic"]},
        "servers":[
            {"id":"hq","ice":[{"id":"komainu","rezzed":false}]},
            {"id":"rd","ice":[
                {"id":"eli_1_0","rezzed":false},
                {"id":"pup","rezzed":false},
                {"id":"pup","rezzed":false}
            ],"root":["caprice_nisei"]},
            {"id":"remote1","root":[{"id":"jackson_howard","rezzed":true}]},
            {"id":"remote2","root":[{"id":"mental_health_clinic","rezzed":true}]},
            {"id":"remote3","root":[{"id":"sundew","rezzed":true}]}
        ],
        "rig":["desperado","datasucker","security_testing","r_d_interface"]
    }));
    p.own = registered("historical-worlds-andy");
    p.opponent = registered("historical-worlds-rp");
    p.roll = Some(0.8580948465969414);
    mark(&mut p, "archives");
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    assert!(v.corp.discard.is_empty());
    assert_eq!(
        s.replacement_value("archives", s.breach_reward("archives").unwrap()),
        640
    );
    let rd = s.server("rd");
    assert!(rd.ice.iter().all(|p| p.print().is_none()));
    assert_eq!(rd.root.len(), 1);
    assert_eq!(rd.root[0].print(), None);
    let mut baseline = p.observe();
    baseline
        .servers
        .iter_mut()
        .find(|site| site.id == "rd")
        .unwrap()
        .root
        .clear();
    let bare = Seat::new(&baseline, &p.memory, p.context());
    // The hidden upgrade can affect passage but isn't itself a prize.
    let estimate = crate::runner::BreachEstimate {
        grip: 3,
        timely: true,
        ..Default::default()
    };
    assert_eq!(
        s.reward(rd, Access::None, None, estimate),
        bare.reward(bare.server("rd"), Access::None, None, estimate),
    );
    let scores: Vec<_> = v
        .offers
        .iter()
        .map(|a| (a.kind, &a.server, s.menu_score(a)))
        .collect();
    let selected = p.step();
    assert_eq!(selected.kind, "run", "{scores:?}");
    assert_eq!(selected.server.as_deref(), Some("archives"), "{scores:?}");
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 17);
    let virus = p
        .observe()
        .rig
        .into_iter()
        .find(|p| p.id == Some(id("datasucker").unwrap()))
        .unwrap();
    assert_eq!(virus.counters.virus, 1);
}

#[test]
fn filter_a_planned_basic_draw_for_fresh_coverage_but_keep_a_limited_draw() {
    let mut p = access_position(json!({
        "runner":{"hand":["mr_li"],"deck":["corroder","mr_li"]},
        "servers":[{"id":"rd","ice":[{"id":"ice_wall","rezzed":true}]}]
    }));
    let v = p.observe();
    let install = v
        .offers
        .iter()
        .find(|a| a.kind == "play" && a.id == id("mr_li").ok())
        .unwrap();
    assert!(Seat::new(&v, &p.memory, p.context()).rank(install) > 0);
    p.choose(|a| a.kind == "play" && a.id == id("mr_li").ok());
    settle(&mut p);
    let mut v = p.observe();
    let draw = v.offers.iter().position(|a| a.kind == "draw").unwrap();
    let filtered = Seat::new(&v, &p.memory, p.context())
        .substitute_draw(draw)
        .unwrap();
    v.runner.draw_limit = Some(1);
    assert_eq!(
        Seat::new(&v, &p.memory, p.context()).substitute_draw(draw),
        None
    );
    p.apply(p.game.actions()[filtered].clone());
    settle(&mut p);
    assert_eq!(p.game.runner.hand.len(), 1);
    assert_eq!(p.game.runner.hand[0].id, id("corroder").unwrap());
}

#[test]
fn fund_a_plan_with_the_unused_open_assignment_but_not_through_ice() {
    let mut p = access_position(json!({
        "rig":["security_testing"],
        "runner":{"credits":0},
        "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":false}]}]
    }));
    mark(&mut p, "archives");
    let mut v = p.observe();
    let credit = v.offers.iter().position(|a| a.kind == "credit").unwrap();
    let seat = Seat::new(&v, &p.memory, p.context());
    let action = seat.better_income(credit).unwrap();
    assert_eq!(v.offers[action].server.as_deref(), Some("archives"));
    let ice = seat.server("hq").ice.clone();
    v.servers
        .iter_mut()
        .find(|s| s.id == "archives")
        .unwrap()
        .ice = ice;
    assert_eq!(
        Seat::new(&v, &p.memory, p.context()).better_income(credit),
        None
    );
    register(&mut p, "archives");
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 2);
    let v = record(&mut p);
    assert!(
        Seat::new(&v, &p.memory, p.context())
            .open_assignment()
            .is_none()
    );
}

// runRetries:106
#[test]
fn an_automatic_replacement_consumes_only_the_first_success_and_leaves_hidden_prizes() {
    let mut p = access_position(json!({
        "corp":{"discard":[{"id":"project_atlas","faceup":false}]},
        "runner":{"hand":["dirty_laundry","temujin_contract"]},
        "rig":["security_testing","desperado"]
    }));
    mark(&mut p, "archives");
    let before = p.game.runner.credits;
    let v = p.observe();
    assert_eq!(
        Seat::new(&v, &p.memory, p.context()).breach_reward("archives"),
        Some(2)
    );
    register(&mut p, "archives");
    for _ in 0..20 {
        if p.game.phase == Phase::Action {
            break;
        }
        p.pass();
    }
    assert_eq!(p.game.phase, Phase::Action);
    let v = record(&mut p);
    assert_eq!(p.game.runner.credits, before + 3);
    assert!(v.corp.discard.iter().any(|c| c.id.is_none()));
    assert_eq!(p.memory.runs.visits("archives"), 1);
    assert!(p.memory.runs.reached_server("archives"));
    assert!(route_value(&p, "archives") > 0);
    register(&mut p, "archives");
    settle(&mut p);
    record(&mut p);
    assert_eq!(p.game.runner.points, 2);
    assert_eq!(route_value(&p, "archives"), 0);
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let via = id("dirty_laundry").unwrap();
    let plan = definition(via).unwrap().play_runs().next().unwrap().run;
    assert!(s.route("archives", Some(via), 2, 1, Some(plan), Launch::Now) > 0);
    p.choose(|o| o.id == Some(id("temujin_contract").unwrap()) && o.kind == "play");
    for _ in 0..10 {
        let v = p.observe();
        if v.offers
            .iter()
            .any(|a| a.mode.as_deref() == Some("archives"))
        {
            let pick = v
                .offers
                .iter()
                .find(|a| a.mode.as_deref() == Some("archives"))
                .unwrap();
            p.memory.runs.remember(&v, p.level, pick);
            p.apply(Action::Runner(Choice::Assign(Some("archives".to_owned()))));
            break;
        }
        p.pass();
    }
    p.until_action();
    assert!(route_value(&p, "archives") > 0);
}

#[test]
fn preparation_and_route_comparisons_keep_their_prices_in_either_order() {
    // A basic run pays for Ice Wall. Dirty Laundry has its own fee,
    // and the second rig increases the value of a fresh R&D access.
    let mut rd_prices = Vec::new();
    for interface in [false, true] {
        let mut rig = vec!["corroder", "conduit"];
        if interface {
            rig.push("r_d_interface");
        }
        let mut p = access_position(json!({
            "corp":{"credits":4,"hand":["hedge_fund","hedge_fund"]},
            "runner":{"credits":7,"hand":["dirty_laundry","sure_gamble","unity"]},
            "rig":rig,
            "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]
        }));
        p.level = ARCHITECT;
        p.roll = None;
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let offers = &v.offers;
        assert!(
            offers.iter().any(|a| a.kind == "play"
                && a.id == id("dirty_laundry").ok()
                && a.credit_cost == 2)
        );
        assert!(
            offers
                .iter()
                .any(|a| a.kind == "ability" && a.id == id("conduit").ok())
        );
        let rd = offers
            .iter()
            .position(|a| a.kind == "run" && a.server.as_deref() == Some("rd"))
            .unwrap();
        let direct: Vec<_> = offers.iter().map(|a| seat.menu_score(a)).collect();
        let ranks: Vec<_> = offers.iter().map(|a| seat.rank(a)).collect();
        rd_prices.push(direct[rd]);
        assert!(
            direct
                .iter()
                .zip(&ranks)
                .any(|(&cents, &rank)| cents != rank * 10)
        );
        let best = direct.iter().max().unwrap();
        let first = direct.iter().position(|value| value == best);
        for raw_first in [true, false] {
            let menu = crate::Menu::default();
            if raw_first {
                assert_eq!(seat.menu_ranks(&menu), ranks.as_slice());
            }
            assert_eq!(seat.menu_scores(&menu), direct.as_slice());
            assert_eq!(seat.menu_ranks(&menu), ranks.as_slice());
            assert_eq!(seat.route_menu(&menu), first);
        }
    }
    assert!(rd_prices[1] > rd_prices[0]);
}

#[test]
fn a_forced_redirect_pays_the_destination_toll_and_breaches_behind_its_ice() {
    let event = id("maintenance_access").unwrap();
    let mut p = access_position(json!({
        "clicks":2,
        "runner":{"credits":4,"hand":["maintenance_access","mimic","mimic"]},
        "rig":["docklands_pass"],
        "corp":{"hand":["project_atlas","project_atlas"]},
        "servers":[
            {"id":"rd","ice":[{"id":"wall_of_static","rezzed":true}]},
            {"id":"hq","ice":[{"id":"wall_of_static","rezzed":true}],
                "root":[{"id":"manegarm_skunkworks","rezzed":true}]}
        ]
    }));
    p.opponent = List::from([
        (id("project_atlas").unwrap(), 3),
        (id("wall_of_static").unwrap(), 2),
        (id("manegarm_skunkworks").unwrap(), 1),
    ]);
    p.game.runner.points = 3;
    assert_ne!(p.pick().id, Some(event));
    p.game.runner.credits = 5;
    let chosen = p.pick();
    assert_eq!(chosen.id, Some(event), "{chosen:?}");
    p.step();
    settle(&mut p);
    assert_eq!(p.game.runner.credits, 0);
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn price_a_lone_recyclers_exit_before_launch_and_its_trash_on_access() {
    let doctor = id("spin_doctor").unwrap();
    let mut p = access_position(json!({
        "clicks":2, "runner":{"credits":11, "hand":["mimic","mimic","mimic"]},
        "corp":{"discard":["hedge_fund","hedge_fund"]},
        "servers":[{"id":"remote1","root":[{"id":"spin_doctor","rezzed":true}]}]
    }));
    p.opponent = List::from([(doctor, 1), (id("hedge_fund").unwrap(), 3)]);
    assert_eq!(route_value(&p, "remote1"), 0);
    assert_ne!(p.pick().server.as_deref(), Some("remote1"));

    let archives = std::mem::take(&mut p.game.corp.discard);
    assert!(route_value(&p, "remote1") > 0);
    p.game.corp.discard = archives;
    p.apply(Action::Run("remote1".into()));
    settle(&mut p);
    assert!(p.game.corp.discard.iter().any(|card| card.id == doctor));
    assert_eq!(p.game.runner.credits, 9);
}

#[test]
fn a_known_installation_can_pay_for_one_run_without_being_trashed() {
    let mut p = access_position(json!({
        "rig":["security_testing"],"runner":{"credits":1},
        "servers":[{"id":"remote1","root":[{"id":"pad_campaign","rezzed":true}]}]
    }));
    p.opponent = List::from([(id("pad_campaign").unwrap(), 3)]);
    mark(&mut p, "remote1");
    assert!(route_value(&p, "remote1") > 0);
    register(&mut p, "remote1");
    settle(&mut p);
    record(&mut p);
    assert_eq!(p.game.runner.credits, 3);
    assert!(route_value(&p, "remote1") <= 0);
}

#[test]
fn use_a_funded_redirect_for_the_known_winning_pile_over_a_wider_nonwinning_sample() {
    for first in ["hedge_fund", "hostile_takeover"] {
        let tool = id("baker").unwrap();
        let mut p = access_position(json!({
            "clicks":1,
            "runner":{"credits":4,"hand":["mimic","mimic"]},
            "rig":["baker","docklands_pass",{"id":"mantle","counters":{"credit":1}}],
            "corp":{"hand":[first,"hedge_fund"],"deck":["project_atlas","hedge_fund"]},
            "servers":[
                {"id":"rd","ice":[{"id":"wall_of_static","rezzed":true}]},
                {"id":"hq","ice":[{"id":"wall_of_static","rezzed":true}]}
            ]
        }));
        p.opponent = List::from([
            (id("project_atlas").unwrap(), 3),
            (id("hostile_takeover").unwrap(), 1),
            (id("offworld_office").unwrap(), 2),
            (id("wall_of_static").unwrap(), 2),
            (id("hedge_fund").unwrap(), 40),
        ]);
        p.game.runner.points = 4;
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        p.memory
            .knowledge
            .remember_public(&["project_atlas"], &[first, "hedge_fund"]);
        assert_eq!(p.step().id, Some(tool));
        settle(&mut p);
        assert_eq!(p.game.winner, Some(Runner));
    }
}

#[test]
fn hard_accounts_for_seidr_covering_the_first_rd_access_after_clicking_through_eli() {
    let seidr = "seidr_laboratories_destiny_defined";
    for (identity, rig, clicks, covered) in [
        (seidr, vec![], 3, true),
        ("the_syndicate_profit_over_principle", vec![], 3, false),
        (seidr, vec!["r_d_interface"], 3, false),
        (seidr, vec!["corroder"], 1, false),
    ] {
        let mut p = super::historical_damage::listed_position(
            json!({
                "clicks":clicks, "rig":rig, "runner":{"credits":6},
                "corp":{"identity":identity,"discard":[{"id":"ipo","faceup":true}],
                    "deck":["project_vitruvius","offworld_office","project_vitruvius",
                            "offworld_office","project_vitruvius","offworld_office"]},
                "servers":[{"id":"rd","ice":[{"id":"eli_1_0","rezzed":true}]}]
            }),
            &[
                ("project_vitruvius", 3),
                ("offworld_office", 3),
                ("hedge_fund", 8),
                ("ipo", 1),
                ("eli_1_0", 1),
            ],
        );
        p.game.runner.points = p.game.goal - 2;
        // IPO can cover only one card. Corroder can pay for both rows
        // without spending a click during the run, so Seidr never fires.
        let value = route_value(&p, "rd");
        assert_eq!(value > 0, !covered, "{identity} {rig:?} {value}");
        if covered {
            assert_ne!(p.pick().server.as_deref(), Some("rd"));
            let mut v = p.observe();
            v.runner.passage.lost_click_in_run = true;
            assert!(Seat::new(&v, &p.memory, p.context()).run("rd", 0) > 0);
            v.runner.passage.lost_click_in_run = false;
            v.corp.discard[0].id = None;
            assert!(Seat::new(&v, &p.memory, p.context()).run("rd", 0) > 0);
            p.memory = p.memory.observed(&p.observe());
            p.memory
                .knowledge
                .remember_public(&["project_vitruvius"], &[]);
            let current = p.observe();
            let seat = Seat::new(&current, &p.memory, p.context());
            assert!(seat.finishing_run().is_none());
            assert_ne!(p.pick().server.as_deref(), Some("rd"));
        }
    }
}

#[test]
fn an_rd_finish_must_reach_past_both_a_returned_card_and_the_known_prefix() {
    for (first, second, reaches) in [
        ("hedge_fund", None, false),
        ("hedge_fund", Some("offworld_office"), false),
        ("offworld_office", Some("hedge_fund"), true),
    ] {
        let mut p = super::historical_damage::listed_position(
            json!({
                "clicks":4, "rig":["r_d_interface"], "runner":{"credits":6},
                "corp":{"identity":"seidr_laboratories_destiny_defined",
                    "discard":[{"id":"ipo","faceup":true}],
                    "deck":[first,second.unwrap_or("offworld_office"),"offworld_office","hedge_fund"]},
                "servers":[{"id":"rd","ice":[{"id":"eli_1_0","rezzed":true}]}]
            }),
            &[
                ("offworld_office", 3),
                ("hedge_fund", 3),
                ("ipo", 1),
                ("eli_1_0", 1),
            ],
        );
        p.game.runner.points = p.game.goal - 2;
        p.memory = p.memory.observed(&p.observe());
        let prefix = [first, second.unwrap_or("hedge_fund")];
        p.memory
            .knowledge
            .remember_public(&prefix[..1 + usize::from(second.is_some())], &[]);
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        if !reaches {
            assert!(seat.finish_hand().is_none(), "{first} {second:?}");
        }
        assert_eq!(seat.run("rd", 0) > 0, reaches, "{first} {second:?}");
        assert_eq!(
            p.pick().server.as_deref() == Some("rd"),
            reaches,
            "{first} {second:?}"
        );
    }
}

fn face_eli(site: &str, identity: &str, hand: &[&str], extra: &[&str]) -> Pilot {
    let mut rig = vec!["always_be_running", "find_the_truth"];
    rig.extend_from_slice(extra);
    let mut p = super::historical_damage::listed_position(
        json!({
            "clicks":4, "rig":rig, "runner":{"identity":"adam_compulsive_hacker","credits":6},
            "corp":{"identity":identity,"hand":hand,"discard":[{"id":"ipo","faceup":true}],
                "deck":["project_vitruvius","offworld_office","project_vitruvius",
                        "offworld_office","project_vitruvius"]},
            "servers":[{"id":site,"ice":[{"id":"eli_1_0","rezzed":true}]}]
        }),
        &[
            ("project_vitruvius", 3),
            ("offworld_office", 2 + hand.len() as u16),
            ("hedge_fund", 8),
            ("ipo", 1),
            ("eli_1_0", 1),
        ],
    );
    if extra.contains(&"security_testing") {
        mark(&mut p, site);
    }
    // Force only the destination. Hard must decide what to spend at the ice
    // even when its launch planner would have preferred a different server.
    register(&mut p, site);
    let click = Action::Encounter(trace7_rules::run::Choice::ClickBreak(1));
    for _ in 0..20 {
        if p.game.actions().contains(&click) {
            return p;
        }
        p.pass();
    }
    panic!("never offered a click to break Eli on {site}")
}

#[test]
fn hard_keeps_its_clicks_at_eli_for_empty_hq_or_a_single_access_covered_by_seidr() {
    for site in ["hq", "rd"] {
        let mut p = face_eli(site, "seidr_laboratories_destiny_defined", &[], &[]);
        let ipo = p.game.corp.discard[0].uid;
        assert_eq!(p.game.runner.clicks, 3);
        settle(&mut p);
        assert_eq!(p.game.runner.clicks, 3, "{site}");
        assert!(
            !p.game
                .this_turn
                .successful
                .servers()
                .iter()
                .any(|s| s == site)
        );
        assert!(p.game.corp.discard.iter().any(|card| card.uid == ipo));
    }
}

#[test]
fn hard_clicks_through_eli_for_an_agenda_it_can_still_reach() {
    let seidr = "seidr_laboratories_destiny_defined";
    for (site, identity, hand, extra) in [
        ("hq", seidr, vec!["offworld_office"], vec![]),
        ("rd", seidr, vec![], vec!["r_d_interface"]),
        ("rd", seidr, vec![], vec!["top_hat"]),
        ("rd", "the_syndicate_profit_over_principle", vec![], vec![]),
    ] {
        let mut p = face_eli(site, identity, &hand, &extra);
        let ipo = p.game.corp.discard[0].uid;
        let prize = p.game.corp.hand.first().unwrap_or(&p.game.corp.deck[0]).uid;
        settle(&mut p);
        assert!(
            p.game.runner.scored.iter().any(|card| card.uid == prize),
            "{site} {identity}"
        );
        if identity == seidr {
            assert_eq!(p.game.corp.deck[0].uid, ipo);
        }
    }
}

#[test]
fn positional_breach_keeps_multiple_accesses_and_skips_a_known_miss() {
    for (extra, known, expected) in [
        (false, vec!["hedge_fund", "offworld_office"], Some(2)),
        (true, vec!["hedge_fund", "offworld_office"], None),
        (false, vec!["offworld_office"], None),
        (false, vec![], None),
    ] {
        let mut rig = vec!["top_hat"];
        if extra {
            rig.push("r_d_interface");
        }
        let mut p = super::historical_damage::listed_position(
            json!({"clicks":4,"rig":rig,"runner":{"credits":6},
                "corp":{"deck":[known.first().copied().unwrap_or("hedge_fund"),"offworld_office","ipo"]}}),
            &[("offworld_office", 1), ("hedge_fund", 1), ("ipo", 1)],
        );
        register(&mut p, "rd");
        for _ in 0..24 {
            if p.observe().offers.iter().any(|a| a.amount == Some(2)) {
                break;
            }
            p.pass();
        }
        let v = p.observe();
        assert!(v.offers.iter().any(|a| a.amount == Some(2)));
        p.memory = p.memory.observed(&v);
        p.memory.knowledge.remember_public(&known, &[]);
        let pick = p.step();
        assert_eq!(pick.amount, expected);
        assert!(pick.amount.is_some() || pick.answer == Some(false));
        if expected.is_some() {
            settle(&mut p);
            assert_eq!(p.game.runner.points, 2);
            assert_eq!(p.memory.runs.fresh_rd(), None);
            assert_eq!(p.memory.known_rd(), &[Some(id("hedge_fund").unwrap())]);
        }
    }
}

#[test]
fn blind_position_needs_evidence_of_a_return_and_survives_a_checkpoint() {
    let mut p = face_eli(
        "rd",
        "seidr_laboratories_destiny_defined",
        &[],
        &["top_hat"],
    );
    let mut before = p.observe();
    // Conceal the discard. The policy only sees the public pile sizes.
    before.corp.discard[0].id = None;
    let prior = p.memory.observed(&before);
    for _ in 0..32 {
        if p.observe().offers.iter().any(|a| a.amount == Some(2)) {
            break;
        }
        if p.game.side == Runner {
            p.step();
        } else if p
            .game
            .actions()
            .iter()
            .any(|a| matches!(a, Action::Select(_)))
        {
            p.choose(|a| a.kind == "select");
        } else {
            p.pass();
        }
    }
    let mut v = p.observe();
    assert_eq!(v.corp.deck, before.corp.deck + 1);
    assert!(v.runner.passage.lost_click_in_run);
    let picked = |v: &Observation| {
        let m = prior.observed(v);
        let m = serde_json::from_value(serde_json::to_value(m).unwrap()).unwrap();
        let pick = crate::decide(v, &m, p.context()).unwrap();
        v.offers[pick.index].amount
    };
    assert_eq!(picked(&v), Some(2));
    v.corp_shuffles += 1;
    assert_eq!(picked(&v), None, "a shuffle invalidates the return");
    v.corp_shuffles -= 1;
    v.corp.deck = before.corp.deck;
    v.corp.discard = before.corp.discard;
    assert_eq!(picked(&v), None, "paying a click alone is not a return");
}

#[test]
fn hard_clicks_through_eli_for_success_income_even_when_hq_is_empty() {
    let mut p = face_eli(
        "hq",
        "seidr_laboratories_destiny_defined",
        &[],
        &["security_testing", "desperado"],
    );
    let before = p.game.runner.credits;
    settle(&mut p);
    assert_eq!(p.game.runner.credits, before + 3);
}

#[test]
fn only_a_fully_known_miss_can_stand_in_for_empty_hq() {
    for (hand, known, left) in [
        (vec!["gatekeeper"], vec!["gatekeeper"], 3),
        (vec!["gatekeeper"], vec![], 1),
        (vec!["gatekeeper", "offworld_office"], vec!["gatekeeper"], 1),
        (vec!["offworld_office"], vec!["offworld_office"], 1),
    ] {
        let mut p = face_eli("hq", "seidr_laboratories_destiny_defined", &hand, &[]);
        p.opponent.insert(id("gatekeeper").unwrap(), 1);
        p.memory = p.memory.observed(&p.observe());
        p.memory.knowledge.remember_public(&[], &known);
        settle(&mut p);
        assert_eq!(p.game.runner.clicks, left, "{hand:?} {known:?}");
    }
}

#[test]
fn a_covered_run_can_only_set_up_a_sweep_with_clicks_left_for_the_event() {
    for (clicks, funded) in [(5, false), (6, true)] {
        let mut p = super::historical_damage::listed_position(
            json!({
                "clicks":clicks, "runner":{"credits":6,"hand":["apocalypse"]},
                "corp":{"identity":"seidr_laboratories_destiny_defined",
                    "discard":[{"id":"ipo","faceup":true}],"deck":["project_vitruvius"]},
                "servers":[{"id":"rd","ice":[{"id":"eli_1_0","rezzed":true}]},
                    {"id":"remote1","ice":["wall_of_static","wall_of_static"]}]
            }),
            &[
                ("project_vitruvius", 3),
                ("hedge_fund", 8),
                ("ipo", 1),
                ("eli_1_0", 1),
                ("wall_of_static", 2),
            ],
        );
        let value = route_value(&p, "rd");
        assert_eq!(value > 0, funded, "{clicks} {value}");
        register(&mut p, "rd");
        settle(&mut p);
        assert_eq!(p.game.runner.clicks, clicks - if funded { 3 } else { 1 });
    }
}
