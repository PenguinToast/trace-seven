//! Turning a convenience on or off changes the interactive choices only.
//! The menu used immediately must be the same as the one rebuilt from disk.
use super::*;
use crate::native::matches::selective::binding;
use trace7_live::manual::{
    Action, RunChoice,
    Side::{Corp, Runner},
    board,
};

fn choose(game: &mut ManualMatch, pick: Action) {
    for _ in 0..6 {
        let seat = game.trusted_game().side;
        let menu = game.menu(seat);
        if let Some(index) = menu.iter().position(|a| *a == pick) {
            game.apply(seat, game.revision(), index).unwrap();
            return;
        }
        assert_eq!(menu, [Action::Continue], "expected {pick:?} or a paid pass");
        game.apply(seat, game.revision(), 0).unwrap();
    }
    panic!("missing {pick:?}");
}

fn check_windows(mut game: ManualMatch, shortcut: impl Fn(&Action) -> bool) {
    let mut timing = Timing::smart();
    let g = game.trusted_game();
    let seat = g.side;
    let other = seat.other();
    let legal = g.legal_actions();
    let revision = game.revision();
    assert!(game.menu(seat).iter().any(&shortcut));
    assert!(!legal.iter().any(&shortcut));
    for (actor, smart) in [(other, true), (seat, false), (other, false), (seat, true)] {
        timing.update(actor, "windows").unwrap();
        timing.reconfigure(&mut game, actor, "windows").unwrap();
        assert_eq!(game.revision(), revision);
        assert_eq!(game.trusted_game().side, seat);
        assert_eq!(game.trusted_game().legal_actions(), legal);
        assert_eq!(game.menu(seat), game.trusted_game().actions());
        assert_eq!(game.menu(seat).iter().any(&shortcut), smart);

        let b = binding(&game);
        let (bytes, _) = b.save_step(&game, &timing, None).unwrap();
        let step = b.open_step(&bytes, None).unwrap();
        let (mut cold, settings) = b.resume_step::<Timing>(&step).unwrap();
        settings.resume_pending(&mut cold).unwrap();
        assert_eq!(cold.menu(seat), game.menu(seat));
        assert_eq!(cold.trusted_game().legal_actions(), legal);
        for side in SIDES {
            assert_eq!(board(&cold, side), board(&game, side));
        }
        game = cold;
        timing = settings;
    }
}

#[test]
fn campus_preanswer_follows_corp_windows_without_changing_end_priority() {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"quoted", "side":"corp", "clicks":1, "target":{"kind":"points"},
        "corp":{"identity":"melies_u_only_the_brightest","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5}
    }))
    .unwrap();
    Timing::smart().configure(&mut game);
    choose(&mut game, Action::Credit);
    choose(&mut game, Action::EndTurn);
    let g = game.trusted_game();
    assert_eq!(g.phase, Phase::End);
    assert_eq!(g.side, Corp);
    let mut options = Vec::new();
    g.start_question().unwrap().options(g, &mut options);
    check_windows(game, |a| options.contains(a));
}

#[test]
fn hold_reveals_the_entire_order_and_its_actions_only_to_the_deciding_seat() {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"order", "side":"corp", "clicks":1, "turns":2, "target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"],
            "discard":["hedge_fund"],
            "scored":[{"id":"project_ingatan","counters":{"agenda":1}},
                      {"id":"off_the_books","counters":{"agenda":1}},
                      {"id":"embedded_reporting","counters":{"agenda":1}}]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5}
    }))
    .unwrap();
    let mut timing = Timing::smart();
    timing.configure(&mut game);
    choose(&mut game, Action::Credit);
    choose(&mut game, Action::EndTurn);
    for _ in 0..6 {
        if !game.trusted_game().trigger_order().is_empty() {
            break;
        }
        choose(&mut game, Action::Continue);
    }
    let legal = game.trusted_game().legal_actions();
    assert_eq!(legal.len(), 3);
    for (toggle, expected) in [
        (None, 2),
        (Some(Runner), 2),
        (Some(Corp), 3),
        (Some(Corp), 2),
    ] {
        if let Some(actor) = toggle {
            timing.update(actor, "hold").unwrap();
            timing.reconfigure(&mut game, actor, "hold").unwrap();
        }
        let g = game.trusted_game();
        assert_eq!(g.legal_actions(), legal);
        let mut view = trace7_live::manual::view::recorded(g, Corp);
        let mut offers = trace7_live::manual::view::action_offers(g, game.menu(Corp));
        timing.expose_menu(&game, Corp, &mut view, &mut offers);
        let actions = view["actions"].as_array().unwrap();
        assert_eq!(actions.len(), expected);
        let sources = actions
            .iter()
            .map(|a| a["card"].clone())
            .collect::<Vec<_>>();
        assert_eq!(view["reaction"]["order"]["cards"], json!(sources));
        let watcher = board(&game, Runner);
        assert!(watcher["reaction"]["order"].is_null());
        assert_eq!(watcher["actions"], json!([]));
    }
}

#[test]
fn grouped_decline_follows_runner_windows_without_changing_archives_targets() {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"quoted", "side":"runner", "clicks":4, "target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
            "deck":["hedge_fund"],"discard":["hedge_fund","hedge_fund","ice_wall"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "rig":["cupellation","heliamphora"]
    }))
    .unwrap();
    Timing::smart().configure(&mut game);
    choose(&mut game, Action::Run("archives".into()));
    for _ in 0..20 {
        if game.trusted_game().archives_order() {
            break;
        }
        choose(&mut game, Action::Continue);
    }
    assert!(game.trusted_game().archives_order());
    assert_eq!(game.trusted_game().side, Runner);
    check_windows(game, |a| {
        matches!(a, Action::Encounter(RunChoice::SkipFaceup(_)))
    });
}

fn interrupted_break(seat: Side) -> ManualMatch {
    use crate::native::matches::selective::{position, rows};
    let mut game = match seat {
        Corp => position("pharos", json!(["cleaver"]), 1, true, false),
        Runner => position(
            "endless_eula",
            json!(["corroder", "e3_feedback_implants"]),
            20,
            false,
            false,
        ),
    };
    Timing::smart().configure(&mut game);
    let index = game
        .menu(Runner)
        .iter()
        .position(|action| {
            matches!(
                (seat, action),
                (Corp, Action::Encounter(RunChoice::Pump { .. }))
                    | (Runner, Action::Encounter(RunChoice::Break { .. }))
            )
        })
        .unwrap();
    rows(
        &mut game,
        index,
        if seat == Corp { &[1, 2] } else { &[0, 1] },
    );
    assert_eq!(game.trusted_game().side, seat);
    assert!(game.trusted_game().group_break_declines());
    game
}

#[test]
fn repeated_break_answers_require_that_seats_consent_even_after_resume() {
    let warning = "{0} ({1} skips repeats during this break.)";
    for seat in SIDES {
        let initial = interrupted_break(seat);
        let legal = initial.trusted_game().legal_actions();
        let other = seat.other();
        assert_eq!(board(&initial, seat)["promptMessage"]["key"], warning);
        for setting in ["stop/encounter-ice/able", "hold", "windows"] {
            let mut game = initial.clone();
            let mut timing = Timing::smart();
            for actor in [other, seat] {
                let private = board(&game, actor.other());
                timing.update(actor, setting).unwrap();
                timing.reconfigure(&mut game, actor, setting).unwrap();
                assert_eq!(game.trusted_game().legal_actions(), legal);
                assert_eq!(game.trusted_game().group_break_declines(), actor != seat);
                assert_eq!(board(&game, actor.other()), private);
                assert_eq!(
                    board(&game, seat)["promptMessage"]["key"] == warning,
                    actor != seat
                );
            }

            // The first No is local. A later Smart setting may only group
            // subsequent decisions after another explicit authorization.
            let b = binding(&game);
            let (_, frame) = b.save_step(&game, &timing, None).unwrap();
            let (mut resumed, settings) = b.resume_step::<Timing>(&frame).unwrap();
            settings.resume_pending(&mut resumed).unwrap();
            assert!(!resumed.trusted_game().group_break_declines());
            assert_eq!(resumed.trusted_game().legal_actions(), legal);
            // The same physical button can represent a different decision.
            // A previously authorized local No cannot acquire repeat consent.
            let i = resumed
                .menu(seat)
                .iter()
                .position(|a| *a == Action::Answer(false))
                .unwrap();
            let local = crate::native::matches::plan::Choice::single(&resumed, seat, i).unwrap();
            let mut refreshed = resumed.clone();
            assert!(
                local
                    .play_step(&mut refreshed, seat, &mut Timing::smart())
                    .is_err()
            );
            assert_eq!(refreshed.revision(), resumed.revision());
            assert!(refreshed.menu(seat).contains(&Action::Answer(false)));
            choose(&mut resumed, Action::Answer(false));
            assert_eq!(resumed.trusted_game().side, seat);
            assert!(resumed.menu(seat).contains(&Action::Answer(true)));
            Timing::smart().configure(&mut resumed);
            assert!(resumed.trusted_game().group_break_declines());
            assert!(resumed.menu(seat).contains(&Action::Answer(false)));
        }

        let mut smart = initial;
        choose(&mut smart, Action::Answer(false));
        let state = smart.trusted_game();
        assert_eq!(state.side, Runner);
        let encounter = state.run.as_ref().unwrap();
        assert_eq!(encounter.subs.iter().filter(|row| row.broken).count(), 2);
    }
}
