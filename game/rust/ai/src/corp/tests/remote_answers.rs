//! remoteAnswers compares the Corp's seat-limited forecast with both
//! players making their own legal decisions during a run on that server.
use super::office::Office;
use crate::Seat;
use trace7_rules::{Action, Side::Runner};

fn check_stop(mut t: Office, expected: bool) {
    let agenda = t.put("offworld_office", "remote1");
    for _ in 0..4 {
        t.add("sure_gamble");
    }
    t.game.runner.credits = 5;
    t.game.corp.credits = 10;
    let v = t.observe();
    let level = t.level;
    t.memory.knowledge.observe(&v, level, true);
    let seat = Seat::new(&v, &t.memory, t.context());
    let stop = seat
        .coverage_after(seat.server("remote1"), v.corp.credits, None)
        .stop;
    t.game.active = Runner;
    t.game.side = Runner;
    t.apply(Action::Run("remote1".into()));
    t.ai_both_until(72, |t| t.game.run.is_none());
    assert_eq!(
        t.game.runner.scored.iter().any(|p| p.uid == agenda),
        !expected
    );
    assert_eq!(stop, expected);
}

fn fixture(tool: &str) -> Office {
    let mut t = Office::listed(&[("sure_gamble", 12), (tool, 1)]);
    t.rig(tool);
    // Matches the installation effect in the source fixture.
    if tool == "malandragem" {
        t.game.rig[0].power = 2;
    }
    t
}

#[test]
fn one_crew_clears_one_stop_next_to_an_upgrade_or_a_toll() {
    for inner in ["the_holo_man", "tithe", "flyswatter"] {
        let mut t = fixture("arruaceiras_crew");
        t.put(inner, "new");
        t.put("flyswatter", "remote1");
        check_stop(t, inner == "flyswatter");
    }
}

#[test]
fn fetch_botulus_after_the_only_palisade_rezzes() {
    let mut t = fixture("self_modifying_code");
    t.opponent.insert(trace7_rules::id("botulus").unwrap(), 1);
    t.put("palisade", "new");
    t.top("botulus");
    check_stop(t, false);
}

#[test]
fn a_searched_program_enters_with_charges_but_still_needs_a_legal_target() {
    for (wall, stop) in [("wall_of_thorns", false), ("wall_of_static", true)] {
        let mut t = fixture("self_modifying_code");
        t.opponent.insert(trace7_rules::id("d4v1d").unwrap(), 1);
        t.put(wall, "new");
        t.top("d4v1d");
        check_stop(t, stop);
    }
}

#[test]
fn bypassing_a_remote_palisade_unlike_ping_requires_threat_four() {
    for (ice, late) in [("ping", false), ("palisade", false), ("palisade", true)] {
        let mut t = fixture("malandragem");
        if late {
            for _ in 0..2 {
                let scored = t.copy("offworld_office");
                t.game.corp.scored.push(scored);
            }
            t.game.corp.points = 4;
        }
        t.put(ice, "new");
        check_stop(t, ice == "palisade" && !late);
    }
}

#[test]
fn only_a_fresh_rez_purges_audreys_virus_counters_before_encounter() {
    for live in [true, false] {
        let mut t = fixture("audrey_v2");
        t.game.rig[0].virus = 2;
        if live {
            t.live("flyswatter", "new");
        } else {
            t.put("flyswatter", "new");
        }
        check_stop(t, !live);
    }
}

#[test]
fn a_second_payable_stop_covers_a_score_against_one_consumable_remover() {
    for crews in [1, 2] {
        let mut t = fixture("arruaceiras_crew");
        if crews == 2 {
            t.rig("arruaceiras_crew");
        }
        t.game.corp.credits = 8;
        t.game.runner.credits = 5;
        t.put("ping", "new");
        t.add("ping");
        t.add("oracle_thinktank");
        t.add("petty_cash");
        t.add("nihilo_agent");
        let v = t.observe();
        let seat = Seat::new(&v, &t.memory, t.context());
        let site = seat.server("remote1");
        let offer = v
            .offers
            .iter()
            .find(|a| {
                a.server.as_deref() == Some("remote1") && a.id == trace7_rules::id("ping").ok()
            })
            .unwrap();
        let priority = seat.ice_install(offer, offer.id.unwrap().card(), site);
        assert_eq!(priority >= 10., crews == 1, "{priority}");
    }
}

#[test]
fn one_spare_card_funds_either_remaining_discard_to_stop_row() {
    for spare in [false, true] {
        let mut t = Office::standard();
        t.game.corp.credits = 15;
        for _ in 0..4 {
            t.add("sure_gamble");
        }
        t.add("boto");
        t.add("offworld_office");
        if spare {
            t.add("hedge_fund");
        }
        let v = t.observe();
        let seat = Seat::new(&v, &t.memory, t.context());
        let outer = v
            .hand
            .iter()
            .find(|p| p.id == trace7_rules::id("boto").ok())
            .unwrap();
        let guard = seat.coverage_after(seat.server("new"), 15, Some(outer));
        assert_eq!(guard.stop, spare);

        // The other seat sees a ready guard and only the count in HQ.
        t.game.corp.hand.clear();
        t.live("boto", "rd");
        if spare {
            t.add("offworld_office");
        }
        t.game.active = Runner;
        t.game.side = Runner;
        let v = t.observe();
        let seat = Seat::new(&v, &t.memory, t.context());
        let projected = seat
            .project_hq_stop(&seat.server("rd").ice[0], None)
            .unwrap();
        let stops = projected
            .subs
            .iter()
            .filter(|r| r.effect.end == Some("run"))
            .count();
        assert_eq!(stops, if spare { 2 } else { 0 });
    }
}

#[test]
fn a_strength_sacrifice_enables_a_paid_removal_before_and_after_rez() {
    for active in [false, true] {
        let mut t = fixture("arruaceiras_crew");
        if active {
            t.live("scatter_field", "new");
        } else {
            t.put("scatter_field", "new");
        }
        t.game.corp.credits = 10;
        t.game.runner.credits = 5;
        let quote = |t: &Office| {
            let v = t.observe();
            let seat = Seat::new(&v, &t.memory, t.context());
            seat.coverage_after(seat.server("remote1"), v.corp.credits, None)
        };
        assert!(quote(&t).stop, "active {active}");
        t.rig("devil_charm");
        let wall = quote(&t);
        assert!(!wall.stop, "active {active}");
        assert_eq!(wall.toll, 2, "active {active}");
    }
}

#[test]
fn two_strong_layers_require_two_physical_sacrifices() {
    for active in [false, true] {
        let mut t = fixture("arruaceiras_crew");
        t.rig("arruaceiras_crew");
        t.rig("devil_charm");
        for name in ["new", "remote1"] {
            if active {
                t.live("wall_of_thorns", name);
            } else {
                t.put("wall_of_thorns", name);
            }
        }
        t.game.corp.credits = 20;
        t.game.runner.credits = 5;
        let v = t.observe();
        let seat = Seat::new(&v, &t.memory, t.context());
        assert!(
            seat.coverage_after(seat.server("remote1"), v.corp.credits, None)
                .stop
        );
    }
}
