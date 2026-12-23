//! Enter the interrupted window without replaying unrelated earlier turns.
//! Only the current payment or click may be reversed. The shared harness
//! verifies the whole reconstructed board before any answer is submitted.
use super::{Action, Aliases, Game, ManualMatch, Phase, Side, Value};
use trace7_archive::{Node, Position, resolution::Owner};
use trace7_live::Checkpoint;
use trace7_rules::{
    Effect, Uid,
    cards::{Run, selection::RunnerPile},
    run::{self, Window},
    runner::{Choice, Pending},
};

pub(super) fn physical_copy(cp: &Checkpoint<'_>, node: &Node) -> Uid {
    let key = node.get("$piece").unwrap().as_str().unwrap();
    cp.runtime.pieces.iter().position(|p| p.key == key).unwrap() as Uid
}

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
    let uid = physical_copy(&cp, cp.runtime.resolution.selection.get("p").unwrap());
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

// The quoted cost is on the archived rez frame. The target has not flipped
// yet and a discount or an additional payment remains outstanding.
pub(super) fn rez(mut g: Game, pos: &Position) -> ManualMatch {
    use Side::Corp;
    let cp = Checkpoint::load(pos).unwrap();
    let res = &cp.runtime.resolution;
    let [frame] = res.active.as_slice() else {
        panic!("expected one rez frame")
    };
    assert!(frame.owner == Owner::Mechanic("rez"));
    let target = physical_copy(&cp, frame.progress.get("p").unwrap());
    assert_eq!(target, physical_copy(&cp, res.selection.get("p").unwrap()));
    let piece = g.piece(target).unwrap();
    assert!(!piece.rezzed);
    assert_eq!(res.choice.card, Some(piece.id.name()));
    let cost = frame
        .progress
        .get("cost")
        .unwrap()
        .as_i64()
        .unwrap()
        .try_into()
        .unwrap();
    assert!(g.rez_minimum(piece.id, cost).unwrap() <= g.rez_funds(target));
    g.phase = Phase::Response;
    g.manual_windows = [true; 2];
    g.ask(Corp, Corp, target, Effect::RezPayment(cost)).unwrap();
    // A two-way cost can be interrupted at the first choice or after a
    // branch is already committed, before any physical cards were selected.
    if matches!(
        g.rez_cost(target),
        Some(trace7_rules::cards::rez::Cost::ForfeitOrTrashHq(_))
    ) {
        match res.choice.choose {
            "additional-rez-cost" => (),
            "select-cards" => g.apply(Action::Answer(false)).unwrap(),
            "agenda-to-forfeit" => g.apply(Action::Answer(true)).unwrap(),
            other => panic!("unrecognized payment {other}"),
        }
    }
    open(g)
}

// A multi-exposure play has already settled its earlier targets. Resume the
// one outstanding exposure from its saved physical target. The parent play
// must finish normally, including discarding the event exactly once.
pub(super) fn exposure(g: Game, pos: &Position) -> ManualMatch {
    let cp = Checkpoint::load(pos).unwrap();
    let res = &cp.runtime.resolution;
    let [outer, inner] = res.active.as_slice() else {
        panic!("expected play trigger")
    };
    assert!(outer.owner == Owner::Mechanic("play"));
    assert!(inner.owner == Owner::Mechanic("trigger"));
    assert_eq!(
        inner.progress.get("event").and_then(Node::as_str),
        Some("expose")
    );
    let event = physical_copy(&cp, outer.progress.get("p").unwrap());
    let source = physical_copy(&cp, res.selection.get("p").unwrap());
    let target = physical_copy(&cp, res.selection.get("t").unwrap());
    let pos = g
        .runner
        .resolving
        .iter()
        .position(|p| p.uid == event)
        .unwrap();
    let mut game = super::replay_play(g, Side::Runner, pos);
    let index = game
        .menu(Side::Runner)
        .iter()
        .position(|a| *a == Action::Select(target))
        .unwrap();
    game.apply(Side::Runner, game.revision(), index).unwrap();
    let prompt = game.trusted_game().prompt.unwrap();
    assert_eq!(prompt.source, source);
    assert_eq!(prompt.effect, Effect::RequireRez(target));
    game
}

// Standalone encounter triggers have no enclosing paid click. The reference
// fixture even permits a synthetic encounter during the Corp's opening.
pub(super) fn encounter_trigger(mut g: Game, record: &Value, aliases: &Aliases) -> ManualMatch {
    let route = &record["route"];
    assert_eq!(route["phase"], "encounter-ice");
    g.manual_windows = [true; 2];
    run::start(&mut g, route["run"][0].as_str().unwrap(), None, Run::ANY).unwrap();
    let game = to_prompt(g, route, aliases);
    assert!(matches!(
        game.trusted_game().runner_pending,
        Some(Pending::InstallFromHeap { .. })
    ));
    game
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
    to_prompt(g, route, aliases)
}

fn to_prompt(mut g: Game, route: &Value, aliases: &Aliases) -> ManualMatch {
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
