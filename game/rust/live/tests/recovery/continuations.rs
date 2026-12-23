//! Enter the interrupted window without replaying unrelated earlier turns.
//! Only the current payment or click may be reversed. The shared harness
//! verifies the whole reconstructed board before any answer is submitted.
use super::{Action, Aliases, Game, ManualMatch, Phase, Side, Value};
use trace7_archive::{Position, resolution::Owner};
use trace7_live::Checkpoint;
use trace7_rules::{Effect, cards::selection::RunnerPile, run::Window, runner::Choice};

fn open(mut g: Game) -> ManualMatch {
    g.generation = 0;
    let mut game = ManualMatch::opened(g);
    game.set_priority([false; 2], false, false);
    game.set_smart(false, [true; 2]);
    game
}

// Starting at the second legal pass lets the game schedule its own
// simultaneous reactions, mandatory Corp draw and turn transition.
pub(super) fn turn(mut g: Game, pos: &Position) -> ManualMatch {
    let cp = Checkpoint::load(pos).unwrap();
    let [outer, inner] = cp.runtime.resolution.active.as_slice() else {
        panic!("expected turn trigger")
    };
    assert!(inner.owner == Owner::Mechanic("trigger"));
    g.phase = match outer.owner {
        Owner::Mechanic("turn-start") => Phase::Start,
        Owner::Mechanic("turn-end") => Phase::End,
        _ => panic!("unsupported turn trigger"),
    };
    assert_eq!(
        outer.progress.get("side").unwrap().as_str(),
        Some(g.active.name())
    );
    g.manual_windows = [true; 2];
    g.passed = true;
    g.side = g.active.other();
    g.apply(Action::Continue).unwrap();
    open(g)
}

// A single root access resumes the normal access offer after any trap.
// Supply its exact target to the access instruction, not a whole breach.
pub(super) fn access(mut g: Game, pos: &Position) -> ManualMatch {
    let cp = Checkpoint::load(pos).unwrap();
    let [outer, inner] = cp.runtime.resolution.active.as_slice() else {
        panic!("expected access trigger")
    };
    assert!(inner.owner == Owner::Mechanic("trigger"));
    assert!(outer.owner == Owner::Mechanic("access-card"));
    let key = cp
        .runtime
        .resolution
        .selection
        .get("p")
        .unwrap()
        .get("$piece")
        .unwrap()
        .as_str()
        .unwrap();
    let uid = cp.runtime.pieces.iter().position(|p| p.key == key).unwrap() as u32;
    g.manual_windows = [true; 2];
    g.ask(
        Side::Runner,
        Side::Runner,
        g.runner.identity.uid,
        Effect::RunnerPile(RunnerPile::AccessRoot),
    )
    .unwrap();
    let action = Action::Select(uid);
    assert!(g.actions().contains(&action));
    g.apply(action).unwrap();
    open(g)
}

// Before the interruption, allow only the event (or basic run), its
// recorded server choice and ordinary paid-window passes. Restore no
// previously fired row or payment that could duplicate its effect.
pub(super) fn through_run(mut g: Game, record: &Value, aliases: &Aliases) -> ManualMatch {
    let route = &record["route"];
    let site = route["run"][0].as_str().unwrap();
    assert_eq!(g.active, Side::Runner);
    g.manual_windows = [true; 2];
    if let Some(source) = route["source"].as_str() {
        let pos = g
            .runner
            .resolving
            .iter()
            .position(|p| aliases[&g.uid(p.uid)] == source)
            .unwrap();
        let mut card = g.runner.resolving.remove(pos);
        let uid = card.uid;
        let cost = g.runner_hand_cost(card.id);
        g.runner.credits += cost;
        g.runner.clicks += g.play_clicks(card.id);
        card.faceup = false;
        card.credits = 0;
        g.runner.hand.push(card);
        g.apply(Action::Play { uid, cost }).unwrap();
        if g.run.is_none() {
            g.apply(Action::Runner(Choice::Run(site.to_owned())))
                .unwrap();
        }
    } else {
        g.runner.clicks += 1;
        g.apply(Action::Run(site.into())).unwrap();
    }
    for _ in 0..16 {
        if g.phase != Phase::Run {
            break;
        }
        let r = g.run.as_ref().unwrap();
        if r.phase == Window::JackOut {
            break;
        }
        if !g.actions().contains(&Action::Continue) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    let r = g.run.as_ref().unwrap();
    assert_eq!(
        route["ice"],
        r.ice
            .map(|u| Value::from(aliases[&g.uid(u)].clone()))
            .unwrap_or_default()
    );
    assert_eq!(
        route["rows"],
        serde_json::json!(
            r.subs
                .iter()
                .map(|s| (s.broken, s.fired))
                .collect::<Vec<_>>()
        )
    );
    open(g)
}
