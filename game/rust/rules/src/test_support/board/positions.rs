//! Reopening retains physical handles and suspended effects. Archive object
//! aliases are only required at the legacy boundary. A detach expires a lock
//! immediately, even if the same physical copy returns this turn.
use super::identity::*;
use crate::{
    Action, Effect, Game, Phase, ScoreLock, ScoreScope,
    Side::{Corp, Runner},
    Source,
    cards::{CorpEffect, Orders, Origin},
    test_support::{install as on_board, restore, table},
    view,
};
use serde_json::json;

fn restored(g: &Game) -> Game {
    let cold = restore(g);
    for side in [Corp, Runner] {
        assert_eq!(
            view::view(&cold, side, &cold.actions()),
            view::view(g, side, &g.actions())
        );
    }
    cold
}

fn rejects(g: &Game) {
    let mut bad = g.clone();
    let snapshot = serde_json::to_vec(&bad).unwrap();
    assert!(
        bad.bind_recording("production-rules", ["starter"; 2])
            .is_ok()
    );
    assert!(bad.bind("production-rules", ["starter"; 2]).is_err());
    assert_eq!(serde_json::to_vec(&bad).unwrap(), snapshot);
}

#[test]
fn a_rezzed_guard_turns_facedown_without_forgetting_the_runners_knowledge() {
    let mut g = table();
    let uid = on_board(&mut g, "konjin");
    let guard = g.piece(uid).unwrap().clone();
    assert!(guard.rezzed && !guard.faceup);
    g.derez(uid).unwrap();
    let g = restored(&g);
    let p = g.piece(uid).unwrap();
    assert_eq!((p.rezzed, p.faceup, p.runner_seen), (false, false, true));
    assert!(guard.rezzed);
    assert_eq!(guard.handle, p.handle);
}

#[test]
fn locks_on_a_former_install_do_not_follow_the_copy_into_a_later_encounter() {
    let mut g = table();
    let uid = on_board(&mut g, "ice_wall");
    let banner = on_board(&mut g, "banner");
    let old = Source::from(g.piece(uid).unwrap());
    for scope in [ScoreScope::Score, ScoreScope::ScoreAndRez] {
        g.score_locks.push(ScoreLock {
            scope,
            target: Some(uid),
            declaration: Some(old),
        });
    }
    let prior = restored(&g);
    assert_eq!(prior.score_locks.len(), 2);
    assert!(
        prior
            .score_locks
            .iter()
            .all(|r| r.declaration == Some(old) && r.target == Some(uid))
    );
    g.return_to_hand(uid).unwrap();
    g.install_corp(uid, "hq".into(), 0).unwrap();
    g.rez(uid, 0).unwrap();
    g.settle().unwrap();
    assert!(g.scoring_lock(uid).is_none());
    let now = Source::from(g.piece(uid).unwrap());
    assert_ne!(now.handle, old.handle);
    assert_eq!(now.uid, old.uid);
    super::ice_rows::approach(&mut g, "hq");
    let ability = Action::Ability {
        uid: banner,
        index: 0,
    };
    for _ in 0..12 {
        if g.actions().contains(&ability) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    g.apply(ability).unwrap();
    let mut image = serde_json::to_value(&g).unwrap();
    image["run"]["future"] = json!({"hidden":"unseen"});
    let mut cold: Game = serde_json::from_value(image.clone()).unwrap();
    cold.bind("production-rules", ["starter"; 2]).unwrap();
    assert_eq!(
        serde_json::to_value(&cold).unwrap(),
        serde_json::to_value(&g).unwrap()
    );
    let r = cold.run.as_ref().unwrap();
    assert_eq!(r.ice, Some(uid));
    assert_eq!(r.run_effects().last_encountered, r.ice);
    assert_eq!(
        r.subroutine_end_prevention(),
        Some((Source::from(g.piece(banner).unwrap()), uid))
    );
    assert_eq!(Source::from(&cold.server("hq").unwrap().ice[0]), now);
    assert_eq!(cold.actions(), g.actions());
    let fork = restored(&cold);
    cold.piece_mut(uid).unwrap().advancement += 1;
    assert_eq!(fork.piece(uid).unwrap().advancement, 0);
    assert_eq!(prior.score_locks[0].declaration, Some(old));
    cold.run
        .as_mut()
        .unwrap()
        .run_effects_mut()
        .last_encountered = Some(u32::MAX);
    rejects(&cold);
    assert!(
        image
            .as_object_mut()
            .unwrap()
            .remove("random_index")
            .is_some()
    );
    assert!(serde_json::from_value::<Game>(image).is_err());
}

#[test]
fn charm_and_crew_release_the_same_ice_without_reassigning_the_encounter() {
    let mut b = opening();
    install(&mut b, "devil_charm", "");
    let crew = install(&mut b, "arruaceiras_crew", "");
    let ping = install(&mut b, "ping", "hq");
    start(&mut b, Runner);
    b.run("hq");
    b.choose(|a| a["kind"] == "rez" && a["id"] == "ping");
    boolean(&mut b, true);
    let source = Source::from(b.game.piece(ping).unwrap());
    assert_eq!(
        b.game.run.as_ref().unwrap().run_effects().last_encountered,
        Some(ping)
    );
    let handle = b.game.uid(crew);
    b.choose(|a| a["card"] == handle && a["abilityMode"] == "trash");
    let cold = b.reopen();
    let discarded = cold
        .game
        .corp
        .discard
        .iter()
        .find(|p| p.uid == ping)
        .unwrap();
    assert!(!discarded.rezzed);
    assert_eq!(discarded.id, source.print);
    let r = cold.game.run.as_ref().unwrap();
    assert!(r.run_effects().last_encountered.is_none());
    assert!(
        r.run_effects()
            .ice_strength
            .iter()
            .all(|&(id, _)| id != ping)
    );
    assert!(b.game.activity().events.iter().any(|e| matches!(e.fact,
        crate::Occurrence::Trash { card, by: Some(Runner), .. } if card == source
    )));
    assert!(!cold.game.installed().any(|p| p.uid == ping));
}

fn order(o: Orders) -> Effect {
    Effect::Corp(CorpEffect::Orders(o))
}

#[test]
fn a_bad_install_cursor_is_rejected_before_a_later_parent_can_run() {
    let mut g = table();
    g.phase = Phase::Action;
    g.active = Corp;
    g.side = Corp;
    let source = on_board(&mut g, "humanoid_resources");
    g.corp.hand[0].id = crate::id("amaze_amusements").unwrap();
    let picks = |left| {
        order(Orders::InstallSeveral {
            origin: Origin::Hand,
            left,
        })
    };
    g.ask(Corp, Corp, source, picks(1)).unwrap();
    let valid = restored(&g);
    assert!(
        valid
            .actions()
            .contains(&Action::Select(valid.corp.hand[0].uid))
    );
    for left in [0, 3] {
        let mut bad = g.clone();
        bad.prompt.as_mut().unwrap().effect = picks(left);
        rejects(&bad);
        let mut bad = g.clone();
        bad.enqueue(Corp, source, None, &[picks(left), Effect::Gain(4)]);
        rejects(&bad);
    }
    let mut mitosis = table();
    let source = mitosis.corp.hand[0].uid;
    mitosis.corp.hand[0].id = crate::id("mitosis").unwrap();
    let first = on_board(&mut mitosis, "amaze_amusements");
    mitosis.enqueue(
        Corp,
        source,
        None,
        &[order(Orders::FinishPair {
            first,
            second: None,
            counters: 2,
        })],
    );
    restored(&mitosis);
    mitosis.enqueue(
        Corp,
        source,
        None,
        &[order(Orders::InstallPair {
            first: Some(u32::MAX),
            counters: 2,
        })],
    );
    rejects(&mitosis);
    // Mandatory targets and amounts are fields of the enum variants.
    let mut selection = serde_json::to_value(Orders::FinishPair {
        first,
        second: None,
        counters: 2,
    })
    .unwrap();
    let payload = selection
        .as_object_mut()
        .unwrap()
        .values_mut()
        .next()
        .unwrap()
        .as_object_mut()
        .unwrap();
    assert!(payload.remove("first").is_some());
    assert!(serde_json::from_value::<Orders>(selection).is_err());
    let mut several = serde_json::to_value(Orders::InstallSeveral {
        origin: Origin::Hand,
        left: 1,
    })
    .unwrap();
    let payload = several
        .as_object_mut()
        .unwrap()
        .values_mut()
        .next()
        .unwrap()
        .as_object_mut()
        .unwrap();
    assert!(payload.remove("left").is_some());
    assert!(serde_json::from_value::<Orders>(several).is_err());
    let mut draw = serde_json::to_value(Effect::DrawFor(Runner, 1)).unwrap();
    assert!(
        draw.as_object_mut()
            .unwrap()
            .values_mut()
            .next()
            .unwrap()
            .as_array_mut()
            .unwrap()
            .pop()
            .is_some()
    );
    assert!(serde_json::from_value::<Effect>(draw).is_err());
}

#[test]
fn a_teia_remembers_the_selected_amaze_after_an_inward_replacement() {
    let mut b = opening();
    identity(&mut b, "a_teia_ip_recovery");
    b.game.runner.credits = 5;
    for _ in 0..2 {
        hand(&mut b, "bran_1_0");
        hand(&mut b, "amaze_amusements");
    }
    start(&mut b, Corp);
    b.choose(|a| a["id"] == "bran_1_0" && a["server"] == "new");
    b.card("amaze_amusements");
    for kind in ["credit", "credit", "end-turn"] {
        b.kind(kind);
    }
    b.until_action();
    b.run("remote1");
    b.choose(|a| a["id"] == "bran_1_0" && a["kind"] == "rez");
    b.kind("continue");
    if b.offers().iter().any(|a| a["kind"] == "runner-ability") {
        b.kind("continue");
    }
    b.choose(|a| a["kind"] == "select" && a["id"] == "bran_1_0");
    b.choose(|a| a["pickPurpose"] == "replace");
    b.card("amaze_amusements");
    decline(&mut b);
    b.kind("jack-out");
    b.run("remote2");
    b.kind("continue");
    let target = b.game.score_locks[0].target.unwrap();
    let installed = Source::from(b.game.piece(target).unwrap());
    let handle = b.game.uid(target);
    b.choose(|a| a["kind"] == "rez" && a["card"] == handle);
    b.kind("continue");
    b.choose(|a| a["card"] == handle);
    b.choose(|a| a["access"] == "trash");
    // A sorted JSON reader may reorder every object in the saved state.
    let mut cold = b.reopen();
    cold.game = serde_json::from_value::<Game>(serde_json::to_value(&b.game).unwrap()).unwrap();
    cold.game.bind(&cold.seed, ["starter"; 2]).unwrap();
    b.compare(&cold);
    for line in [&mut b, &mut cold] {
        let g = &line.game;
        assert!(g.score_locks.iter().all(|r| r.target != Some(target)));
        assert!(g.corp.discard.iter().any(|p| p.uid == target));
        let run = g.run.as_ref().unwrap();
        assert_eq!(
            run.run_effects().lingering,
            [("remote2".to_owned(), installed)]
        );
        line.choose(|a| a["access"] == "leave");
        assert!(line.game.run.is_none());
        assert_eq!(line.game.runner.credits, 2);
        assert_eq!(line.game.runner.tags, 0);
    }
    b.compare(&cold);
}
