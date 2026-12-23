use super::*;
use crate::{
    Action, Phase,
    Side::{Corp, Runner},
    view::view,
};
use serde_json::{Value, json};

fn position(goal: Value) -> Game {
    let input = json!({
        "id":"warehouse", "target":goal, "side":"runner", "clicks":2,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"hand":["offworld_office"],"deck":["offworld_office","palisade"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":2,"scored":["offworld_office"]},
        "servers":[{"id":"remote3","root":["offworld_office"],"ice":["palisade"]}]
    });
    serde_json::from_value::<Position>(input)
        .unwrap()
        .open()
        .unwrap()
}

#[test]
fn unversioned_complete_image_preserves_the_first_naming_menu_on_restore() {
    let input = json!({
        "id":"names","side":"corp","clicks":3,"target":{"kind":"points"},
        "flags":{"lastSuccess":1},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":12,"hand":["complete_image"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":["diesel"],
            "scored":["send_a_message"]}
    });
    let position = || serde_json::from_value::<Position>(input.clone()).unwrap();
    let mut game = position().open_recording().unwrap();
    assert_eq!(
        position().open().unwrap().pool_version,
        crate::CURRENT_CARD_POOL
    );
    game.phase = Phase::Action;
    let operation = game.corp.hand.first().unwrap();
    game.apply(Action::Play {
        uid: operation.uid,
        cost: operation.id.card().cost.unwrap(),
    })
    .unwrap();
    let resume = |game: &Game| {
        let mut branch: Game = serde_json::from_value(serde_json::to_value(game).unwrap()).unwrap();
        branch.bind("puzzle/names", ["puzzle"; 2]).unwrap();
        assert_eq!(branch.actions(), game.actions());
        branch
    };
    let mut branch = resume(&game);
    assert_eq!(branch.pool_version, 1);
    assert_eq!(branch.pool_scope().unwrap().all().len(), 613);
    assert!(branch.actions().iter().all(|a| matches!(a, Action::Name(p)
        if p.card().side == Runner && p.card().kind != crate::Kind::Identity)));
    branch
        .apply(Action::Name(crate::id("sure_gamble").unwrap()))
        .unwrap();
    assert_eq!(resume(&branch).pool_version, 1);
}

#[test]
fn setup_uses_distinct_copies_and_does_not_replay_triggers() {
    let mut g = position(json!({"kind":"steal","server":"rd","count":2}));
    assert_eq!(
        (
            g.runner.points,
            g.serial,
            g.turn,
            g.next_remote,
            g.random_index
        ),
        (2, 10, 5, 4, 0)
    );
    assert_eq!(g.runner.scored[0].uid, g.corp.deck[0].uid + 1);
    let remote = g.server("remote3").unwrap();
    assert!(remote.ice[0].rezzed && !remote.root[0].rezzed);
    assert_eq!(remote.root[0].uid, g.runner.scored[0].uid + 1);
    let from_hand = g.corp.hand[0].uid;
    g.steal(from_hand).unwrap();
    assert_eq!(view(&g, Runner, &[])["puzzleCount"], 0);
    g.steal(g.corp.deck[0].uid).unwrap();
    let mut g: Game = serde_json::from_value(serde_json::to_value(g).unwrap()).unwrap();
    g.bind("puzzle/warehouse", ["puzzle"; 2]).unwrap();
    assert_eq!(view(&g, Runner, &[])["puzzleCount"], 1);
    assert!(view(&g, Corp, &[]).get("puzzleCount").is_none());
    g.steal(g.server("remote3").unwrap().root[0].uid).unwrap();
    assert_eq!(g.winner, Some(Corp));
    assert_eq!(g.reason.as_deref(), Some("wrongGoal"));
}

#[test]
fn specified_steal_takes_precedence_over_ordinary_agenda_points() {
    let mut g = position(json!({"kind":"steal","server":"remote3","card":"offworld_office"}));
    g.steal(g.corp.hand[0].uid).unwrap();
    g.steal(g.corp.deck[0].uid).unwrap();
    assert!(g.winner.is_none());
    g.steal(g.server("remote3").unwrap().root[0].uid).unwrap();
    assert_eq!(g.winner, Some(Runner));
    assert_eq!(g.reason.as_deref(), Some("puzzleSolved"));
}

#[test]
fn only_direct_installed_trashes_by_solver_count() {
    let mut g = position(json!({"kind":"trash","card":"palisade"}));
    let ice = g.server("remote3").unwrap().ice[0].uid;
    let mut other = g.clone();
    other.trash_by(Corp, ice).unwrap();
    assert!(other.winner.is_none());
    g.trash_by(Runner, g.corp.deck[1].uid).unwrap();
    assert!(g.winner.is_none());
    g.trash_by(Runner, ice).unwrap();
    assert_eq!(g.winner, Some(Runner));
    assert_eq!(g.reason.as_deref(), Some("puzzleSolved"));
}

#[test]
fn solver_can_use_final_paid_window_before_deadline() {
    let mut g = position(json!({"kind":"points"}));
    g.phase = Phase::End;
    g.apply(Action::Continue).unwrap();
    assert!(g.winner.is_none());
    g.apply(Action::Continue).unwrap();
    assert_eq!(g.winner, Some(Corp));
    assert_eq!(g.reason.as_deref(), Some("turnEnded"));
}

#[test]
fn authored_history_preserves_counts_without_inventing_destinations_or_firing_triggers() {
    let mut g = position(json!({"kind":"steal","server":"hq"}));
    let before = g.runner.credits;
    history::restore(
        &mut g,
        &std::collections::BTreeMap::from([
            ("lastSteal".into(), 1),
            ("success:rd".into(), 2),
            ("success".into(), 3),
            ("ran:rd".into(), 1),
            ("runs".into(), 4),
            ("mark:rd".into(), 1),
            ("action:draw".into(), 1),
            ("action:event".into(), 1),
        ]),
    )
    .unwrap();
    assert_eq!(g.ran.len(), 4);
    assert_eq!(g.ran.servers(), ["rd", "rd"]);
    assert_eq!(g.successful.len(), 3);
    assert_eq!(g.successful.servers(), ["rd", "rd"]);
    assert!(g.runner_state.mark_success && g.runner_state.mark_run_ended);
    assert!(g.stolen_last_turn && g.interference_last_turn);
    assert!(g.runner_state.event_played);
    assert_eq!(g.runner_state.drew, Some(g.serial));
    assert_eq!(g.runner.credits, before);
    assert!(g.queue.is_empty());
}
