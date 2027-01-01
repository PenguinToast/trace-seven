use super::*;
use crate::native::{matches::fixed_game, testdb};
use trace7_live::manual::{Action, Phase, RunChoice, id};

fn game(side: Side) -> Game {
    let mut g = fixed_game("rewards", "starter").trusted_game().clone();
    g.side = side;
    g.active = side;
    g.phase = Phase::Action;
    g.goal = 7;
    g.turn = 2;
    g.serial = if side == Corp { 3 } else { 4 };
    g.manual_windows = [true; 2];
    g.runner.clicks = 4;
    g.corp.clicks = 3;
    g.corp.credits = 12;
    g.runner.credits = 12;
    g
}

fn step(g: &mut Game, progress: &mut Progress, revision: i32, action: Action) {
    let before = Progress::capture(g);
    g.begin_recording();
    g.apply(action).unwrap();
    progress.record(g, &before, revision, [true; 2]);
}

fn play_action(g: &mut Game, name: &str) -> Action {
    let card = if g.active == Corp {
        &mut g.corp.hand[0]
    } else {
        &mut g.runner.hand[0]
    };
    card.id = id(name).unwrap();
    let handle = card.uid;
    g.actions()
        .into_iter()
        .find(|a| matches!(a, Action::Play{uid,..} if *uid == handle))
        .unwrap_or_else(|| panic!("missing {name} play in {:?}", g.actions()))
}

fn play(g: &mut Game, progress: &mut Progress, revision: i32, name: &str) {
    let action = play_action(g, name);
    step(g, progress, revision, action);
}

#[test]
fn only_the_owner_sees_private_progress_and_rewind_retracts_it() {
    let mut g = game(Runner);
    g.runner.clicks = 1;
    g.runner.credits = 5;
    g.runner.hand.truncate(1);
    let mut p = Progress::default();
    play(&mut g, &mut p, 8, "sure_gamble");
    let mut snapshot = json!({});
    p.project(&mut snapshot, Corp, false);
    p.project(&mut snapshot, Runner, true);
    assert_eq!(snapshot, json!({}));
    p.project(&mut snapshot, Runner, false);
    assert_eq!(snapshot, json!({"pendingAchievements":["all_in"]}));
    p.rewind(7);
    assert!(p.empty());
}

#[test]
fn first_fund_is_branch_specific_even_after_reopening_the_match() {
    let mut g = game(Corp);
    g.runner.points = 4;
    let mut p = Progress::default();
    play(&mut g, &mut p, 4, "hedge_fund");
    assert!(p.pending.is_empty());
    let mut p: Progress = serde_json::from_value(serde_json::to_value(&p).unwrap()).unwrap();
    let mut branch = g.clone();
    step(&mut g, &mut p, 5, Action::Continue);
    step(&mut g, &mut p, 6, Action::Continue);
    play(&mut g, &mut p, 7, "hedge_fund");
    assert_eq!(p.pending[0].goal, "bull_run");
    p.rewind(3);
    assert!(p.empty());
    step(&mut branch, &mut p, 8, Action::Continue);
    step(&mut branch, &mut p, 9, Action::Continue);
    play(&mut branch, &mut p, 10, "hedge_fund");
    assert!(p.pending.is_empty());
}

#[test]
fn double_dip_needs_two_steals_from_the_same_resolving_play() {
    let mut g = game(Runner);
    g.this_turn.successful = ["hq", "rd", "archives"].map(String::from).into();
    g.runner.points = 3;
    let mut p = Progress::default();
    let targets = [0, 1].map(|slot| {
        let card = &mut g.corp.deck[slot];
        card.id = id("offworld_office").unwrap();
        card.uid
    });
    play(&mut g, &mut p, 1, "deep_dive");
    step(&mut g, &mut p, 2, Action::Select(targets[0]));
    step(&mut g, &mut p, 3, Action::Encounter(RunChoice::Steal));
    assert_eq!(p.dives.len(), 1);
    assert!(p.pending.is_empty());
    step(&mut g, &mut p, 4, Action::Select(targets[1]));
    step(&mut g, &mut p, 5, Action::Encounter(RunChoice::Steal));
    assert_eq!(g.winner, Some(Runner));
    assert_eq!(p.pending[0].goal, "double_dip");
    // A replay can change its captions and offsets. Only the original
    // resolving play, even on the same physical copy, gets this win.
    let original = g.outcome.as_ref().unwrap().origin.unwrap().invocation;
    assert_eq!(original, p.dives[0].0);
    p.rewind(3);
    g.outcome
        .as_mut()
        .unwrap()
        .origin
        .as_mut()
        .unwrap()
        .invocation += 1;
    p.finish(&g, Runner, 6);
    assert!(p.pending.is_empty());
    g.outcome
        .as_mut()
        .unwrap()
        .origin
        .as_mut()
        .unwrap()
        .invocation = original;
    p.finish(&g, Runner, 7);
    assert_eq!(p.pending[0].goal, "double_dip");
    p.rewind(2);
    p.finish(&g, Runner, 8);
    assert!(p.pending.is_empty());
}

#[tokio::test]
#[ignore = "requires the private local PostgreSQL cluster"]
async fn grants_belong_to_opaque_owners_and_commit_only_once() {
    testdb::isolated(|mut client| async move {
        let ids = ["bull_run".to_owned()];
        let tx = client.transaction().await.unwrap();
        assert_eq!(grant(&tx, "guest", &ids).await.unwrap(), ids);
        tx.rollback().await.unwrap();
        let tx = client.transaction().await.unwrap();
        assert_eq!(grant(&tx, "guest", &ids).await.unwrap(), ids);
        tx.commit().await.unwrap();
        let tx = client.transaction().await.unwrap();
        assert!(grant(&tx, "guest", &ids).await.unwrap().is_empty());
        assert_eq!(grant(&tx, "other", &ids).await.unwrap(), ids);
    })
    .await;
}

#[test]
fn no_refunds_checks_the_paid_branch_and_actual_flatline_source() {
    let mut g = game(Corp);
    g.last_runner.successful.ensure_total(1);
    g.runner.points = 4;
    g.runner.credits = 8;
    g.runner.hand.truncate(3);
    let mut p = Progress::default();
    play(&mut g, &mut p, 1, "measured_response");
    assert!(p.prevention.is_empty());
    let before = Progress::capture(&g);
    step(&mut g, &mut p, 2, Action::Answer(true));
    assert_eq!(g.runner.credits, 0);
    assert_eq!(p.prevention, vec![(g.turn, 2)]);
    // The financial receipt alone cannot establish what was prevented.
    let mut partial = g.activity().events.clone();
    partial.retain(|e| !matches!(e.fact, Occurrence::DamagePrevented(_)));
    assert!(
        partial.iter().any(
            |e| matches!(&e.fact, Occurrence::Credits(t) if t.side == Runner && t.is_payment())
        )
    );
    let mut unconfirmed = Progress::default();
    unconfirmed.record_events(&partial, &before, 2, [true; 2], false);
    assert!(unconfirmed.prevention.is_empty());
    let mut p: Progress = serde_json::from_value(serde_json::to_value(&p).unwrap()).unwrap();
    step(&mut g, &mut p, 3, Action::Continue);
    step(&mut g, &mut p, 4, Action::Continue);
    play(&mut g, &mut p, 5, "measured_response");
    assert_eq!(g.winner, Some(Corp));
    assert_eq!(p.pending[0].goal, "no_refunds");
    p.rewind(1);
    p.finish(&g, Corp, 6);
    assert!(p.pending.is_empty());
}

#[test]
fn a_successful_sabotage_needs_exhaustion_on_the_same_branch() {
    let mut g = game(Runner);
    g.corp.hand.clear();
    g.corp.deck.truncate(4);
    let mut p = Progress::default();
    play(&mut g, &mut p, 1, "chastushka");
    for revision in 2..12 {
        if g.run.is_none() {
            break;
        }
        step(&mut g, &mut p, revision, Action::Continue);
    }
    assert!(g.corp.deck.is_empty());
    assert!(g.winner.is_none());
    assert!(p.eligible(Runner, Some("concession")).is_empty());
    assert!(p.eligible(Corp, Some("exhaustion")).is_empty());
    assert_eq!(
        p.eligible(Runner, Some("exhaustion")),
        ["burn_after_reading"]
    );
    p.rewind(1);
    assert!(p.eligible(Runner, Some("exhaustion")).is_empty());
}

mod achievements;
