use super::*;
use trace7_live::manual::CURRENT_CARD_POOL;

fn table() -> Value {
    let decks: Value =
        serde_json::from_str(include_str!("../../../../../../../data/decks.json")).unwrap();
    json!({
        "id":"transfer","seed":"recorded deal","title":"Skirmish","at":12,
        "revision":0,"head":0,"branch":0,"level":2,"shares":[],"votes":[],
        "seats":{
            "corp":{"owner":"AI","name":"Architect","ready":true,"deck":decks["built"]},
            "runner":{"owner":"player","account":true,"name":"Player","ready":true,"deck":decks["docklands"]}
        }
    })
}

fn solo(row: &Value) -> Match {
    decode(row, "transfer", ["AI", "player"], 20).unwrap()
}

#[test]
fn a_bad_catalog_pin_cannot_fall_back_to_the_first_deal() {
    let mut row = table();
    assert_eq!(published_pool(row.get("cardPoolVersion")), Ok(None));
    for pin in [1, CURRENT_CARD_POOL] {
        row["cardPoolVersion"] = pin.into();
        let m = solo(&row);
        assert_eq!(
            published_pool(m.settings.get("cardPoolVersion")),
            Ok(Some(pin))
        );
    }
    for pin in [
        Value::Null,
        json!("1"),
        json!(0),
        json!(CURRENT_CARD_POOL + 1),
        json!(257),
    ] {
        row["cardPoolVersion"] = pin;
        assert!(decode(&row, "transfer", ["AI", "player"], 20).is_err());
    }
}

#[test]
fn frozen_deal_keeps_entropy_and_pins_but_drops_stale_intents() {
    let mut row = table();
    row["memory"] = json!({"private":"bot observation"});
    row["nextAction"] = json!({"quote":"retired action"});
    row["pendingTiming"] = json!({"side":"runner","settings":{"prepared":"old quoted action"}});
    row["opponentSteps"] = true.into();
    row["opponentMove"] = json!({"from":2,"at":6});
    row["head"] = 4.into();
    row["revision"] = 6.into();
    let mut m = solo(&row);
    let restored = open(&m, 1).unwrap();
    let list = serde_json::to_vec(&SIDES.map(|s| &row["seats"][s.name()]["deck"])).unwrap();
    let direct = ManualMatch::from_decks(&m.seed, &list).unwrap();
    let inventory = |game: &ManualMatch, side| {
        let p = game.trusted_game().player(side);
        p.hand
            .iter()
            .chain(&p.deck)
            .map(|c| (c.id, c.handle))
            .collect::<Vec<_>>()
    };
    for side in SIDES {
        assert_eq!(inventory(&restored, side), inventory(&direct, side));
    }
    validate_head(&mut m, &restored).unwrap();
    assert_eq!(m.option("cardPoolVersion"), 1);
    assert!(m.option("memory").is_null());
    assert!(m.next_action.is_none() && m.pending_timing.is_none());
    m.bump().unwrap();
    assert_eq!(m.paused_from(), Some(2));
    assert_eq!(m.player("player", true).unwrap(), Side::Runner);
    assert!(m.player("player", false).is_err());
    assert!(m.player("AI", false).is_err());
    row["seats"]["runner"]["account"] = false.into();
    row["guestExpiresAt"] = 22.into();
    let guest = solo(&row);
    assert_eq!(guest.player("player", false).unwrap(), Side::Runner);
    assert!(decode(&row, "transfer", ["AI", "player"], 22).is_err());
    assert!(decode(&row, "transfer", ["player", "AI"], 20).is_err());
    row["seats"]["runner"]
        .as_object_mut()
        .unwrap()
        .remove("account");
    assert!(decode(&row, "transfer", ["AI", "player"], 20).is_err());
}

#[test]
fn rewind_proposals_and_undo_rights_follow_real_parents_across_forks() {
    let mut row = table();
    row["seats"]["corp"]["account"] = true.into();
    row["seats"]["corp"]["owner"] = "other".into();
    row["room"] = "private".into();
    row.as_object_mut().unwrap().remove("level");
    row["head"] = 7.into();
    row["revision"] = 8.into();
    row["branch"] = 1.into();
    row["freeRewind"] = json!({"by":"corp","to":3});
    row["rewind"] = json!({"by":"runner","to":2,"count":2,"proposal":"stale","point":{"rev":2}});
    let mut m = decode(&row, "transfer", ["other", "player"], 20).unwrap();
    ancestry(&mut m, &[0, 1, 2, 6, 7]).unwrap();
    let vote = m.rewind.as_ref().unwrap();
    assert_eq!(vote.first, 6);
    assert_ne!(vote.proposal, "stale");
    assert!(m.free_rewind.is_none());
    let game = open(&m, CURRENT_CARD_POOL).unwrap();
    assert_eq!(
        game.trusted_game().pool_scope().unwrap().format(),
        Some("system_gateway")
    );
    assert!(ancestry(&mut m, &[0, 1, 6, 7]).is_err());
}

#[test]
fn early_rooms_preserve_the_need_for_explicit_replay_consent() {
    let mut row = table();
    row["room"] = "private".into();
    row["seats"]["corp"]["owner"] = "other".into();
    row["legacyExplicitReplay"] = json!(["runner"]);
    row.as_object_mut().unwrap().remove("level");
    let m = decode(&row, "transfer", ["other", "player"], 20).unwrap();
    assert!(m.seats[Side::Corp].account);
    assert_eq!(m.option("legacyExplicitReplay"), &json!(["corp"]));
    for invalid in [json!(false), Value::Null, json!("yes")] {
        row["seats"]["corp"]["account"] = invalid;
        assert!(decode(&row, "transfer", ["other", "player"], 20).is_err());
    }
}

#[test]
fn frozen_placement_and_full_game_story_milestones_have_separate_rules() {
    let mut row = table();
    row["setup"] = json!({"runner":{"credits":11},"corp":{"credits":7}});
    let game = open(&solo(&row), CURRENT_CARD_POOL).unwrap();
    let state = game.trusted_game();
    assert_eq!((state.runner.credits, state.corp.credits), (11, 7));
    assert!(state.mission_view().is_none());
    row["mission"] = "theft".into();
    row["chapter"] = 1.into();
    row["fullGame"] = true.into();
    let game = open(&solo(&row), CURRENT_CARD_POOL).unwrap();
    let state = game.trusted_game();
    assert_eq!((state.runner.credits, state.corp.credits), (5, 5));
    assert!(state.mission_view().is_none());
}

#[test]
fn repeated_lesson_steps_follow_revision_ids_during_rewind() {
    let decks: Value =
        serde_json::from_str(include_str!("../../../../../../../data/decks.json")).unwrap();
    let mut row = table();
    row["seats"]["corp"]["deck"] = decks["boosted-corp"].clone();
    row["seats"]["runner"]["deck"] = decks["boosted-runner"].clone();
    row["head"] = 10.into();
    row["revision"] = 10.into();
    row["seed"] = "theft-27".into();
    row["runId"] = "lessons".into();
    row["mission"] = "theft".into();
    row["lesson"] = "firstRun".into();
    row["lessonPos"] = 3.into();
    row["lessonRepeats"] = json!([5]);
    let mut m = solo(&row);
    ancestry(&mut m, &[0, 1, 5, 8, 10]).unwrap();
    assert_eq!(m.option("lessonSteps"), &json!([1, 8, 10]));
    assert!(m.option("lessonScript").is_string());
    assert!(
        open(&m, CURRENT_CARD_POOL)
            .unwrap()
            .trusted_game()
            .mission_view()
            .is_some()
    );
    m.rewind_guide(5);
    assert_eq!(m.option("lessonSteps"), &json!([1]));
    row["seed"] = "an obsolete lesson".into();
    let mut old = solo(&row);
    ancestry(&mut old, &[0, 1, 5, 8, 10]).unwrap();
    assert_eq!(old.option("unguided"), true);
    assert!(old.option("lessonScript").is_null());
}

#[test]
fn puzzle_uses_the_played_pool_and_the_frozen_position_inventory() {
    let mut definition = puzzles::sample_position(Side::Runner);
    definition["solutionPool"] = 1.into();
    let decks = trace7_live::manual::puzzle::decks(&definition).unwrap();
    let mut row = table();
    for side in SIDES {
        row["seats"][side.name()]["deck"] = decks[side.name()].clone();
    }
    row["seed"] = "puzzle/draft-fixture".into();
    row["puzzle"] = definition["id"].clone();
    let mut m = solo(&row);
    m.settings.insert("puzzleDefinition".into(), definition);
    let game = open(&m, CURRENT_CARD_POOL).unwrap();
    assert_eq!(game.trusted_game().pool_version, CURRENT_CARD_POOL);
    assert_eq!(m.option("puzzleDefinition")["solutionPool"], 1);
    assert!(game.trusted_game().objective.is_some());
    m.seats[Side::Corp].deck.cards.as_mut().unwrap().clear();
    assert!(open(&m, CURRENT_CARD_POOL).is_err());
}

#[test]
fn a_stored_runner_script_keeps_the_anonymous_inward_ice_slot() {
    let mut row = table();
    row["puzzle"] = "private-demo".into();
    let movement = json!({"actor":"runner","kind":"approach","server":"rd",
        "ice":{"server":"rd","zone":"ice","position":1}});
    let at = json!({"active":"runner","turn":1,"phase":"movement","server":"rd","occurrence":1});
    row["puzzlePlan"] =
        json!({"tieBreak":0,"scripts":[{"replies":[],"decisions":[{"at":at,"move":movement}]}]});
    row["seats"]["corp"]["owner"] = "player".into();
    row["seats"]["corp"]["account"] = true.into();
    row["seats"]["runner"]["owner"] = "AI".into();
    row["seats"]["runner"]["account"] = false.into();
    let mut m = decode(&row, "transfer", ["player", "AI"], 20).unwrap();
    m.settings
        .insert("puzzleDefinition".into(), json!({"side":"corp"}));
    let imported = Puzzle::new(&m, &row).unwrap().finish().unwrap();
    let saved = json!(imported);
    assert_eq!(saved["scripts"][0]["decisions"][0]["move"], movement);
}

#[test]
fn puzzle_replies_follow_the_selected_line_across_forks_and_restarts() {
    let mut row = table();
    row["puzzle"] = "incubation".into();
    let reply = json!({"turn":1,"clicks":3,"move":{"kind":"purge","actor":"corp"}});
    row["puzzlePlan"] = json!({"scripts":[{"replies":[reply]}, {"replies":[reply]}],"tieBreak":1});
    let mut m = solo(&row);
    m.settings
        .insert("puzzleDefinition".into(), json!({"side":"runner"}));
    let mut puzzle = Puzzle::new(&m, &row).unwrap();
    puzzle.observe(0, &Value::Null).unwrap();
    let memory = json!({"puzzle":{"line":1,"next":1}});
    puzzle.observe(3, &memory).unwrap();
    puzzle.observe(6, &memory).unwrap();
    m.puzzle_plan = puzzle.finish();
    let restored = json!(m);
    assert_eq!(
        restored["puzzlePlan"]["history"],
        json!([{"revision":3,"line":1,"next":1}])
    );
    assert!(m.option("puzzlePlan").is_null());
    m.puzzle_branch(1, false).unwrap();
    assert_eq!(json!(m)["puzzlePlan"]["history"], json!([]));
    assert_eq!(json!(m)["puzzlePlan"]["tieBreak"], 1);
    m.puzzle_branch(0, true).unwrap();
    assert_eq!(json!(m)["puzzlePlan"]["tieBreak"], 0);
}

fn heist_table(security: u8) -> Value {
    let key = "deal key";
    let request = json!({"edition":23,"job":"warehouse","attempt":1,"security":security,"signature":"docklands_pass"});
    let attempt = crate::native::account::heist::entry(&request, None, key).unwrap();
    let deal = attempt.briefing().deal(key).unwrap();
    let mut h =
        json!({"security":security,"edition":23,"intel":[],"caches":0,"rule":"surveillance"});
    for fields in [
        json!(attempt.route),
        json!(attempt.opponent),
        json!(attempt.loadout),
    ] {
        h.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
    }
    let mut row = table();
    row["seats"]["corp"]["deck"] = json!(deal.corp);
    row["seats"]["runner"]["deck"] = json!(deal.runner);
    row["heistSeed"] = key.into();
    row["setup"] = json!(deal.setup);
    row["heist"] = h;
    row
}

#[test]
fn heist_uses_the_private_package_and_keeps_the_independent_game_seed() {
    let mut row = heist_table(3);
    let mut m = solo(&row);
    let game = open(&m, CURRENT_CARD_POOL).unwrap();
    validate_head(&mut m, &game).unwrap();
    assert!(m.option("heist").is_null());
    assert!(m.option("setup").is_null());
    assert!(m.option("importedDeal").is_null());
    assert_eq!(m.seed, "recorded deal");
    assert_eq!(
        game.trusted_game()
            .heist
            .as_ref()
            .unwrap()
            .attempt()
            .security,
        3
    );
    let mut swapped = row.clone();
    swapped["setup"]["heistIntel"]["profile"]["plan"] = "unknown".into();
    assert!(open(&solo(&swapped), CURRENT_CARD_POOL).is_err());
    row["seats"]["corp"]["deck"]["cards"] = json!({});
    assert!(open(&solo(&row), CURRENT_CARD_POOL).is_err());
}

#[test]
fn heist_keeps_a_scouted_empty_central_distinct_from_an_unscouted_one() {
    use trace7_heist::setup::Central;
    let mut row = heist_table(1);
    row["setup"]["heistIntel"]["known"] = json!(["hq"]);
    row["heist"]["scouts"] = json!({"hq":null});
    for stripped in [false, true] {
        if stripped {
            row["setup"]["heistIntel"]["guards"] = json!({});
            row["heist"]["scouts"] = json!({});
        }
        let game = open(&solo(&row), CURRENT_CARD_POOL).unwrap();
        let attempt = game.trusted_game().heist.as_ref().unwrap().attempt();
        assert_eq!(attempt.scouts.get(&Central::Hq), Some(&None));
        assert_eq!(attempt.scouts.get(&Central::Rd), None);
    }
    row["setup"]["heistIntel"]["guards"]["hq"] = "palisade".into();
    assert!(open(&solo(&row), CURRENT_CARD_POOL).is_err());
}
