use super::*;

// tests/ai/runnerScouting.test.ts
fn observed(p: &mut Pilot, operation: &str) {
    let mut earlier = p.observe();
    earlier.corp.visible_hand.push(Seen {
        id: id(operation).ok(),
        uid: "observed".into(),
        ..Default::default()
    });
    p.memory.knowledge.observe(&earlier, p.level, false);
    let now = p.observe();
    p.memory.knowledge.observe(&now, p.level, false);
}

#[test]
fn a_seen_resource_threat_does_not_prevent_a_deep_dive_steal() {
    let mut p = access_position(json!({
        "clicks":1,
        "corp":{"identity":"nbn_reality_plus","deck":["orbital_superiority","palisade"]},
        "runner":{"tags":1,"hand":["vrcation","echelon","deep_dive"]}
    }));
    p.game.this_turn.successful = ["rd", "hq", "archives"].map(String::from).into();
    let agenda = p
        .game
        .corp
        .deck
        .iter()
        .find(|c| c.id.name() == "orbital_superiority")
        .unwrap()
        .uid;
    observed(&mut p, "retribution");
    p.choose(|a| a.id == id("deep_dive").ok() && a.kind == "play");
    settle(&mut p);
    assert!(p.game.runner.scored.iter().any(|c| c.uid == agenda));
}

#[test]
fn memory_prices_a_single_hit_with_the_operation_tag_cap() {
    for (name, tags, expected) in [
        ("retribution", 3, 0),
        ("hypoxia", 3, 1),
        ("mindscaping", 1, 1),
        ("mindscaping", 5, 3),
        ("end_of_the_line", 0, 0),
        ("end_of_the_line", 2, 4),
    ] {
        let mut p = access_position(json!({"corp":{"identity":"nbn_reality_plus"}}));
        observed(&mut p, name);
        let v = p.observe();
        assert_eq!(
            Seat::new(&v, &p.memory, p.context()).tag_damage(tags),
            expected,
            "{name} {tags}"
        );
    }
}

#[test]
fn the_last_income_click_takes_a_tag_only_with_cover_for_the_observed_hit() {
    for (size, mode) in [(3, "remove-tag"), (4, "take-tag")] {
        let mut p = access_position(json!({
            "clicks":1,"corp":{"credits":8,"hand":["end_of_the_line"]},
            "runner":{"credits":3,"hand":vec!["sure_gamble";size]},
            "rig":["friend_of_a_friend"]
        }));
        observed(&mut p, "end_of_the_line");
        let selected = p.step();
        assert_eq!(
            selected.ability_mode,
            Some(mode),
            "{:?} {:?}",
            selected.kind,
            selected.id
        );
        settle(&mut p);
        assert_eq!(p.game.runner.credits, if size == 3 { 8 } else { 12 });
    }
}

#[test]
fn one_click_clears_the_only_tag_or_draws_to_survive_the_remaining_one() {
    let mut p = access_position(json!({
        "clicks":1,"corp":{"identity":"nbn_reality_plus"},
        "runner":{"credits":0,"tags":1,"hand":vec!["sure_gamble";3]},
        "rig":["friend_of_a_friend"]
    }));
    observed(&mut p, "end_of_the_line");
    assert_eq!(p.pick().ability_mode, Some("remove-tag"));
    p.game.runner.tags = 2;
    assert_eq!(p.pick().kind, "draw");
}

#[test]
fn end_of_turn_upkeep_trashes_the_companion_instead_of_taking_a_tag() {
    for (level, tags, threat) in [
        (ARCHITECT, 0, Some(("end_of_the_line", 1))),
        (ARCHITECT, 1, Some(("end_of_the_line", 2))),
        (ARCHITECT, 0, Some(("hedge_fund", 3))),
        (APPRENTICE, 0, None),
        (1, 0, None),
        (ARCHITECT, 0, None),
    ] {
        let mut p = access_position(json!({
            "runner":{"tags":tags,"hand":vec!["sure_gamble";if tags==0{3}else{5}]},
            "rig":[{"id":"trickster_taka","counters":{"credit":3}}]
        }));
        p.level = level;
        if let Some((name, n)) = threat {
            p.opponent = List::from([(id(name).unwrap(), n)]);
        }
        p.game.runner.clicks = 0;
        let taka = p.game.rig[0].uid;
        p.apply(Action::EndTurn);
        settle(&mut p);
        assert!(
            p.game.runner.discard.iter().any(|c| c.uid == taka),
            "{level} {tags} {threat:?}"
        );
        assert_eq!(p.game.runner.tags, tags);
    }
}

#[test]
fn the_last_tag_does_not_pay_for_a_connection_with_the_fourth_card() {
    for size in [4, 5] {
        let mut hand = vec!["sure_gamble"; size - 1];
        hand.push("eru_ayase_pessoa");
        let mut p = access_position(json!({
            "clicks":1, "corp":{"credits":8,"hand":["end_of_the_line"]},
            "runner":{"identity":"sebastiao_souza_pessoa_activist_organizer",
                     "credits":3,"hand":hand},
            "rig":["friend_of_a_friend"]
        }));
        p.opponent = List::from([(id("end_of_the_line").unwrap(), 1)]);
        p.choose(|a| a.ability_mode == Some("take-tag"));
        settle(&mut p);
        assert_eq!(p.game.runner.tags, 1);
        assert_eq!(p.game.runner.hand.len(), 4);
        assert_eq!(
            p.game
                .rig
                .iter()
                .any(|p| p.id == id("eru_ayase_pessoa").unwrap()),
            size == 5
        );
    }
}
