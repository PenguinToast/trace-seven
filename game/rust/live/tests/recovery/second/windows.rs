//! Recreate the window surrounding a nested instruction, without
//! rerunning previous clicks, paid costs, or encounter reactions.
use super::super::{instructions, standalone};
use super::{
    Action, Checkpoint, Effect, Game, ManualMatch, Phase, Position, Runner, Task, Value, json,
    physical_copy, run,
};
use trace7_rules::{Event, PrintId, Uid};

pub(super) fn priority(g: &mut Game) {
    if let Some(p) = &mut g.prompt {
        p.resume = Phase::Run;
        let mut restore = json!(p);
        restore["priority"] = json!(Runner);
        *p = serde_json::from_value(restore).unwrap();
    } else {
        assert!(g.runner_pending.is_some());
        let mut state = json!(g.runner_state);
        state["return_to"] = json!([Phase::Run, Runner]);
        g.runner_state = serde_json::from_value(state).unwrap();
    }
}

pub(super) fn trigger(g: &mut Game, source: Uid, event: Event) {
    g.phase = Phase::Run;
    g.side = Runner;
    g.trigger(source, event).unwrap();
    g.phase = Phase::Response;
    g.passed = true;
    g.apply(Action::Continue).unwrap();
    priority(g);
}

// Resume a subroutine that had already chosen its first target.
pub(super) fn row(g: Game, pos: &Position, tag: &str, cp: &Checkpoint<'_>) -> ManualMatch {
    let selection = &cp.runtime.resolution.selection;
    let uid = |object| physical_copy(cp, object);

    let mut game = standalone::fire(g, pos);
    let mut play = |action: Action| {
        let side = game.trusted_game().side;
        let at = game
            .menu(side)
            .iter()
            .position(|a| a == &action)
            .unwrap_or_else(|| panic!("missing {action:?} {:?}", game.menu(side)));
        game.apply(side, game.revision(), at).unwrap();
    };
    match tag {
        "trash-program" => play(Action::Encounter(run::Choice::TrashProgram)),
        "choose-first" => play(Action::Select(uid(selection.get("t").unwrap()))),
        "choose-target" | "pay-or-access" => {
            let target = uid(selection.get("q").unwrap());
            play(Action::Select(target));
            if tag == "pay-or-access" {
                play(Action::CorpChoice(
                    trace7_rules::corp_extra::orders::Choice::Amount(0),
                ));
            }
        }
        "split" => {
            let pair = selection.get("cards").unwrap().as_array().unwrap();
            assert_eq!(pair.len(), 2);
            for target in pair {
                play(Action::Select(uid(target)))
            }
        }
        _ => unreachable!(),
    }
    game
}

// A follow-up run uses the original event. The single Archives access
// has already spent its quota even when the answer trashes another copy.
pub(super) fn breach(
    g: Game,
    seed: &str,
    pos: &Position,
    record: &Value,
    source: Uid,
    cp: &Checkpoint<'_>,
) -> ManualMatch {
    let tag = record["second"].as_str().unwrap();
    let selection = &cp.runtime.resolution.selection;
    let uid = |object| physical_copy(cp, object);

    let staged = instructions::resume(g, seed, pos, record);
    let mut g = staged.trusted_game().clone();
    let mut r = json!(g.run.as_ref().unwrap());
    assert_eq!(r["phase"], json!(run::Window::Breach));
    instructions::open_breach(&mut r);
    if tag == "follow-up" {
        let event = g.piece(g.run.as_ref().unwrap().source.unwrap()).unwrap();
        let [Effect::StartRun(spec)] = trace7_rules::definition(event.id).unwrap().play else {
            panic!("run action")
        };
        assert!(spec.follow_up.is_some());
        r["spec"] = json!(spec);
        r["index"] = json!(1);
        r["total"] = json!(1);
    } else {
        assert_eq!(source, g.run.as_ref().unwrap().source.unwrap());
        let target = uid(selection.get("t").unwrap());
        assert!(g.corp.discard.iter().any(|p| p.uid == target));
        r["visited"] = instructions::single_visit(cp, target);
        r["access_only"] = json!([target]);
    }
    g.run = Some(serde_json::from_value(r).unwrap());
    g.generation = 0;
    ManualMatch::opened(g)
}

// Copied and encounter-granted rows precede printed rows. Address
// copied rows by their source print and the original printed number.
pub(super) fn restore(
    g: &mut Game,
    seed: &str,
    cp: &Checkpoint<'_>,
    source: Uid,
    id: PrintId,
    route: &Value,
) {
    let lookup = |id: &str| cp.runtime.pieces.iter().position(|p| p.uid == id).unwrap() as Uid;

    use instructions::Address;
    use trace7_rules::cards::ice::Template;
    let mut route = route.clone();
    let mut grants = vec![];
    let printed = cp
        .root
        .get("run")
        .unwrap()
        .get("subs")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|sub| {
            let row = sub.get("instruction").unwrap().as_array().expect("granted");
            let owner = row[0].as_str().unwrap();
            match (row[1].as_i64(), row[1].as_str()) {
                (Some(index), _) => Address::Printed(owner, index),
                (_, Some("type")) => {
                    assert_eq!(id.name(), owner);
                    grants.push(json!({"Prefix":[source,1,id]}));
                    Address::Granted(id)
                }
                (_, Some(s)) => {
                    let index = s.strip_prefix("copy-").unwrap().parse::<u16>().unwrap() - 1;
                    let row = Template::Printed(trace7_rules::id(owner).unwrap(), index);
                    grants.push(json!({"Borrowed":[source,row]}));
                    Address::Borrowed(row)
                }
                _ => panic!("invalid row"),
            }
        })
        .collect::<Vec<_>>();
    if !grants.is_empty() {
        grants.reverse();
        route["grants"] = json!(grants);
    }
    instructions::restore_run(g, seed, &route, &printed, lookup);
}

// Keep the run event resolving while its own end-of-run cost is paid.
pub(super) fn at_end(
    mut g: Game,
    seed: &str,
    source: Uid,
    record: &Value,
    lookup: impl Fn(&str) -> Uid,
) -> ManualMatch {
    let tag = record["second"].as_str().unwrap();

    let mut r = json!(g.run.as_ref().unwrap());
    let field = if tag == "new-ice" {
        "rezzed_ice"
    } else {
        "marked_programs"
    };
    let targets: Vec<_> = record["tracked"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| lookup(v.as_str().unwrap()))
        .collect();
    r[field] = json!(targets);
    r["pending"] = json!([{"binding":{"id":0,"split":false},"uid":source,"event":{"Emit":trace7_rules::Event::OwnRunEnded}}]);
    let task = Task::FinishPlay {
        owner: Runner,
        source,
        remove_after: None,
    };
    g = instructions::pending(g, seed, vec![task]);
    g.run = Some(serde_json::from_value(r).unwrap());
    g.phase = Phase::Run;
    g.side = Runner;
    run::resume(&mut g).unwrap();
    if g.phase == Phase::Run {
        g.phase = Phase::Response;
        g.passed = true;
        g.apply(Action::Continue).unwrap();
    }
    priority(&mut g);
    g.generation = 0;
    ManualMatch::opened(g)
}
