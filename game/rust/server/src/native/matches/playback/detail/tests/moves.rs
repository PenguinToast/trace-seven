use super::*;
use crate::native::matches::{
    plan::Choice as Resolved,
    playback::{self, Batch, Group},
};
use trace7_live::manual::{
    CorpChoice, Game, RunnerChoice,
    Side::{self, Corp},
};

fn capture(g: &Game, side: Side, action: Action) -> Detail {
    let selected = Resolved::from(0).selected(&action).unwrap();
    Detail::ordinary(g, side, &selected, "choice", &json!({"key":"old caption"})).unwrap()
}

#[test]
fn a_waived_destination_records_zero_while_a_split_waits_for_the_allocation() {
    for split in [false, true] {
        let corp = if split {
            json!({"hand":["reanimation_protocol"],"discard":["ice_wall"],"credits":10})
        } else {
            json!({"hand":["priority_construction","ice_wall"],"credits":1})
        };
        let mut puzzle = json!({
            "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
            "corp":corp,
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
            "servers":[{"id":"remote1","ice":["palisade"]}]
        });
        puzzle["corp"]["identity"] = "the_syndicate_profit_over_principle".into();
        puzzle["corp"]["deck"] = json!(["hedge_fund"]);
        let mut game = ManualMatch::from_puzzle(&puzzle).unwrap();
        game.set_manual_funding([true; 2]);
        let destination = |a: &Action| matches!(a, Action::Install { server: Some(site), .. } if site == "remote1");
        for _ in 0..12 {
            let side = game.trusted_game().side;
            let menu = game.menu(side);
            // A basic install is also available before the operation.
            let index = menu
                .iter()
                .position(|a| matches!(a, Action::Play { .. } | Action::Select(_)));
            if index.is_none() && menu.iter().any(destination) {
                break;
            }
            let index = index
                .or_else(|| menu.iter().position(|a| *a == Action::Continue))
                .unwrap_or_else(|| panic!("missing install in {menu:?}"));
            game.apply(side, game.revision(), index).unwrap();
        }
        for mut m in [game.clone(), restore(&game)] {
            let g = m.trusted_game();
            let index = m.menu(Corp).iter().position(destination).unwrap();
            let action = &m.menu(Corp)[index];
            let ordinary = capture(g, Corp, action.clone()).movement("corp");
            let keep = Choice::planned(&m, Corp, index, Plan::Install(vec![])).unwrap();
            let selected = keep.selected(action).unwrap();
            let detail = Detail::capture(&m, &selected, || unreachable!()).unwrap();
            let grouped = detail.movement("corp");
            let message = playback::messages::english(&detail.message()).unwrap();
            for movement in [&ordinary, &grouped] {
                assert_eq!(movement["server"], "remote1");
                if split {
                    assert!(movement.get("credits").is_none());
                } else {
                    assert_eq!(movement["credits"], 0);
                }
            }
            let before = g.corp.credits;
            keep.apply(&mut m, Corp).unwrap();
            let g = m.trusted_game();
            assert_eq!(g.corp.credits, before);
            if split {
                assert!(!message.contains('₡'));
                assert!(g.install_discount(10, 1).is_some());
            } else {
                assert!(message.ends_with("0₡"));
                assert_eq!(before, 0);
                let row = &g.server("remote1").unwrap().ice;
                assert_eq!(row.len(), 2);
                assert_eq!(row[1].advancement, 3);
            }
        }
    }
}

// playbackMove:11
#[test]
fn a_hosted_corp_install_names_two_authorized_copies_without_a_server_destination() {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"hosted-replay","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","hand":["hostile_takeover"],"deck":["hedge_fund"],"credits":10},
        "runner":{"identity":"the_catalyst_convention_breaker","hand":[],"credits":5},
        "servers":[{"id":"remote1","root":[{"id":"full_immersion_recstudio","rezzed":true}]}]
    })).unwrap();
    for _ in 0..12 {
        let actor = game.trusted_game().side;
        if game
            .menu(actor)
            .iter()
            .any(|a| matches!(a,Action::Install{server:Some(key),..} if key.starts_with("host/")))
        {
            break;
        }
        let i = game
            .menu(actor)
            .iter()
            .position(|a| *a == Action::Continue)
            .unwrap();
        game.apply(actor, game.revision(), i).unwrap();
    }
    let g = game.trusted_game();
    let hand = g.handle(&g.corp.hand[0]);
    let host = g.handle(&g.server("remote1").unwrap().root[0]);
    let a = game
        .menu(Corp)
        .iter()
        .find(|a| matches!(a,Action::Install{server:Some(key),..} if key.starts_with("host/")))
        .unwrap();
    let detail = capture(g, Corp, a.clone());
    let movement = detail.movement("corp");
    assert_eq!(movement["kind"], "install");
    assert_eq!(
        movement["card"],
        json!({"id":"hostile_takeover","uid":hand})
    );
    assert_eq!(
        movement["host"],
        json!({"id":"full_immersion_recstudio","uid":host})
    );
    assert!(movement.get("server").is_none());
    assert_eq!(movement["credits"], 0);
    let (brief, mut steps) = playback::tests::recording("runner");
    steps[1].kind = "install".into();
    steps[1].by = Some(Corp);
    steps[1].detail = Some(Box::new(detail));
    let tape = playback::reply(
        "replay",
        &json!({"formatVersion":3,"perspective":"runner"}),
        &brief,
        steps,
    )
    .unwrap();
    assert_eq!(
        tape["steps"][1]["move"],
        json!({"kind":"private","actor":"corp"})
    );
    assert!(!tape.to_string().contains("hostile_takeover"));
}

// playbackMove:56
#[test]
fn a_queued_two_row_break_and_an_explicit_pump_and_break_identify_the_same_targets_and_price() {
    // The synthetic TS menu paired Cleaver with a non-barrier and supplied
    // a fictional price. Eli is a legal target for its 2-credit pump plus
    // the 1-credit break of two rows.
    let game = encounter("eli_1_0", json!(["cleaver"]), 7);
    let quoted = record(&game, &choice(&game, Some(&[0, 1]), pump)).movement("runner");
    assert_eq!(quoted["kind"], "break");
    assert_eq!(quoted["breaker"]["id"], "cleaver");
    assert_eq!(quoted["ice"]["id"], "eli_1_0");
    assert_eq!(quoted["credits"], 3);
    assert_eq!(quoted["subroutines"], json!([0, 1]));
    let restored = restore(&game);
    let same = record(&restored, &choice(&restored, None, full)).movement("runner");
    assert_eq!(same, quoted);
    for hidden in [
        "question",
        "button",
        "key",
        "prompt",
        "8.4",
        "manualWindows",
    ] {
        assert!(!same.to_string().contains(hidden));
    }
}

// playbackMove:92
#[test]
fn mixed_selections_keep_submission_order_but_replace_a_concealed_target_with_its_location() {
    let board = json!({"servers":[{"id":"hq","ice":[{"uid":"ice-a","seenId":"karuna"}]}]});
    let offers = [
        json!({"kind":"select","key":"7.2","card":"ice-a","pickPurpose":"install"}),
        json!({"kind":"select","key":"7.9","id":"sure_gamble","pickPurpose":"install"}),
    ];
    let pick = Group::from_offers(
        &board,
        offers
            .into_iter()
            .map(|o| (o, Some(trace7_live::manual::view::PickPurpose::Trash))),
        Batch::Select,
    )
    .unwrap();
    let wire = pick.movement("runner");
    assert_eq!(wire["kind"], "select");
    assert_eq!(wire["purpose"], "trash");
    assert_eq!(
        wire["targets"],
        json!([{"server":"hq","zone":"ice","position":1},{"id":"sure_gamble"}])
    );
    assert!(!wire.to_string().contains("karuna"));
    assert!(pick.caption().contains("HQ · ice 1, Sure Gamble"));
}

// playbackMove:111
#[test]
fn playback_exports_subtype_values_and_the_distinct_sources_that_can_trash_an_access() {
    let mut game = runner_with_private_hq();
    let g = game.trusted_game();
    let single = capture(
        g,
        Runner,
        Action::Runner(RunnerChoice::Subtype("sentry".into())),
    );
    assert_eq!(
        single.movement("runner"),
        json!({"kind":"subtypes","actor":"runner","types":["sentry"]})
    );
    let many = capture(g, Corp, Action::CorpChoice(CorpChoice::GainTypes(6)));
    assert_eq!(
        many.movement("corp")["types"],
        json!(["sentry", "code gate"])
    );
    let i = proceed_to(&mut game, &Action::Run("hq".into()));
    game.apply(Runner, game.revision(), i).unwrap();
    proceed_to(&mut game, &Action::Encounter(RunChoice::Steal));
    let mut g = game.trusted_game().clone();
    let first = g.rig[0].uid;
    let mut other = g.runner.hand.pop().unwrap();
    let second = other.uid;
    other.faceup = true;
    other.id = trace7_rules::id("eye_for_an_eye").unwrap();
    g.rig.push(other);
    g.rig[0].id = trace7_rules::id("gourmand").unwrap();
    let wire =
        |uid| capture(&g, Runner, Action::Encounter(RunChoice::FreeTrash(uid))).movement("runner");
    assert_eq!(wire(first)["source"]["id"], "gourmand");
    assert_eq!(wire(second)["source"]["id"], "eye_for_an_eye");
    assert_eq!(wire(first)["card"], wire(second)["card"]);
    assert_ne!(wire(first), wire(second));
}

// playbackMove:163
#[test]
fn an_identity_flip_keeps_the_public_face_at_activation() {
    let mut g = runner_with_private_hq().trusted_game().clone();
    g.corp.identity.id = trace7_rules::id("earth_station_sea_headquarters").unwrap();
    g.corp.identity.face = 1;
    let uid = g.corp.identity.uid;
    let action = Action::Ability { uid, index: 0 };
    let detail = capture(&g, Corp, action);
    g.corp.identity.face = 0;
    let m = detail.movement("corp");
    assert_eq!(m["source"]["id"], "earth_station_sea_headquarters");
    assert_eq!(m["source"]["face"], 1);
    assert_eq!(m["source"]["uid"], g.handle(&g.corp.identity));
}

// playbackMove:125
#[test]
fn recorded_choices_export_only_the_typed_area_and_private_responses_never_include_keys() {
    use trace7_live::manual::cards::selection::ProgramArea;
    let game = encounter("eli_1_0", json!(["cleaver"]), 7);
    for (area, mode) in [
        (ProgramArea::Stack, "stack"),
        (ProgramArea::Heap, "heap"),
        (ProgramArea::Grip, "grip"),
    ] {
        let choice = Action::Runner(RunnerChoice::Area(area));
        let detail = capture(game.trusted_game(), Runner, choice);
        assert_eq!(
            detail.movement("runner"),
            json!({"kind":"choice","actor":"runner","mode":mode})
        );
        let (brief, mut steps) = playback::tests::recording("corp");
        steps[1].kind = "choice".into();
        steps[1].by = Some(Runner);
        steps[1].detail = Some(Box::new(detail));
        let tape = playback::reply(
            "replay",
            &json!({"formatVersion":3,"perspective":"corp"}),
            &brief,
            steps,
        )
        .unwrap();
        assert_eq!(
            tape["steps"][1]["move"],
            json!({"kind":"private","actor":"runner"})
        );
    }
    assert_eq!(
        playback::playback_move("corp", "corp", "respond", "respond/hidden-ability", None),
        json!({"kind":"respond","actor":"corp"})
    );
    for preference in ["hold", "funding", "windows", "stop/response/smart"] {
        let (brief, mut steps) = playback::tests::recording("runner");
        steps[1].kind = "preference".into();
        steps[1].by = Some(Runner);
        steps[1].label = preference.into();
        let tape = playback::reply(
            "replay",
            &json!({"formatVersion":3,"perspective":"runner"}),
            &brief,
            steps,
        )
        .unwrap();
        assert_eq!(tape["steps"].as_array().unwrap().len(), 2);
        assert!(!tape.to_string().contains(preference));
    }
}
