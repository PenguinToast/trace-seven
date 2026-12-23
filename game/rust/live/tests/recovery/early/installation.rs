//! Installation costs and searches can suspend one another. The physical
//! piles are already at the decision boundary. Queue only unfinished work.
use super::*;
use trace7_rules::{Location, cards::RunnerEffect, runner::After};

fn source(cp: &Checkpoint<'_>) -> u32 {
    let p = cp
        .runtime
        .resolution
        .active
        .first()
        .unwrap()
        .progress
        .get("p")
        .unwrap();
    physical_copy(cp, p)
}

fn finish(source: u32) -> Task {
    Task::FinishPlay {
        owner: Runner,
        source,
        remove_after: None,
    }
}

pub(super) fn event(mut g: Game, cp: &Checkpoint<'_>, seed: &str, mode: &str) -> Game {
    let source = source(cp);
    let event = g.runner.resolving.iter().find(|p| p.uid == source).unwrap();
    let play = definition(event.id).unwrap().play;
    let sel = &cp.runtime.resolution.selection;
    let mut tasks = vec![finish(source)];
    if mode == "over" {
        let printed = g.runner.hand.last().unwrap().id.card().cost.unwrap();
        let task = Task::AnnouncePlay {
            card: event.into(),
            from: Location::Hand,
            remove_after: None,
            discount: None,
            quoted: Vec::new(),
            payment: Some(trace7_rules::cards::payment::Payment::Return { printed }),
        };
        g = instructions::pending(g, seed, vec![task]);
        g.phase = Phase::Response;
        g.side = Runner;
        g.runner_pending = Some(Pending::OverMemory {
            phase: g.phase,
            side: g.side,
            selected: vec![],
        });
        g.phase = Phase::Runner;
        return g;
    }
    if mode == "toll" {
        let [Effect::StartRun(spec)] = play else {
            panic!()
        };
        let site = sel
            .get("site")
            .unwrap()
            .get("$server")
            .unwrap()
            .as_str()
            .unwrap();
        g = instructions::pending(g, seed, tasks);
        g.phase = Phase::Response;
        g.side = Runner;
        interrupt(
            &mut g,
            Pending::RunToll {
                source,
                spec: *spec,
                server: site.into(),
            },
        );
        return g;
    }
    assert_eq!(mode, "aside");
    let [Effect::Aside(trace7_rules::cards::selection::Aside::FromTop(n))] = play else {
        panic!()
    };
    let set = sel.get("set").unwrap().as_array().unwrap();
    assert_eq!(set.len(), usize::from(*n));
    for p in set.iter().rev() {
        let id = physical_copy(cp, p);
        let slot = g.corp.resolving.iter().position(|p| p.uid == id).unwrap();
        g.corp.deck.insert(0, g.corp.resolving.remove(slot));
    }
    tasks.push(Task::Apply {
        owner: Runner,
        source,
        subject: None,
        event: None,
        sibling: None,
        effect: play[0],
    });
    g = instructions::pending(g, seed, tasks);
    g.phase = Phase::Response;
    g.passed = false;
    g.apply(Action::Continue).unwrap();
    g.generation = 0;
    g
}

pub(super) fn reserve(g: &mut Game, cp: &Checkpoint<'_>) {
    let sel = &cp.runtime.resolution.selection;
    for card in sel
        .get("setAside")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .rev()
    {
        let id = physical_copy(cp, card);
        let slot = g.runner.resolving.iter().position(|p| p.uid == id).unwrap();
        g.runner.deck.insert(0, g.runner.resolving.remove(slot));
    }
}

pub(super) fn heap(g: Game, cp: &Checkpoint<'_>, seed: &str) -> Game {
    let source = source(cp);
    let play = definition(g.piece(source).unwrap().id).unwrap().play;
    let [Effect::TrashStackAndInstall { count, discount }] = play else {
        panic!()
    };
    let set = cp
        .runtime
        .resolution
        .active
        .iter()
        .find_map(|f| f.progress.get("set"))
        .unwrap()
        .as_array()
        .unwrap();
    assert_eq!(*count as usize, set.len());
    let candidates = set.iter().map(|p| physical_copy(cp, p)).collect();
    let mut state = json!(g);
    let pending = state["queue"]["pending"].as_array_mut().unwrap();
    assert!(pending[0]["task"]["FinishPlay"].is_object());
    pending.insert(
        1,
        json!({"task":Task::InstallFromTrash{source,candidates,discount:*discount}}),
    );
    let mut restored: Game = serde_json::from_value(state).unwrap();
    restored.bind(seed, [&g.formats[0], &g.formats[1]]).unwrap();
    restored
}

pub(super) fn replacement(g: Game, cp: &Checkpoint<'_>, seed: &str) -> Game {
    let frame = cp
        .runtime
        .resolution
        .active
        .iter()
        .find(|f| f.progress.get("old").is_some())
        .unwrap();
    let source = physical_copy(cp, frame.progress.get("p").unwrap());
    let old = physical_copy(cp, frame.progress.get("old").unwrap());
    let old = g.runner.discard.iter().find(|p| p.uid == old).unwrap();
    let effects = instructions::Body::Trigger(Event::FirstSuccessfulRun).effects(&g, source, None);
    let [Effect::Runner(RunnerEffect::ReplaceFromStack { discount })] = effects.as_slice() else {
        panic!()
    };
    let task = Task::RunnerAfter(After::ReplaceFromStack {
        source,
        old: old.id,
        faceup: old.faceup,
        discount: *discount,
        searched: false,
    });
    let mut g = instructions::pending(g, seed, vec![task]);
    g.runner_pending = Some(Pending::OverMemory {
        phase: Phase::Run,
        side: Runner,
        selected: vec![],
    });
    g.side = Runner;
    g.phase = Phase::Runner;
    g
}
