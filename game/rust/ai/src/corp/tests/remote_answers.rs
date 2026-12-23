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
