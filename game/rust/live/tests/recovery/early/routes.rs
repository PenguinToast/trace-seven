use super::*;
use trace7_rules::{
    cards::Run,
    run::{self, Choice, Window},
};
pub(super) fn interrupt_route(mut g: Game, cp: &Checkpoint<'_>, record: &Value) -> Game {
    let stage = record["early"].as_str().unwrap();
    let route = &record["route"];
    let server = route["run"][0].as_str().unwrap();
    let sel = &cp.runtime.resolution.selection;
    let source = || physical_copy(cp, sel.get("p").unwrap());
    match stage {
        "toll-row" => g.runner.credits += 1,
        "credit-row" => g.corp.credits -= 1,
        "break" => g.runner.credits += sel.get("creditsPaid").unwrap().as_i64().unwrap() as i16,
        "interrupt" => g.this_turn.successful.push("hq".into()),
        "draw-sub" => g.corp.deck.insert(0, g.corp.hand.pop().unwrap()),
        _ => (),
    }
    g.manual_windows = [true; 2];
    run::start(&mut g, server, None, Run::ANY).unwrap();
    for _ in 0..32 {
        let Some(r) = g.run.as_ref() else { break };
        if stage == "interrupt" && g.actions().contains(&Action::Encounter(Choice::EndRun)) {
            g.apply(Action::Encounter(Choice::EndRun)).unwrap();
            break;
        }
        if g.phase != Phase::Run {
            break;
        }
        let offers = g.actions();
        let action = match (stage, r.phase) {
            ("rez", Window::ApproachIce) if g.side == Corp => offers
                .into_iter()
                .find(|a| matches!(a,Action::Rez{uid,..} if *uid==source()))
                .unwrap(),
            ("break", Window::EncounterIce) if g.side == Runner => offers
                .into_iter()
                .find(|a| matches!(a,Action::Encounter(Choice::Break{uid,..})if *uid==source()))
                .unwrap(),
            ("steal", Window::Access) => Action::Encounter(Choice::Steal),
            ("pay-grip", Window::Access) => offers
                .into_iter()
                .find(|a| matches!(a, Action::Encounter(Choice::TrashWithGrip { .. })))
                .unwrap(),
            (_, Window::JackOut) => break,
            _ if offers.contains(&Action::Continue) => Action::Continue,
            _ => break,
        };
        g.apply(action).unwrap();
    }
    g.generation = 0;
    g
}

pub(super) fn pump(mut g: Game, seed: &str, cp: &Checkpoint<'_>, record: &Value) -> Game {
    let lookup = |uid: &str| cp.runtime.pieces.iter().position(|p| p.uid == uid).unwrap() as u32;
    let subs = cp
        .root
        .get("run")
        .unwrap()
        .get("subs")
        .unwrap()
        .as_array()
        .unwrap();
    let printed = subs
        .iter()
        .map(|r| {
            let [id, row] = r.get("instruction").unwrap().as_array().unwrap() else {
                panic!()
            };
            instructions::Address::Printed(id.as_str().unwrap(), row.as_i64().unwrap())
        })
        .collect::<Vec<_>>();
    instructions::restore_run(&mut g, seed, &record["route"], &printed, lookup);
    let r = g.run.as_ref().unwrap();
    let event = r.source.unwrap();
    let ice = g.uid(r.ice.unwrap());
    let plan = cp
        .runtime
        .resolution
        .active
        .iter()
        .find(|f| f.progress.get("pumpCost").is_some())
        .unwrap();
    let target = physical_copy(cp, plan.progress.get("p").unwrap());
    let remaining = plan.progress.get("pending").unwrap().as_array().unwrap();
    let targets: Vec<usize> = serde_json::from_value(record["remaining"].clone()).unwrap();
    assert_eq!(remaining.len(), targets.len());
    let fee = plan.progress.get("pumpCost").unwrap().as_i64().unwrap() as i16;
    g.phase = Phase::Run;
    g.side = Runner;
    g.passed = false;
    let played = g
        .runner
        .resolving
        .iter_mut()
        .find(|p| p.uid == event)
        .unwrap();
    let [Effect::StartRun(spec)] = definition(played.id).unwrap().play else {
        panic!()
    };
    played.credits += fee;
    assert_eq!(played.credits, spec.credits);
    let mut image = json!(r);
    image["spec"] = json!(spec);
    g.run = Some(serde_json::from_value(image).unwrap());
    let pump = g.actions().into_iter().find(|a| {
        matches!(a,Action::Encounter(Choice::Pump{uid,cost,..}) if *uid==target && *cost==fee)
    }).expect("original boost and recorded price");
    g.apply_break(pump, &ice, targets).unwrap();
    g.generation = 0;
    g
}

pub(super) fn theft(mut g: Game, seed: &str, cp: &Checkpoint<'_>, record: &Value) -> Game {
    let frame = cp
        .runtime
        .resolution
        .active
        .iter()
        .find(|f| f.progress.get("step").is_some())
        .unwrap();
    assert_eq!(
        frame.progress.get("method").unwrap().as_str(),
        Some("steal")
    );
    let agenda = physical_copy(cp, frame.progress.get("p").unwrap());
    let step = frame.progress.get("step").unwrap();
    let r = g.run.as_mut().unwrap();
    let server = r.server.clone();
    let mut state = json!(r);
    instructions::open_breach(&mut state);
    state["breached_target"] = json!(true);
    state["actual_accesses"] = json!(1);
    state["remaining"] = step
        .get("breach")
        .unwrap()
        .get("remaining")
        .unwrap()
        .to_json();
    state["visited"] = instructions::single_visit(cp, agenda);
    *r = serde_json::from_value(state).unwrap();
    r.fixture_effects().stolen = true;
    r.breach.access = Some(agenda);
    r.breach.index = 1;
    g.phase = Phase::Run;
    g.side = Runner;
    g.passed = false;
    g.this_turn.breached.push(server.clone());
    g.this_turn.successful.push(server.clone());
    let (source, owner, effect) = if record["early"] == "include" {
        let uid = physical_copy(cp, cp.runtime.resolution.selection.get("p").unwrap());
        (
            uid,
            Runner,
            Effect::Corp(CorpEffect::SelectCards(
                trace7_rules::cards::Selection::IncludeInBreach,
            )),
        )
    } else {
        let uid = g.server(&server).unwrap().root[0].uid;
        let effects =
            instructions::Body::Trigger(Event::StolenFromServer).effects(&g, uid, Some(agenda));
        assert_eq!(effects.len(), 1);
        (uid, Corp, effects[0])
    };
    g = instructions::pending(g, seed, vec![Task::CloseAccess(agenda)]);
    g.ask(owner, Corp, source, effect).unwrap();
    if record["early"] == "install" {
        g.apply(Action::Answer(true)).unwrap();
        g.generation = 0;
    }
    g
}

/// Each partial answer must bind to the chosen row and the original paid
/// breaker. Equivalent labels and the eventual fully broken ice are insufficient.
pub(super) fn verify_pick(game: &ManualMatch, rows: &Value, step: &Value) {
    let g = game.trusted_game();
    let r = g.run.as_ref().expect("encounter still active");
    let mut rig = g.rig.iter().filter(|p| p.id.name() == step["breaker"]);
    let breaker = rig.next().unwrap().uid;
    assert!(
        rig.next().is_none(),
        "fixture requires a unique installed breaker"
    );
    assert_eq!(step["credits"], g.runner.credits);
    let expected = rows.as_array().unwrap();
    assert_eq!(r.subs.len(), expected.len());
    for (i, row) in r.subs.iter().enumerate() {
        let selected = expected[i].as_bool().unwrap();
        assert_eq!(row.broken, selected);
        assert_eq!(row.by, selected.then_some(breaker));
        assert!(!row.fired);
        assert_eq!(
            game.menu(Runner)
                .contains(&Action::Encounter(Choice::Sub(i))),
            !selected
        );
    }
}
