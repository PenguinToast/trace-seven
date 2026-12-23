//! tests/engine/rigTurnLimits.test.ts. Check availability independently of
//! the once-per-turn information published on the installed card.
use super::*;
use crate::view::view;
use serde_json::Value;

fn limits(b: &Board, viewer: Side, uid: Uid) -> Option<Vec<bool>> {
    let frame = view(&b.game, viewer, &b.game.actions());
    let card = frame["rig"]
        .as_array()?
        .iter()
        .find(|p| p["uid"] == b.game.uid(uid))?;
    Some(
        card["turnLimits"]
            .as_array()?
            .iter()
            .map(|l| l["used"].as_bool().unwrap())
            .collect(),
    )
}

fn offers(b: &Board, card: Uid) -> Vec<Action> {
    b.game
        .actions()
        .into_iter()
        .filter(|a| matches!(a,Action::Ability{uid,..} if *uid==card))
        .collect()
}

#[test]
fn the_refund_belongs_to_the_breaking_copy_and_resets_next_turn() {
    let mut b = table();
    let first = rig(&mut b, "makler");
    let second = rig(&mut b, "makler");
    live(&mut b, "palisade", "new");
    let spent = |b: &Board| [first, second].map(|uid| limits(b, Corp, uid).unwrap()[0]);
    assert_eq!(spent(&b), [false, false]);
    for (uid, cost, used) in [
        (second, 3, [false, true]),
        (second, 4, [false, true]),
        (first, 3, [true, true]),
    ] {
        let credits = b.game.runner.credits;
        finish(&mut b);
        b.run("remote1");
        let breaker =
            |a: &Action| matches!(a,Action::Encounter(run::Choice::FullBreak{uid:u,..}) if *u==uid);
        through(&mut b, |b| b.game.actions().iter().any(breaker));
        let plan = b.game.actions().into_iter().find(breaker).unwrap();
        exact(&mut b, plan);
        finish(&mut b);
        assert_eq!(credits - b.game.runner.credits, cost);
        assert_eq!(spent(&b), used);
    }
    b.game.serial += 1;
    assert_eq!(spent(&b), [false, false]);
}

#[test]
fn reinstalling_restores_the_paid_reveal_but_never_the_first_run_preview() {
    let mut b = table();
    let source = rig(&mut b, "prognostic_q_loop");
    let card = top(&mut b, "sure_gamble");
    b.run("hq");
    decline(&mut b);
    finish(&mut b);
    assert_eq!(limits(&b, Runner, source), Some(vec![true, false]));
    assert!(b.game.revealed.is_empty());
    assert!(
        !b.game
            .activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, crate::Occurrence::Reveal { .. }))
    );
    ability(&mut b, source);
    finish(&mut b);
    assert_eq!(limits(&b, Runner, source), Some(vec![true, true]));
    assert_eq!(b.game.runner.deck[0].uid, card);
    b.game.trash(source).unwrap();
    settle(&mut b);
    let frame = view(&b.game, Runner, &b.game.actions());
    assert!(frame["runner"]["discard"][0].get("turnLimits").is_none());
    // Reinstall the same physical copy through the shared free install.
    let recovered = b.game.take(source).unwrap();
    b.game.runner.hand.push(recovered);
    begin_install(&mut b, source);
    finish(&mut b);
    assert_eq!(limits(&b, Runner, source), Some(vec![true, false]));
    assert_eq!(offers(&b, source).len(), 1);
}

#[test]
fn an_unavailable_discount_is_unspent_and_separate_from_income() {
    let mut b = table();
    let source = rig(&mut b, "the_artist");
    let income = offers(&b, source);
    assert_eq!(income.len(), 1);
    assert_eq!(limits(&b, Runner, source), Some(vec![false, false]));
    let program = hand(&mut b, "cleaver");
    let install = offers(&b, source)
        .into_iter()
        .find(|a| !income.contains(a))
        .unwrap();
    exact(&mut b, install);
    if offered(&b, program).is_some() {
        take(&mut b, program);
    }
    finish(&mut b);
    assert_eq!(limits(&b, Runner, source), Some(vec![false, true]));
    exact(&mut b, income[0].clone());
    finish(&mut b);
    assert_eq!(limits(&b, Runner, source), Some(vec![true, true]));
}

#[test]
fn basic_draw_bonuses_show_only_on_the_active_runners_turn() {
    for active in [Corp, Runner] {
        let mut b = table();
        let uid = rig(&mut b, "verbal_plasticity");
        if active == Corp {
            let g = &mut b.game;
            g.active = Corp;
            g.side = Corp;
            g.phase = Phase::Response;
            g.passed = true;
            g.combine().unwrap();
        }
        exact(&mut b, Action::Draw);
        assert_eq!(
            b.game.player(active).hand.len(),
            if active == Runner { 2 } else { 1 }
        );
        assert_eq!(
            limits(&b, Runner, uid),
            (active == Runner).then_some(vec![true])
        );
    }
}

#[test]
fn a_hosted_connection_loses_its_limit_while_blanked() {
    let mut b = table();
    let host = rig(&mut b, "hackerspace");
    let connection = hand(&mut b, "avgustina_ivanovskaya");
    begin_install(&mut b, connection);
    take(&mut b, host);
    finish(&mut b);
    let hosted = |b: &Board| -> Value {
        view(&b.game, Corp, &b.game.actions())["rig"][0]["hosted"][0].clone()
    };
    assert_eq!(hosted(&b)["turnLimits"][0]["used"], false);
    let ice = install(&mut b, "klevetnik", "hq");
    finish(&mut b);
    b.hold(Corp, "approach-ice");
    b.run("hq");
    through(&mut b, |b| {
        b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Rez{uid,..} if *uid==ice))
    });
    let rez = b
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Rez{uid,..} if *uid==ice))
        .unwrap();
    exact(&mut b, rez);
    take(&mut b, connection);
    assert_eq!(hosted(&b)["suppressed"]["source"], "klevetnik");
    assert!(hosted(&b).get("turnLimits").is_none());
}

#[test]
fn a_chosen_server_remains_active_until_its_first_encounter_finishes() {
    let mut b = table();
    let uid = rig(&mut b, "tsakhia_bankhar_gantulga");
    live(&mut b, "palisade", "hq");
    assert_eq!(limits(&b, Runner, uid), None);
    start(&mut b);
    assign(&mut b, Some("hq"));
    finish(&mut b);
    assert_eq!(limits(&b, Runner, uid), Some(vec![false]));
    hand(&mut b, "sure_gamble");
    b.hold(Runner, "encounter-ice");
    b.run("hq");
    through(&mut b, |b| b.game.window() == Some("encounter-ice"));
    assert_eq!(limits(&b, Runner, uid), Some(vec![false]));
    finish(&mut b);
    assert!(b.game.runner.hand.is_empty());
    assert_eq!(limits(&b, Runner, uid), Some(vec![true]));
    assert!(
        view(&b.game, Runner, &b.game.actions())
            .get("choices")
            .is_none()
    );
}
