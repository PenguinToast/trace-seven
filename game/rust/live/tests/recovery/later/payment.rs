//! Check the old payment receipts independently of the current
//! presentation of a reserved card or of a required additional cost.
use super::{
    Action, Corp, Game, ManualMatch, Pending, Phase, Runner, Task, Value, instructions, json,
};
// A selected resource is now a cost. Release 183 allowed another resource
// to intercept that cost, retaining the target and charging credits too.
// Authenticate the recorded paths and check each legal current payment.
pub(in super::super) fn retired(
    mut g: Game,
    seed: &str,
    record: &Value,
    fixture: &Value,
    case: &Value,
    before: Value,
    names: &[String],
) {
    use super::super::{knowledge, material, orders, reload, same, snapshot};
    assert_eq!(record["index"], 1127);
    let paths = record["paths"].as_array().unwrap();
    assert_eq!(paths.len(), 2);
    for (n, path) in paths.iter().enumerate() {
        let steps = path.as_array().unwrap();
        let expected = &case["expected"]["answers"][n];
        assert_eq!(steps.len(), expected.as_array().unwrap().len());
        for (j, step) in steps.iter().enumerate() {
            assert_eq!(step["token"], fixture["paths"][n][j]);
            assert_eq!(step["receipt"], expected[j]);
        }
    }
    assert_eq!(paths[0][0]["delta"], json!({}));
    assert_eq!(paths[0][0]["next"][0], "runner");
    assert_eq!(paths[0][0]["next"][1], "choice");
    let [op] = g.corp.resolving.as_slice() else {
        panic!("expected one operation")
    };
    let source = op.uid;
    let [effect] = trace7_rules::definition(op.id).unwrap().play else {
        unreachable!()
    };
    let effect = *effect;
    g.phase = Phase::Response;
    g.side = Corp;
    g.passed = true;
    g = instructions::pending(
        g,
        seed,
        vec![Task::FinishPlay {
            owner: Corp,
            source,
            remove_after: None,
        }],
    );
    g.effects(Corp, source, &[effect]).unwrap();
    g.apply(Action::Continue).unwrap();
    g.generation = 0;
    let game = ManualMatch::opened(g);
    let key = format!("payment-{}", record["index"]);
    let (cold, parent) = reload(&game, seed, &key, 0, None);
    same(&before, &material(cold.trusted_game()), "before payment");
    let menu = orders(
        &cold,
        &snapshot::current_aliases(cold.trusted_game(), names),
        &record["actions"],
    );
    assert_eq!(menu.len(), 3);
    for (pick, index) in menu.into_iter().enumerate() {
        let mut fork = cold.clone();
        fork.apply(Runner, fork.revision(), index).unwrap();
        super::super::settle(&mut fork);
        let (resumed, _) = reload(&fork, seed, &key, 1, Some(&parent));
        let game = resumed.trusted_game();
        assert_eq!(game.phase, Phase::Action);
        assert_eq!(game.side, Corp);
        let mut expected = before.clone();
        expected
            .as_object_mut()
            .unwrap()
            .extend(paths[1][0]["delta"].as_object().unwrap().clone());
        if pick != 2 {
            let row = &record["actions"][pick];
            let target = &cold.trusted_game().rig[pick];
            assert_eq!(target.id.name(), row["id"]);
            assert_eq!(names[target.uid as usize], row["card"]);
            expected["runner"] = before["runner"].clone();
            expected["rig"].as_array_mut().unwrap().remove(pick);
            expected["runner.discard"]
                .as_array_mut()
                .unwrap()
                .push(row["id"].clone());
            assert_eq!(game.runner.discard.last().unwrap().uid, target.uid);
        }
        same(&expected, &material(game), "settled resource cost");
        assert_eq!(
            knowledge::information(game, &snapshot::current_aliases(game, names)),
            paths[1][0]["information"]
        );
    }
}

/// The old hand included the committed copy until payment. It is held by
/// the current consent or continuation and cannot be paid a second time.
pub(in super::super) fn reserved(
    mut before: Value,
    g: &Game,
    names: &[String],
    record: &Value,
) -> Value {
    let uid = record["reservedGrip"].as_str().unwrap();
    let incoming = if let Some(Pending::DiscountCost(cost)) = &g.runner_pending {
        cost.incoming.clone()
    } else {
        let state = json!(g);
        let mut held = state["queue"]["pending"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|entry| {
                let task: Task = serde_json::from_value(entry["task"].clone()).unwrap();
                match task {
                    Task::RunnerAfter(trace7_rules::runner::After::DiscountCost(cost)) => {
                        Some(cost.incoming)
                    }
                    _ => None,
                }
            });
        let card = held.next().unwrap();
        assert!(held.next().is_none());
        card
    };
    assert_eq!(names[incoming.uid as usize], uid);
    assert!(!g.runner.hand.iter().any(|p| p.uid == incoming.uid));
    let index = record["gripIndex"].as_u64().unwrap() as usize;
    let print = before["runner.hand"].as_array_mut().unwrap().remove(index);
    assert_eq!(print, incoming.id.name());
    before
}

/// The recorded payment chose the last grip card automatically. The native
/// decision keeps the final selection explicit even when only one remains.
pub(in super::super) fn settle(child: &mut ManualMatch, fork: &Value) {
    let [Action::Select(uid)] = child.menu(Runner) else {
        panic!("expected one remaining trash target")
    };
    let g = child.trusted_game();
    let p = g.runner.hand.iter().find(|p| p.uid == *uid).unwrap();
    assert_eq!(uid, &p.uid);
    assert_eq!(p.id.name(), fork["laterSettle"]["lastTrash"]);
    child.apply(Runner, child.revision(), 0).unwrap();
}
