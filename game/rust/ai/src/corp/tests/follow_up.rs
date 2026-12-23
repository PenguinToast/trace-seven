//! Assess a second scoring line after a breach. Each forecast is made on
//! the Corp's seat observation with an authorized opponent registration.
use super::office::{Office, pool};
use trace7_rules::{
    Side::{Corp, Runner},
    id,
};

fn marked(ice: &str, tool: &str) -> (Office, String) {
    let mut t = Office::listed(&[("boomerang", 1), ("sure_gamble", 8), ("marjanah", 1)]);
    t.game.turn = 8;
    t.game.corp.clicks = 1;
    let target = t.live(ice, "new");
    if ice == "envelopment" {
        t.game.piece_mut(target).unwrap().power = 1;
    }
    let uid = t.rig(tool);
    if tool == "boomerang" {
        t.game.runner_state.marked_ice.push((uid, Some(target)));
    } else {
        let p = t.game.piece_mut(uid).unwrap();
        p.virus = 1;
        p.host = Some(target);
    }
    assert!(t.piece(target).rezzed);
    assert!(t.game.rig.iter().any(|p| p.uid == uid));
    let room = t.site(target);
    t.add("superconducting_hub");
    t.add("send_a_message");
    (t, room)
}

#[test]
fn a_disposable_break_makes_the_second_score_safe_only_with_funding_and_no_repeat_or_hq_win() {
    let (mut t, room) = marked("palisade", "boomerang");
    let offer = |t: &Office| t.pick().server.as_ref() == Some(&room);
    t.game.corp.credits = 4;
    assert!(!offer(&t));
    t.game.corp.credits = 5;
    let choice = t.pick();
    assert_eq!(choice.id, id("superconducting_hub").ok(), "{choice:?}");
    assert!(offer(&t));
    t.game.runner.points = t.game.goal_for(Runner) - 4;
    assert!(!offer(&t));
    t.game.runner.points = 0;
    for _ in 0..3 {
        t.add("sure_gamble");
    }
    t.opponent.insert(id("marjanah").unwrap(), 3);
    assert!(!offer(&t));
    t.opponent.insert(id("marjanah").unwrap(), 1);
    t.rig("marjanah");
    assert!(!offer(&t));
}

#[test]
fn protect_the_higher_prize_when_repeat_tolls_exhaust_the_attack_budget() {
    let mut t = Office::listed(&[("sure_gamble", 8)]);
    t.game.turn = 8;
    let inner = t.live("n_pot", "new");
    let room = t.site(inner);
    let outer = t.live("n_pot", &room);
    assert!(t.piece(inner).rezzed && t.piece(outer).rezzed);
    t.game.corp.points = t.game.goal_for(Corp) - 1;
    t.add("send_a_message");
    t.add("orbital_superiority");
    t.game.runner.credits = 17;
    assert_eq!(t.pick().id, id("orbital_superiority").ok());
    t.game.runner.credits = 36;
    assert_eq!(t.pick().id, id("send_a_message").ok());
}

#[test]
fn expiring_ice_and_renewing_viruses_never_secure_a_second_agenda() {
    for (print, tool) in [("envelopment", "boomerang"), ("palisade", "botulus")] {
        let (mut t, room) = marked(print, tool);
        t.opponent = pool(&[("boomerang", 1), ("botulus", 1), ("sure_gamble", 8)]);
        assert_ne!(t.pick().server.as_ref(), Some(&room), "{print}");
    }
}

#[test]
fn winning_steal_charges_every_layer_the_steal_click_and_each_draw_of_grip() {
    let mut t = Office::listed(&[
        ("audrey_v2", 1),
        ("sure_gamble", 8),
        ("verbal_plasticity", 1),
    ]);
    t.game.turn = 8;
    t.game.runner.points = t.game.goal_for(Runner) - 1;
    let gate = t.live("kessleroid", "new");
    assert!(t.piece(gate).rezzed);
    let room = t.site(gate);
    let tool = t.rig("audrey_v2");
    t.add("melies_city_luxury_line");
    let offer = |t: &Office| t.pick().server.as_ref() == Some(&room);
    assert!(offer(&t));
    t.game.piece_mut(tool).unwrap().virus = 1;
    assert!(!offer(&t));
    let second = t.live("palisade", &room);
    assert!(t.piece(second).rezzed);
    t.game.piece_mut(tool).unwrap().virus = 2;
    assert!(offer(&t));
    t.rig("verbal_plasticity");
    assert!(!offer(&t));
    while t.game.runner.deck.len() > 2 {
        let piece = t.game.runner.deck.remove(0);
        t.game.runner.discard.push(piece);
    }
    assert!(offer(&t));
}
