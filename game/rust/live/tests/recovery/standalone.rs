//! A standalone firing can occur inside a run or entirely outside one.
//! The active archived cascade contains the exact printed instruction and
//! source copy. Follow that identity through the actual external-fire menu.
use super::{Action, Game, ManualMatch, Phase, Side};
use trace7_archive::{Node, Position, resolution::Owner};
use trace7_live::Checkpoint;
use trace7_rules::{
    Effect,
    cards::{CorpEffect, Run, Selection, behavior::Damage, ice::RowLabel},
    corp_extra::orders::Choice,
    run::{self, Window},
};

fn field<'a>(mut node: &'a Node, keys: &[&str]) -> &'a Node {
    for key in keys {
        node = node
            .get(key)
            .unwrap_or_else(|| panic!("missing archived field {key}"));
    }
    node
}

pub(super) fn instruction(root: &Node, source: &str, id_name: &str) -> usize {
    let [cascade] = field(root, &["cascades", "open"]).as_array().unwrap() else {
        panic!("nested cascade")
    };
    assert_eq!(field(cascade, &["ice", "uid"]).as_str(), Some(source));
    assert_eq!(cascade.get("standalone").unwrap().as_bool(), Some(true));
    let [row] = cascade.get("rows").unwrap().as_array().unwrap() else {
        panic!("standalone must fire one row")
    };
    let [id, number] = field(row, &["instruction", "$subroutine"])
        .as_array()
        .unwrap()
    else {
        panic!("unsupported row")
    };
    assert_eq!(id.as_str().unwrap(), id_name);
    usize::try_from(number.as_i64().unwrap() - 1).unwrap()
}

pub(super) fn fire(mut g: Game, pos: &Position) -> ManualMatch {
    let saved = Checkpoint::load(pos).unwrap();
    let [frame] = saved.runtime.resolution.active.as_slice() else {
        panic!("nested run")
    };
    assert!(frame.owner == Owner::Mechanic("subroutine"));
    let key = field(frame.progress.get("standaloneIce").unwrap(), &["$piece"])
        .as_str()
        .unwrap();
    let uid = saved
        .runtime
        .pieces
        .iter()
        .position(|p| p.key == key)
        .unwrap() as u32;
    let source = saved.runtime.pieces.piece(key).unwrap();
    let root = saved.root;
    let printed = instruction(root, source.uid, g.piece(uid).unwrap().id.name());
    g.manual_windows = [true; 2];
    if let Some(r) = root.get("run") {
        assert_eq!(r.get("phase").unwrap().as_str(), Some("encounter-ice"));
        assert_eq!(r.get("ice").unwrap().as_str(), Some(key));
        assert!(r.get("subs").unwrap().as_array().unwrap().is_empty());
        let server = r.get("server").unwrap().as_str().unwrap();
        run::start(&mut g, server, None, Run::ANY).unwrap();
        let active = g.run.as_mut().unwrap();
        active.phase = Window::EncounterIce;
        active.ice = Some(uid);
        active.position = r
            .get("position")
            .unwrap()
            .as_i64()
            .unwrap()
            .try_into()
            .unwrap();
        g.phase = Phase::Run;
        g.side = Side::Runner;
        g.passed = false;
    }
    let index = run::live_subroutines(&g, g.piece(uid).unwrap())
        .position(|s| matches!(s.label, RowLabel::Printed(i) if i == printed))
        .unwrap();
    let selection = Effect::Corp(CorpEffect::SelectCards(Selection::FireIce));
    g.ask(Side::Corp, Side::Corp, uid, selection).unwrap();
    let mut game = ManualMatch::opened(g);
    let action = Action::CorpChoice(Choice::Subroutine(index.try_into().unwrap()));
    let at = game
        .menu(Side::Corp)
        .iter()
        .position(|a| a == &action)
        .unwrap();
    game.apply(Side::Corp, game.revision(), at).unwrap();
    game
}

fn hit(saved: &Checkpoint<'_>) -> (Damage, usize) {
    let [.., damage, question] = saved.runtime.resolution.active.as_slice() else {
        panic!("missing damage window")
    };
    assert!(damage.owner == Owner::Mechanic("damage"));
    assert!(question.owner == Owner::Mechanic("damage-prevention"));
    let kind = match damage.progress.get("type").unwrap().as_str().unwrap() {
        "meat" => Damage::Meat,
        "net" => Damage::Net,
        "core" => Damage::Core,
        _ => panic!("unknown damage"),
    };
    let amount = question
        .progress
        .get("before")
        .unwrap()
        .as_i64()
        .unwrap()
        .try_into()
        .unwrap();
    (kind, amount)
}

pub(super) fn prevent(mut g: Game, pos: &Position) -> ManualMatch {
    let saved = Checkpoint::load(pos).unwrap();
    let (kind, amount) = hit(&saved);
    g.manual_windows = [true; 2];
    g.damage(amount, kind).unwrap();
    ManualMatch::opened(g)
}

/// Restore the incoming amount before the recorded preventer has answered.
/// A direct access retains its actual source and resumes that access.
pub(super) fn protection(
    mut g: Game,
    saved: &Checkpoint<'_>,
    stage: super::instructions::Stage,
    seed: &str,
) -> ManualMatch {
    use super::{
        instructions::{Parent, pending},
        json,
    };
    use trace7_rules::{Event, effects::Task};
    let [.., outer, question] = saved.runtime.resolution.active.as_slice() else {
        panic!("missing protection window")
    };
    g.manual_windows = [true; 2];
    g.phase = Phase::Response;
    g.passed = true;
    if outer.owner == Owner::Mechanic("tag") {
        assert!(question.owner == Owner::Mechanic("trigger"));
        assert_eq!(
            question.progress.get("event").unwrap().as_str(),
            Some("beforeTag")
        );
        let amount = field(saved.root, &["flags", "incomingTags"])
            .as_i64()
            .unwrap()
            .try_into()
            .unwrap();
        g.tag(amount).unwrap();
    } else {
        let (kind, amount) = hit(saved);
        if stage.parent == Some(Parent::Access) {
            let target = g.run.as_ref().unwrap().breach.access.unwrap();
            let effect = Effect::Damage(kind, amount.try_into().unwrap());
            let task = Task::Apply {
                owner: Side::Corp,
                source: target,
                subject: None,
                event: Some(Event::Accessed),
                sibling: None,
                effect,
            };
            g = pending(g, seed, vec![task]);
            g.apply(Action::Continue).unwrap();
            let p = g.prevention.as_mut().unwrap();
            let mut info = json!(p);
            info["resume"] = json!(Phase::Run);
            info["side"] = json!(Side::Runner);
            *p = serde_json::from_value(info).unwrap();
        } else {
            g.damage(amount, kind).unwrap();
        }
    }
    if g.phase == Phase::Response && g.actions().contains(&Action::Continue) {
        g.apply(Action::Continue).unwrap();
    }
    for a in stage.prior {
        g.apply(a).unwrap()
    }
    g.generation = 0;
    ManualMatch::opened(g)
}
