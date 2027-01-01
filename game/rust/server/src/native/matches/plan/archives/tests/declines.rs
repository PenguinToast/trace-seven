//! Signed grouped Archives declines and the consequences after a cold resume.
use super::*;
use crate::native::matches::playback::{Batch, Group};
use trace7_live::manual::Occurrence;

fn start(root: bool) -> (Match, ManualMatch, Timing) {
    position(
        vec!["archives_interface", "film_critic"],
        &[
            "hedge_fund",
            "hedge_fund",
            "project_atlas",
            "offworld_office",
        ],
        if root { &["ash_2x3zb9cy"] } else { &[] },
    )
}

pub(super) fn resume(game: &ManualMatch) -> ManualMatch {
    let binding = Binding {
        key: &[42; 32],
        id: "order",
        seed: "puzzle/quick",
        formats: ["puzzle"; 2],
        step: 1,
    };
    let (bytes, _) = binding.save_step(game, &(), None).unwrap();
    let frame = binding.open_step(&bytes, None).unwrap();
    let (restored, ()): (_, ()) = binding.resume_step(&frame).unwrap();
    for seat in [Runner, Side::Corp] {
        assert_eq!(game.menu(seat), restored.menu(seat));
        assert_eq!(game.view(seat), restored.view(seat));
    }
    restored
}

fn sources(menu: &[Value]) -> Vec<&Value> {
    let tools = menu
        .iter()
        .filter(|a| a["mode"] == "skip-faceup")
        .collect::<Vec<_>>();
    assert_eq!(tools.len(), 2, "{menu:?}");
    tools
}

fn decline(m: &Match, game: &mut ManualMatch, side: Side, choices: &[&Value]) -> Result<()> {
    let keys = choices.iter().map(|c| &c["key"]).collect::<Vec<_>>();
    let frame = json!({"key":format!("pick/{}",keys[0].as_str().unwrap()),"pickKeys":keys});
    Request::parse(side, &frame)?
        .resolve(m, game, side)?
        .apply(game, side)
}

#[track_caller]
fn pick(m: &Match, game: &mut ManualMatch, timing: &mut Timing, test: impl Fn(&Value) -> bool) {
    let menu = board::menu(m, game, Runner);
    let action = menu
        .iter()
        .find(|a| test(a))
        .unwrap_or_else(|| panic!("missing pick in {menu:?}"));
    Request::parse(Runner, &json!({"key":action["key"]}))
        .unwrap()
        .resolve(m, game, Runner)
        .unwrap()
        .apply(game, Runner)
        .unwrap();
    timing.settle(game).unwrap();
}

pub(super) fn accesses(game: &ManualMatch) -> usize {
    game.trusted_game()
        .activity()
        .events
        .iter()
        .map(|e| match &e.fact {
            Occurrence::Accessed { from, .. } if from == "archives" => 1,
            Occurrence::RemainingArchives { cards, .. } => cards.len(),
            _ => 0,
        })
        .sum()
}

#[test]
fn scoped_decline_names_both_tools_and_exact_copies_then_leaves_the_other_agenda_hostable() {
    let (m, game, mut timing) = start(false);
    let menu = board::menu(&m, &game, Runner);
    let mut selected = sources(&menu);
    selected.extend(
        menu.iter()
            .filter(|a| a["card"].is_string() && a["id"] != "offworld_office"),
    );
    assert_eq!(selected.len(), 5);
    let group = Group::capture(
        &board::view(&game, Runner),
        selected.iter().copied().cloned(),
        Batch::SkipFaceup,
    )
    .unwrap();
    let movement = group.movement("runner");
    assert_eq!(movement["kind"], "archives-pass");
    assert_eq!(
        movement["tools"],
        json!([{"id":selected[0]["accessSource"]},{"id":selected[1]["accessSource"]}])
    );
    let targets = movement["targets"].as_array().unwrap();
    assert_eq!(targets.len(), 3);
    for (target, offer) in targets.iter().zip(&selected[2..]) {
        assert_eq!(target["id"], offer["id"]);
        assert_eq!(target["uid"], offer["card"]);
    }
    let caption = group.message().to_string();
    for print in [
        "archives_interface",
        "film_critic",
        "project_atlas",
        "offworld_office",
    ] {
        let title = trace7_live::manual::id(print)
            .unwrap()
            .card()
            .title
            .as_str();
        assert_eq!(
            caption.contains(title),
            print != "offworld_office",
            "{caption}"
        );
    }
    for mut state in [resume(&game), game] {
        state.begin_recording();
        decline(&m, &mut state, Runner, &selected).unwrap();
        timing.settle(&mut state).unwrap();
        pick(&m, &mut state, &mut timing, |a| a["id"] == "project_atlas");
        pick(&m, &mut state, &mut timing, |a| a["access"] == "steal");
        assert_eq!(state.trusted_game().runner.points, 2);
        pick(&m, &mut state, &mut timing, |a| {
            a["id"] == "offworld_office" && a["archives"].is_object()
        });
        pick(&m, &mut state, &mut timing, |a| a["answer"] == false);
        pick(&m, &mut state, &mut timing, |a| a["answer"] == true);
        let g = state.trusted_game();
        let critic = g.rig.iter().find(|p| p.id.name() == "film_critic").unwrap();
        assert!(
            g.hosted
                .iter()
                .any(|p| p.host == Some(critic.uid) && p.id.name() == "offworld_office")
        );
        assert_eq!(accesses(&state), 4);
    }
}

#[test]
fn either_decline_order_preserves_both_steals_when_resumed_after_the_plan() {
    for reverse in [false, true] {
        let (m, mut game, mut timing) = start(false);
        let menu = board::menu(&m, &game, Runner);
        let mut selected = sources(&menu);
        if reverse {
            selected.reverse();
        }
        let group = Group::capture(
            &board::view(&game, Runner),
            selected.iter().copied().cloned(),
            Batch::SkipFaceup,
        )
        .unwrap();
        assert!(group.movement("runner").get("targets").is_none());
        game.begin_recording();
        decline(&m, &mut game, Runner, &selected).unwrap();
        timing.settle(&mut game).unwrap();
        let before = accesses(&game);
        let mut game = resume(&game);
        game.begin_recording();
        for id in ["offworld_office", "project_atlas"] {
            pick(&m, &mut game, &mut timing, |a| {
                a["id"] == id && a["pickPurpose"] == "access"
            });
            pick(&m, &mut game, &mut timing, |a| a["access"] == "steal");
        }
        let g = game.trusted_game();
        assert_eq!(
            g.runner
                .scored
                .iter()
                .map(|p| p.id.name())
                .collect::<Vec<_>>(),
            ["offworld_office", "project_atlas"]
        );
        assert_eq!(before + accesses(&game), 4);
    }
}

#[test]
fn root_duplicates_interleaved_tools_wrong_seat_and_stale_keys_never_advance_the_breach() {
    let (m, game, _) = start(true);
    let menu = board::menu(&m, &game, Runner);
    let tools = sources(&menu);
    let hidden = |a: &Value| a["pickPurpose"] == "access" && a["id"].is_null();
    let root = menu.iter().find(|a| hidden(a)).unwrap();
    let card = menu.iter().find(|a| a["id"] == "project_atlas").unwrap();
    for mut state in [resume(&game), game] {
        let revision = state.revision();
        for (seat, other) in [
            (Runner, vec![root]),
            (Runner, vec![tools[0]]),
            (Runner, vec![card, card]),
            (Runner, vec![card, tools[1]]),
            (Side::Corp, vec![tools[1]]),
        ] {
            let mut selected = vec![tools[0]];
            selected.extend(other);
            assert!(decline(&m, &mut state, seat, &selected).is_err());
            assert_eq!(state.revision(), revision);
            assert_eq!(state.trusted_game().run.as_ref().unwrap().breach.index, 0);
            assert_eq!(board::menu(&m, &state, Runner), menu);
        }
        decline(&m, &mut state, Runner, &tools).unwrap();
        let offered = board::menu(&m, &state, Runner);
        assert!(decline(&m, &mut state, Runner, &tools).is_err());
        assert_eq!(board::menu(&m, &state, Runner), offered);
        assert!(offered.iter().any(hidden));
    }
}
