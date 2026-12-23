//! tests/engine/rigTurnLimits.test.ts:59. A later public card cannot act
//! as a proxy for a private run-start choice.
use super::*;

#[test]
fn a_resource_installed_after_a_private_look_hides_the_prior_use_from_public_views() {
    for peek in [true, false] {
        let mut t = placed(&["prognostic_q_loop"], |g| {
            g.runner.hand[0].id = id("the_back").unwrap();
        });
        ready(&mut t, Runner);
        play(&mut t, Action::Run("archives".into()));
        until(&mut t, |_, menu| menu.contains(&Action::Answer(peek)));
        play(&mut t, Action::Answer(peek));
        ready(&mut t, Runner);
        let g = t.game.trusted_game();
        let card = g
            .runner
            .hand
            .iter()
            .find(|p| p.id.name() == "the_back")
            .unwrap();
        let install = t
            .game
            .menu(Runner)
            .iter()
            .find(|a| matches!(a,Action::Install{uid,..} if *uid==card.uid))
            .unwrap()
            .clone();
        play(&mut t, install);
        ready(&mut t, Runner);
        let frame = t.frames.last().unwrap();
        for viewer in VIEWERS {
            let v = frame.view(viewer);
            let card = v["rig"]
                .as_array()
                .unwrap()
                .iter()
                .find(|f| f["id"] == "the_back")
                .unwrap();
            if matches!(viewer, "runner" | "omni") {
                assert_eq!(card["turnLimits"][0]["used"], peek, "{viewer}");
            } else {
                assert!(card.get("turnLimits").is_none(), "{viewer} {card}");
            }
        }
    }
}
