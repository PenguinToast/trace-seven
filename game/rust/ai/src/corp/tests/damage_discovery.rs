//! Search and execution are distinct checks. A forecast is launched
//! from seat-visible offers, then a real turn settles each new question.
use super::office::Office;
use crate::{Seat, tactics::discovery::Play};
use trace7_rules::{Side::Corp, id};

fn setup(grip: usize, hand: &[&str]) -> Office {
    let mut t = Office::new();
    t.game.corp.clicks = 3;
    t.game.runner.tags = 1;
    for _ in 0..grip {
        t.add("sure_gamble");
    }
    for p in hand {
        t.add(p);
    }
    t
}

fn forecast(t: &Office) -> Option<Vec<Play>> {
    let v = t.observe();
    Seat::new(&v, &t.memory, t.context())
        .damage_discovery()
        .map(|f| f.sequence)
}
fn op(print: &str) -> Play {
    Play::Operation(id(print).unwrap())
}
fn before(line: &[Play], a: Play, b: Play) {
    let at = |p| {
        line.iter()
            .position(|x| *x == p)
            .unwrap_or_else(|| panic!("Missing {p:?} in {line:?}"))
    };
    assert!(at(a) < at(b), "{line:?}");
}
fn win(t: &mut Office) {
    t.turn(3);
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn a_hosted_tag_scales_damage_after_the_only_counter_is_spent() {
    let mut t = setup(5, &["high_profile_target", "end_of_the_line"]);
    t.informant();
    assert_eq!(
        forecast(&t).unwrap(),
        [op("end_of_the_line"), op("high_profile_target")]
    );
    win(&mut t);
    assert_eq!(t.game.runner.tags, 0);

    let mut t = setup(3, &["end_of_the_line"]);
    t.game.runner.tags = 0;
    t.informant();
    assert!(forecast(&t).is_none());
    assert!(!t.observe().offers.iter().any(|a| a.kind == "play"));
    t.add("big_brother");
    assert_eq!(
        forecast(&t).unwrap(),
        [op("big_brother"), op("end_of_the_line")]
    );
    win(&mut t);
}

#[test]
fn considered_tagged_enables_hypoxia_but_provides_no_damage_multiplier() {
    let mut t = setup(0, &["mindscaping"]);
    t.game.runner.tags = 0;
    t.rig("paparazzi");
    let r = t.observe().runner;
    assert!(r.tagged());
    assert_eq!(r.effective_tags(), 0);
    assert!(forecast(&t).is_none());
    t.add("hypoxia");
    assert_eq!(forecast(&t).unwrap(), [op("hypoxia")]);
    win(&mut t);
}

#[test]
fn grow_tags_before_the_multiplier_and_use_an_emp_only_after_a_run() {
    let mut t = setup(6, &["high_profile_target", "big_brother", "neural_emp"]);
    assert!(forecast(&t).is_none());
    t.game.ran_last_turn = true;
    let line = forecast(&t).unwrap();
    before(&line, op("big_brother"), op("high_profile_target"));
    assert!(line.contains(&op("neural_emp")));
    win(&mut t);
}

#[test]
fn pay_for_both_attacks_and_spend_the_tag_only_on_the_last_hit() {
    let mut t = setup(
        7,
        &["end_of_the_line", "scorched_earth", "green_level_clearance"],
    );
    t.game.corp.credits = 4;
    let line = forecast(&t).unwrap();
    assert!(line.contains(&op("green_level_clearance")));
    before(&line, op("scorched_earth"), op("end_of_the_line"));
    win(&mut t);
}

#[test]
fn a_stored_ice_tag_unlocks_a_double_and_one_more_hit() {
    let mut t = setup(8, &["traffic_accident", "boom"]);
    let raven = t.live("data_raven", "new");
    t.game.piece_mut(raven).unwrap().power = 1;
    win(&mut t);
}

#[test]
fn each_attack_spends_a_copy_and_the_armor_pool_is_shared() {
    let mut t = setup(3, &["scorched_earth"]);
    let armor = t.rig("plascrete_carapace");
    t.game.piece_mut(armor).unwrap().power = 4;
    assert!(forecast(&t).is_none());
    t.add("end_of_the_line");
    assert_eq!(
        forecast(&t).unwrap(),
        [op("scorched_earth"), op("end_of_the_line")]
    );
    t.add("sure_gamble");
    assert!(forecast(&t).is_none());
}

#[test]
fn score_for_damage_before_spending_the_tag_on_the_final_hit() {
    let mut t = setup(7, &["end_of_the_line"]);
    let uid = t.put("orbital_superiority", "new");
    let p = t.game.piece_mut(uid).unwrap();
    p.advancement = p.id.card().advancement.unwrap() - 1;
    assert_eq!(
        forecast(&t).unwrap(),
        [
            Play::Advance,
            Play::Score(id("orbital_superiority").unwrap()),
            op("end_of_the_line")
        ]
    );
    win(&mut t);
}

#[test]
fn buy_the_extra_click_to_install_and_score_before_temporary_tags_expire() {
    let mut t = setup(3, &["high_profile_target", "biotic_labor", "breaking_news"]);
    t.game.runner.tags = 0;
    t.game.corp.credits = 7;
    assert!(forecast(&t).is_none());
    t.game.corp.credits += 1;
    let line = forecast(&t).unwrap();
    assert!(line.contains(&op("biotic_labor")));
    let agenda = id("breaking_news").unwrap();
    assert!(line.contains(&Play::Install(agenda)));
    before(&line, Play::Score(agenda), op("high_profile_target"));
    win(&mut t);
}

#[test]
fn a_single_paid_trace_and_two_meat_hits_can_only_overcome_partial_armor() {
    let mut t = setup(5, &["sea_source", "scorched_earth", "scorched_earth"]);
    t.identity("weyland_consortium_building_a_better_world");
    t.game.runner.tags = 0;
    t.game.ran_last_turn = true;
    t.game.successful_last_turn = true;
    t.game.corp.clicks = 3;
    t.game.corp.credits = 11;
    t.game.runner.credits = 5;
    let armor = t.rig("plascrete_carapace");
    t.game
        .rig
        .iter_mut()
        .find(|p| p.uid == armor)
        .unwrap()
        .power = 4;
    assert_ne!(t.pick().id, id("sea_source").ok());
    t.game
        .rig
        .iter_mut()
        .find(|p| p.uid == armor)
        .unwrap()
        .power = 2;
    for name in ["sea_source", "scorched_earth", "scorched_earth"] {
        let action = t.step();
        assert_eq!(action.id, id(name).ok(), "{action:?}");
        t.ai_both_until(100, |t| {
            t.game.winner.is_some() || t.game.phase == trace7_rules::Phase::Action
        });
    }
    assert_eq!(t.game.winner, Some(Corp));
}
