use super::*;
use crate::{CounterKind, Occurrence, Phase};

fn begin(g: &mut Game, side: crate::Side) {
    g.begin_turn(side).unwrap();
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
}

#[test]
fn a_current_owns_its_run_only_reserve_and_refills_on_later_runner_turns() {
    for print in ["net_celebrity", "reboot_net_celebrity"] {
        let mut g = table();
        let uid = g.runner.hand[0].uid;
        let id = crate::id(print).unwrap();
        g.runner.hand[0].id = id;
        g.begin_recording();
        g.apply(Action::Play {
            uid,
            cost: id.card().cost.unwrap_or(0),
        })
        .unwrap();
        assert_eq!(g.current(Runner).unwrap().credits, 1);
        let entries = &g.activity().events;
        let play = entries
            .iter()
            .find(|e| matches!(e.fact, Occurrence::Played { .. }))
            .unwrap();
        let deposit = entries
            .iter()
            .find(|e| {
                matches!(e.fact, Occurrence::Counter {
                    card, kind: CounterKind::Credits, delta: 1, remaining: 1, ..
                } if card.uid == uid)
            })
            .unwrap();
        assert_eq!(deposit.parent, Some(play.id));
        assert!(!deposit.initializes_balance_on(play));
        g.collect_credits(Runner, uid, 1).unwrap();
        assert_eq!(g.current(Runner).unwrap().credits, 0);
        let mut g = restore(&g);
        begin(&mut g, Runner);
        assert_eq!(g.current(Runner).unwrap().credits, 1);
        let pool = g.runner.credits;
        assert_eq!(ordinary(&g), pool);
        if g.phase == Phase::Response {
            g.apply(Action::Continue).unwrap();
            g.apply(Action::Continue).unwrap();
        }
        g.apply(Action::Run("hq".into())).unwrap();
        assert_eq!(ordinary(&g), pool + 1);
        // A Current remains in the resolving zone but shares the normal
        // installed-bank order. It must survive a manual quote with a
        // preceding physical account.
        let mut manual = g.clone();
        manual.side = Runner;
        manual.manual_funding[Runner as usize] = true;
        let bank = loaded(&mut manual, "ghost_runner", 1);
        mandatory(&mut manual, 1).unwrap();
        let mut manual = restore(&manual);
        resume(&mut manual, 0, None).unwrap();
        resume(&mut manual, 1, None).unwrap();
        assert_eq!(manual.current(Runner).unwrap().credits, 0);
        assert_eq!(manual.piece(bank).unwrap().credits, 1);
        assert_eq!(manual.runner.credits, pool);
        debit(&mut g, 1).unwrap();
        assert_eq!(g.current(Runner).unwrap().credits, 0);
        assert_eq!(g.runner.credits, pool);
    }
}

fn current_and_program(print: &str, bank: &str) -> (Game, Uid, Uid) {
    let mut g = table();
    let id = crate::id(print).unwrap();
    g.runner.hand[0].id = id;
    g.apply(Action::Play {
        uid: g.runner.hand[0].uid,
        cost: id.card().cost.unwrap(),
    })
    .unwrap();
    if g.phase == Phase::Response {
        g.apply(Action::Continue).unwrap();
        g.apply(Action::Continue).unwrap();
    }
    let program = loaded(&mut g, bank, 2);
    let breaker = put(&mut g, "carmen");
    g.runner.credits = 0;
    g.apply(Action::Run("hq".into())).unwrap();
    (g, program, breaker)
}

#[test]
fn central_only_credits_are_spent_before_a_recurring_current() {
    for print in ["net_celebrity", "reboot_net_celebrity"] {
        let (mut g, cezve, breaker) = current_and_program(print, "cezve");
        ability_balance(&mut g, breaker, 1).unwrap();
        assert!(g.funding.is_none());
        assert_eq!(g.piece(cezve).unwrap().credits, 1, "{print}");
        assert_eq!(g.current(Runner).unwrap().credits, 1);
    }
}

#[test]
fn choosing_between_program_and_run_credits_waits_for_the_runner() {
    for print in ["net_celebrity", "reboot_net_celebrity"] {
        let (mut g, multithreader, breaker) = current_and_program(print, "multithreader");
        ability_balance(&mut g, breaker, 1).unwrap();
        assert!(g.funding.is_some(), "{print}");
        for from_program in [0, 1] {
            let mut split = restore(&g);
            resume(&mut split, from_program, None).unwrap();
            let remaining = split.piece(multithreader).unwrap().credits;
            assert_eq!(remaining, 2 - from_program);
            assert_eq!(split.current(Runner).unwrap().credits, from_program);
        }
    }
}

#[test]
fn an_endorsement_can_decline_then_pay_exactly_three_installments() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.phase = Phase::Response;
    let uid = put(&mut g, "ssl_endorsement");
    let card = g.piece_mut(uid).unwrap();
    card.rezzed = false;
    card.advancement = 5;
    g.apply(Action::Score(uid)).unwrap();
    begin(&mut g, Runner);
    assert_eq!(g.piece(uid).unwrap().credits, 9);
    let pool = g.corp.credits;
    begin(&mut g, Corp);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.piece(uid).unwrap().credits, 9);
    for remaining in [6, 3, 0] {
        begin(&mut g, Corp);
        g = restore(&g);
        g.apply(Action::Answer(true)).unwrap();
        assert_eq!(g.piece(uid).unwrap().credits, remaining);
    }
    begin(&mut g, Corp);
    assert!(!g.actions().contains(&Action::Answer(true)));
    assert_eq!(g.corp.credits, pool + 9);
    assert_eq!(g.piece(uid).unwrap().credits, 0);
}
