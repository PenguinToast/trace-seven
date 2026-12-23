//! Counterpart of resourceBoard.ts. The scenario uses a real inventory and
//! both opening decisions. Every picker is sourced from the live seat menu.
use super::*;
use crate::{Deck, Game, Phase, Side, Uid, setup::Setup};

fn inventory(print: &str, base: &str, extra: impl IntoIterator<Item = crate::PrintId>) -> Deck {
    let mut copies = vec![id(base).unwrap(); 16];
    copies.extend(extra);
    Deck {
        identity: id(print).unwrap(),
        format: "starter".into(),
        copies,
    }
}

pub(super) fn deal(rig: &[&str], hand: &[&str], config: Value) -> Board {
    from_piles(rig, hand, config, "sure_gamble", "hedge_fund")
}

pub(super) fn from_piles(
    rig: &[&str],
    hand: &[&str],
    config: Value,
    stack: &str,
    rd: &str,
) -> Board {
    deal_as(rig, hand, config, stack, rd, None)
}

pub(in crate::test_support) fn deal_as(
    rig: &[&str],
    hand: &[&str],
    mut config: Value,
    stack: &str,
    rd: &str,
    identity: Option<&str>,
) -> Board {
    config["rig"] = json!(rig);
    config["runner"]["hand"] = json!(hand);
    if config["runner"]["credits"].is_null() {
        config["runner"]["credits"] = json!(20);
    }
    // Historical mission fixtures can start with a separate scored copy.
    // It never belongs to the shuffled list and fires no on-score abilities.
    let scored = config
        .get_mut("corp")
        .and_then(Value::as_object_mut)
        .and_then(|fields| fields.remove("scoredAgenda"));
    let setup: Setup = serde_json::from_value(config).unwrap();
    let base: Value = serde_json::from_str(include_str!("../../../../../data/decks.json")).unwrap();
    let corp = inventory(
        base["starter-corp"]["identity"].as_str().unwrap(),
        rd,
        setup
            .servers
            .iter()
            .flat_map(|s| s.root.iter().chain(&s.ice))
            .chain(&setup.corp.hand)
            .chain(&setup.corp.discard)
            .copied(),
    );
    let runner = inventory(
        base["starter-runner"]["identity"].as_str().unwrap(),
        stack,
        setup
            .rig
            .iter()
            .chain(&setup.runner.hand)
            .chain(&setup.runner.discard)
            .copied(),
    );
    // Install the identity before inventory initialization and the opening
    // draw. Several passives already apply before either player can keep.
    let mut decks = [corp, runner];
    if let Some(name) = identity {
        let print = id(name).unwrap();
        decks[print.card().side as usize].identity = print;
    }
    let mut g = Game::inventory("resources", decks, 5).unwrap();
    if let Some(name) = scored {
        let mut agenda = g.create_copy(id(name.as_str().unwrap()).unwrap()).unwrap();
        agenda.faceup = true;
        g.corp.points = agenda.id.card().points.unwrap();
        g.corp.scored.push(agenda);
    }
    setup.enqueue(&mut g);
    g.settle().unwrap();
    let mut b = Board::start(g, "resources".into());
    b.kind("keep");
    b.kind("keep");
    b
}

#[track_caller]
pub(in crate::test_support) fn until(b: &mut Board, stop: impl Fn(&Board) -> bool) {
    for _ in 0..60 {
        if stop(b) {
            return;
        }
        let m = b.offers();
        let i = if b.game.phase == Phase::Discard {
            m.len().checked_sub(1)
        } else if m.iter().any(|a| a["access"].is_string()) {
            m.iter().position(|a| a["access"] == "leave").or(Some(0))
        } else if !b.game.trigger_order().is_empty()
            || matches!(
                b.game.runner_pending,
                Some(crate::runner::Pending::Order { .. })
            )
        {
            Some(0)
        } else {
            m.iter()
                .position(|a| a["kind"] == "continue" || a["kind"] == "end-turn")
                .or_else(|| {
                    m.iter()
                        .position(|a| b.game.side == Side::Corp && a["kind"] == "credit")
                })
        }
        .unwrap_or_else(|| panic!("unresolved response {:?}: {m:?}", b.game.phase));
        b.choose_index(i, None);
    }
    assert!(stop(b));
}
pub(in crate::test_support) fn ready(b: &mut Board, side: Side) {
    until(b, |b| b.game.side == side && b.game.phase == Phase::Action);
}
pub(in crate::test_support) fn play(b: &mut Board, print: &str) -> Uid {
    ready(b, Side::Runner);
    let p = b
        .game
        .runner
        .hand
        .iter()
        .find(|p| p.id.name() == print)
        .unwrap()
        .uid;
    let uid = b.game.uid(p);
    b.choose(|a| a["kind"] == "play" && a["card"] == uid);
    p
}
pub(in crate::test_support) fn end_runner(b: &mut Board) {
    ready(b, Side::Runner);
    while b.game.runner.clicks > 0 {
        b.kind("credit");
    }
    b.kind("end-turn");
}

#[track_caller]
pub(in crate::test_support) fn run_at(b: &mut Board, server: &str) {
    ready(b, Side::Runner);
    b.run(server);
}

#[track_caller]
pub(super) fn ability(b: &mut Board, print: &str) {
    let uid = b.game.uid(installed(b, print).unwrap().uid);
    let matches = |a: &Value| a["kind"] == "ability" && a["card"] == uid;
    until(b, |b| b.offers().iter().any(matches));
    b.choose(matches);
}

/// Passes and unrelated triggers must finish before selecting this exact
/// semantic answer from the current, independently restored decision.
#[track_caller]
pub(super) fn pick(b: &mut Board, choice: crate::Action) {
    until(b, |b| b.game.actions().contains(&choice));
    let at = b.game.actions().iter().position(|a| *a == choice).unwrap();
    b.choose_index(at, None);
}

#[track_caller]
pub(super) fn reward(b: &mut Board, choice: crate::runner::Mode) {
    until(b, |b| {
        matches!(
            b.game.runner_pending,
            Some(crate::runner::Pending::Reward { .. })
        )
    });
    pick(
        b,
        crate::Action::Runner(crate::runner::Choice::Mode(choice)),
    );
}

#[track_caller]
pub(super) fn answer(b: &mut Board, yes: bool) {
    until(b, |b| b.offers().iter().any(|a| a["answer"] == yes));
    b.answer(yes);
}

#[track_caller]
pub(super) fn target(b: &mut Board, uid: Uid) {
    let key = b.game.uid(uid);
    until(b, |b| b.offers().iter().any(|a| a["card"] == key));
    b.choose(|a| a["card"] == key);
}

#[track_caller]
pub(in crate::test_support) fn act(b: &mut Board, name: &str) {
    ready(b, Side::Runner);
    ability(b, name);
}

pub(super) fn mode(b: &mut Board, print: &str, choice: &str) {
    ready(b, Side::Runner);
    let key = b.game.uid(installed(b, print).unwrap().uid);
    b.choose(|a| a["card"] == key && a["abilityMode"] == choice);
}
