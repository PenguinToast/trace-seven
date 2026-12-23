//! A reaction returns to the interrupted action's priority after the active
//! task. Only the unfinished tail belongs on the restored stack.
use super::*;
use trace7_rules::cards::behavior::Damage;

fn resume_priority(g: &mut Game) {
    g.passed = false;
    if let Some(prompt) = &mut g.prompt {
        let mut fields = json!(prompt);
        fields["priority"] = json!(g.active);
        fields["resume"] = json!(Phase::Response);
        *prompt = serde_json::from_value(fields).unwrap();
    } else {
        assert!(g.runner_pending.is_some());
        let mut fields = json!(g.runner_state);
        fields["return_to"] = json!([Phase::Response, g.active]);
        g.runner_state = serde_json::from_value(fields).unwrap();
    }
}

fn apply(source: u32, effect: Effect, event: Option<Event>) -> Task {
    Task::Apply {
        source,
        owner: Corp,
        event,
        subject: None,
        sibling: None,
        effect,
    }
}

pub(super) fn resume(mut g: Game, cp: &Checkpoint<'_>, seed: &str, kind: &str) -> Game {
    resume_priority(&mut g);
    if kind == "live" {
        return g;
    }
    let mut state = json!(g);
    let mut stack = state["queue"]
        .get("pending")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let progress = |field| {
        cp.runtime
            .resolution
            .active
            .iter()
            .find_map(|f| f.progress.get(field))
    };
    let selected = |field| physical_copy(cp, cp.runtime.resolution.selection.get(field).unwrap());
    match kind {
        "action-end" => stack.insert(0, json!({"task":Task::BeginDiscard})),
        "mandate" => {
            let source = selected("p");
            let effects =
                instructions::Body::Trigger(Event::FirstMandate).effects(&g, source, None);
            assert!(
                cp.root
                    .get("flags")
                    .unwrap()
                    .get("mandates")
                    .unwrap()
                    .as_i64()
                    .unwrap()
                    > 0
            );
            state["played_mandate"] = json!(g.serial);
            assert!(stack[0]["task"]["FinishPlay"].is_object());
            for effect in effects {
                stack.insert(
                    1,
                    json!({"task":apply(source,effect,Some(Event::FirstMandate))}),
                );
            }
        }
        "place" => {
            let uid = physical_copy(cp, progress("target").unwrap());
            let task = Task::AdvanceInstalled { uid, counters: 1 };
            stack.push(json!({"task":task}));
        }
        "damage" => {
            let amount =
                progress("amount").map_or(2, |n| u16::try_from(n.as_i64().unwrap()).unwrap());
            let task = apply(selected("t"), Effect::Damage(Damage::Net, amount), None);
            stack.push(json!({"task":task}));
        }
        "gain" => {
            let source = g.corp.identity.uid;
            let effects = instructions::Body::Ability(0).effects(&g, source, None);
            let [effect] = effects.as_slice() else {
                panic!("expected the identity's one paid effect")
            };
            stack.push(json!({"task":apply(source,*effect,None)}));
        }
        _ => unreachable!(),
    }
    state["queue"]["pending"] = Value::Array(stack);
    let mut restored: Game = serde_json::from_value(state).unwrap();
    restored.bind(seed, [&g.formats[0], &g.formats[1]]).unwrap();
    restored
}
