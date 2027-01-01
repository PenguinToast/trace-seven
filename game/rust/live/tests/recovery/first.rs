//! Frozen isolated choices where one selection interrupts another effect.
use super::{
    Aliases, Game, ManualMatch, Phase, Piece, Value, continuations::physical_copy, instructions,
    json,
};
use trace7_archive::Position;
use trace7_live::Checkpoint;
use trace7_rules::{
    Effect,
    Side::{Corp, Runner},
    Uid,
    cards::selection::{RunnerPile, StackChoice},
    cards::{CorpEffect, Orders, Selection, ice::Penalty},
    definition,
    effects::Task,
    run::{Choice, Window},
    runner::Pending,
};

#[path = "first/question.rs"]
mod question;
#[path = "first/run.rs"]
mod run;
#[path = "first/stack.rs"]
mod stack;

/// The semantic address of the interrupted instruction. Handles in the
/// historical menu refer to copies, including copies now in hidden zones.
struct Question<'a> {
    archive: &'a Checkpoint<'a>,
    spec: &'a Value,
    actor: trace7_rules::Side,
    source: Uid,
    instruction: &'a str,
}

impl Question<'_> {
    fn lookup(&self, name: &str) -> Uid {
        uid(self.archive, name)
    }

    fn pick(&self, key: &str) -> Uid {
        let selected = &self.archive.runtime.resolution.selection;
        physical_copy(self.archive, selected.get(key).unwrap())
    }
}

fn uid(archive: &Checkpoint<'_>, name: &str) -> Uid {
    archive
        .runtime
        .pieces
        .iter()
        .position(|p| p.uid == name)
        .unwrap() as Uid
}

/// A hosted card awaiting an instruction is part of the legacy "other"
/// pile. Restore its installation and its physical owner before re-entering
/// the instruction. The material check includes every copy, host and counter.
fn hosts(g: &mut Game) {
    for p in [&mut g.corp, &mut g.runner] {
        g.hosted
            .extend(p.resolving.extract_if(.., |c| c.host.is_some()));
    }
}

fn runner(g: &mut Game, question: Pending) {
    let mut state = json!(g.runner_state);
    assert!(state["return_to"].is_null());
    state["return_to"] = json!([g.phase, g.side]);
    g.runner_state = serde_json::from_value(state).unwrap();
    assert!(g.runner_pending.replace(question).is_none());
    g.side = Runner;
    g.phase = Phase::Runner;
}

pub(super) fn resume(
    mut g: Game,
    seed: &str,
    pos: &Position,
    record: &Value,
    _aliases: &Aliases,
) -> ManualMatch {
    let archive = Checkpoint::load(pos).unwrap();
    let selection = &archive.runtime.resolution.selection;
    let pick = |key: &str| physical_copy(&archive, selection.get(key).unwrap());
    let spec = &record["first"];
    let instruction = spec["instruction"].as_str().unwrap();

    let lookup = |name: &str| uid(&archive, name);
    hosts(&mut g);
    g.manual_windows = [true; 2];
    if let Some(chosen) = spec["designated"].as_array() {
        for pair in chosen {
            g.runner_state.designated.push((
                lookup(pair[0].as_str().unwrap()),
                pair[1].as_str().unwrap().to_owned(),
            ));
        }
    }
    if instruction == "standalone-trace" {
        let corp = spec["corp"].as_i64().unwrap() as i16;
        let runner = spec["runner"].as_i64().unwrap() as i16;
        g.corp.credits += corp;
        g.runner.credits += runner;
        let mut match_ = super::standalone::fire(g, pos);
        for (side, n) in [(Corp, corp), (Runner, runner)] {
            let index = match_
                .menu(side)
                .iter()
                .position(|a| a == &trace7_rules::Action::Bid(n))
                .unwrap();
            match_.apply(side, match_.revision(), index).unwrap();
        }
        let mut g = match_.trusted_game().clone();
        g.generation = 0;
        return ManualMatch::opened(g);
    }
    if instruction == "held" {
        return instructions::resume(g, seed, pos, record);
    }
    if instruction == "gained-virus" {
        let mut state = json!(g.runner_state);
        state["gained_virus"] = json!(
            archive
                .runtime
                .pieces
                .iter()
                .filter(|p| archive
                    .runtime
                    .pieces
                    .marks(p)
                    .and_then(|m| m.get("gainedVirus"))
                    .and_then(trace7_archive::Node::as_i64)
                    == Some(g.serial.into()))
                .map(|p| lookup(p.uid))
                .collect::<Vec<_>>()
        );
        g.runner_state = serde_json::from_value(state).unwrap();
        return instructions::resume(g, seed, pos, record);
    }

    if let Some(route) = record.get("route") {
        if record.get("firstMigrate").is_some() {
            assert!(g.run.take().is_some())
        }
        run::restore(&mut g, seed, &archive, spec, route);
    }
    if instruction == "inspect-grip" {
        g.phase = Phase::Response;
        g.side = g.active;
        g.passed = true;
        let count = archive
            .root
            .get("flags")
            .unwrap()
            .get("damage:net")
            .unwrap()
            .as_i64()
            .unwrap();
        assert_eq!(count, 2);
        g.damage(
            usize::try_from(count).unwrap(),
            trace7_rules::cards::behavior::Damage::Net,
        )
        .unwrap();
        if g.prompt.is_none() && g.phase == Phase::Response {
            g.apply(trace7_rules::Action::Continue).unwrap();
        }
        if spec["accepted"] == true {
            g.apply(trace7_rules::Action::Answer(true)).unwrap()
        }
        g.generation = 0;
        return ManualMatch::opened(g);
    }
    let source = spec["source"]
        .as_str()
        .map(lookup)
        .unwrap_or_else(|| pick("p"));

    let question = Question {
        archive: &archive,
        spec,
        actor: serde_json::from_value(record["actor"].clone()).unwrap(),
        source,
        instruction,
    };
    let stack = question.pending(&mut g);
    g = instructions::pending(g, seed, stack);
    g.phase = Phase::Response;
    g.side = g.active;
    g.passed = true;
    if spec["parent"] == "run" {
        g.phase = Phase::Run;
        g.side = Runner;
        g.passed = false;
    }

    question.open(&mut g);
    g.generation = 0;
    ManualMatch::opened(g)
}

pub(super) fn fact(g: &Game, names: &[String], source: &Piece, expected: &Value) -> Value {
    if let Some(copy) = expected.get("passed") {
        let r = g.run.as_ref().unwrap();
        let uid = r.ice.unwrap();
        let site = g.server(&r.server).unwrap();
        let index = site.ice.iter().position(|p| p.uid == uid).unwrap();
        assert_eq!(r.phase, Window::JackOut);
        assert_eq!(names[uid as usize], copy.as_str().unwrap());
        assert_eq!(r.position, index + 1);
        return json!({"passed":names[uid as usize],"inside":index});
    }
    if expected.get("breach").is_some() {
        let r = g.run.as_ref().unwrap();
        assert!(r.is_interruption());
        return json!({"breach":[r.server,r.position,r.credits]});
    }
    if let Some(pair) = expected.get("host") {
        let program = names.iter().position(|name| name == &pair[0]).unwrap();
        let mounted = g.piece(program as Uid).unwrap();
        assert!(g.rig.iter().any(|p| p.uid == mounted.uid));
        assert_ne!(source.uid, mounted.uid);
        return json!({"host":[names[program],names[mounted.host.unwrap()as usize]]});
    }
    panic!("unhandled isolated choice fact {expected}")
}
/// Hosted Corp installs occupied the archived "other" pile, but
/// native installs retain a server slot alongside their physical host.
pub(super) fn migrate(g: &mut Game, spec: &Value, aliases: &Aliases) {
    if let Some(copy) = spec["hosted"].as_str() {
        let index = g
            .corp
            .resolving
            .iter()
            .position(|p| aliases.get(&g.handle(p)).is_some_and(|s| s == copy))
            .unwrap();
        let p = g.corp.resolving.remove(index);
        let host = p.host.unwrap();
        let server = g
            .servers
            .iter_mut()
            .find(|s| s.root.iter().any(|q| q.uid == host))
            .unwrap();
        assert_eq!(server.id, spec["server"]);
        server.root.push(p);
        if let Some(route) = spec["route"].as_array() {
            let mut setup = g.clone();
            trace7_rules::run::start(
                &mut setup,
                route[0].as_str().unwrap(),
                None,
                trace7_rules::cards::Run::ANY,
            )
            .unwrap();
            let mut run = setup.run.unwrap();
            run.position = route[1].as_u64().unwrap() as usize;
            run.credits = route[2].as_i64().unwrap() as i16;
            g.run = Some(run)
        }
        return;
    }
    panic!("unknown migration {spec}");
}

pub(super) fn verify(g: &Game, names: &[String], fork: &Value) -> bool {
    let Some(expected) = fork.get("first") else {
        return false;
    };
    if let Some(name) = expected["derezzed"].as_str() {
        let r = g.run.as_ref().unwrap();
        let ice = names.iter().position(|n| n == name).unwrap() as Uid;
        assert_eq!(r.phase, Window::Displaced);
        assert!(!g.piece(ice).unwrap().rezzed);
        return true;
    }
    if let Some(trace) = expected.get("trace") {
        let Effect::Trace(bid) = g.prompt.unwrap().effect else {
            panic!("missing post-interrupt trace")
        };
        assert_eq!(trace, &json!(bid.base));
        return true;
    }
    assert_eq!(&json!([g.side, g.phase_name()]), expected);
    true
}

pub(super) fn settle(child: &mut ManualMatch, fork: &Value) {
    if fork["firstSettle"] == "public-archives" {
        let g = child.trusted_game();
        let r = g.run.as_ref().expect("a remaining access");
        assert_eq!(r.server, "archives");
        let done = fork["next"].is_null();
        assert_eq!(g.corp.discard.len(), if done { 1 } else { 2 });
        let card = g.piece(r.breach.access.unwrap()).unwrap();
        assert!(card.faceup && g.corp.discard.iter().any(|p| p.uid == card.uid));
        assert!(g.before_archives_access(card.uid).next().is_none());
        assert_eq!(
            child.menu(Runner),
            &[trace7_rules::Action::Encounter(Choice::Leave)]
        );
        child.apply(Runner, child.revision(), 0).unwrap();
        assert_eq!(child.trusted_game().run.is_none(), done);
        return;
    }
    assert_eq!(fork["firstSettle"], "install");

    let actions = child.menu(Corp);
    let [trace7_rules::Action::Install { uid, .. }] = actions else {
        panic!("expected one destination, got {actions:?}")
    };
    assert_eq!(
        child.trusted_game().piece(*uid).unwrap().id.name(),
        fork["soleDestinationId"]
    );
    child.apply_automatic(Corp, child.revision(), 0).unwrap();
}

/// Helium-3 Deposit used to place counters on a scored agenda. The choice
/// was never accepted here. Refresh its eligibility under the current rule.
/// In the sibling checkpoint the selection was accepted, so the original
/// copy is still the target of the amount selection.
pub(super) fn obsolete(g: Game, seed: &str, pos: &Position, record: &Value) {
    assert_eq!(record["owner"], "helium_3_deposit/powered-card");
    let old = &record["actions"];
    assert_eq!(old.as_array().unwrap().len(), 2);
    assert_eq!(old[0]["id"], "labyrinthine_servers");
    assert_eq!(old[1], json!({"kind":"choice","mode":"decline"}));
    let archive = Checkpoint::load(pos).unwrap();
    let target = archive
        .runtime
        .pieces
        .iter()
        .position(|p| p.uid == old[0]["card"].as_str().unwrap())
        .unwrap() as Uid;
    assert!(g.corp.scored.iter().any(|p| p.uid == target && p.power > 0));
    let before = super::material(&g);
    let settled = instructions::resume(g, seed, pos, record);
    let (reloaded, _) = super::reload(&settled, seed, "uncommitted-award", 0, None);
    for match_ in [&settled, &reloaded] {
        let g = match_.trusted_game();
        assert_eq!(super::material(g), before);
        assert!(g.prompt.is_none());
        assert!(!g.actions().contains(&trace7_rules::Action::Select(target)));
        assert!(
            g.clone()
                .apply(trace7_rules::Action::Select(target))
                .is_err()
        );
    }
}
#[test]
fn bypasses_breaks_and_encounter_costs_keep_the_live_ice_and_grant() {
    super::verify_group(include_str!("first-encounters.json"), 25);
}

#[test]
fn breaches_replacements_and_single_accesses_keep_their_subject() {
    super::verify_group(include_str!("first-access.json"), 15);
}

#[test]
fn installs_held_copies_and_movement_preserve_origins_and_continuations() {
    super::verify_group(include_str!("first-install.json"), 23);
}

#[test]
fn costs_counters_and_trace_interrupts_keep_paid_effects() {
    super::verify_group(include_str!("first-effects.json"), 21);
}

#[test]
fn search_shuffle_and_play_interruption_retain_copy_and_rng_order() {
    super::verify_group(include_str!("first-piles.json"), 14);
}
