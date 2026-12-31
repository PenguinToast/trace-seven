use super::super::super::played_move;
use super::*;
use trace7_live::manual::RunnerChoice;

fn wager(print: &str) -> ManualMatch {
    let game = ManualMatch::from_puzzle(&json!({
        "id":"wager","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":[print]},
        "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]
    }))
    .unwrap();
    let mut game = reach(game, |a| matches!(a, Action::Play { .. }));
    let i = game
        .menu(Runner)
        .iter()
        .position(|a| matches!(a, Action::Play { .. }))
        .unwrap();
    game.apply(Runner, game.revision(), i).unwrap();
    restore(&game)
}

#[test]
fn only_a_bid_on_the_same_contest_can_match_a_sealed_stake() {
    for (print, kind, action) in [
        ("push_your_luck", "parity", Action::Bid(0)),
        (
            "rigged_results",
            "exact",
            Action::Runner(RunnerChoice::Amount(0)),
        ),
    ] {
        let mut m = wager(print);
        for contest in ["parity", "exact", "psi", "trace"] {
            let wire = json!({"actor":"runner","kind":"bid","contest":contest,"credits":0});
            assert_eq!(read(wire).selection(&m).is_ok(), contest == kind);
        }
        let mut wire = json!({"actor":"runner","kind":"bid","contest":kind,"credits":0,
            "source":{"id":print}});
        let choice = read(wire.clone()).selection(&m).unwrap();
        assert_eq!(*choice.action(), action);
        let mut wrong = wire.clone();
        wrong["credits"] = json!(30);
        assert!(read(wrong).selection(&m).is_err());
        choice.apply(&mut m, Runner).unwrap();
        // The Corp can guess zero in an exact wager. That action spends
        // nothing and must never match the Runner's sealed stake.
        wire["actor"] = json!("corp");
        assert!(read(wire).selection(&restore(&m)).is_err());
    }
}

#[test]
fn a_recorded_stake_is_private_until_a_distinct_unpaid_guess_reveals_it() {
    for (print, kind) in [("push_your_luck", "parity"), ("rigged_results", "exact")] {
        let initial = wager(print);
        let pool = initial.trusted_game().runner.credits;
        let mut masked = None;
        for n in 0..=2 {
            let action = if kind == "parity" {
                Action::Bid(n)
            } else {
                Action::Runner(RunnerChoice::Amount(n))
            };
            let stake = record(&initial, |a| *a == action);
            assert_eq!(
                stake,
                json!({"actor":"runner","kind":"bid","contest":kind,
                "source":{"id":print},"credits":n})
            );
            let mut game = restore(&initial);
            let selected = read(stake.clone()).selection(&game).unwrap();
            let fact = played_move(&game, &game.view(Runner).unwrap(), &stake, &selected).unwrap();
            assert_eq!(fact, stake);
            if kind == "exact" {
                // Original recordings used an amount. Rebinding that answer
                // must still produce the same typed movement.
                let old = json!({"actor":"runner","kind":"choice","amount":n});
                let legacy = read(old.clone()).selection(&game).unwrap();
                assert_eq!(
                    played_move(&game, &game.view(Runner).unwrap(), &old, &legacy).unwrap(),
                    fact
                );
            }
            selected.apply(&mut game, Runner).unwrap();
            let sealed = restore(&game);
            assert_eq!(sealed.trusted_game().runner.credits, pool);
            assert!(sealed.trusted_game().funding.is_none());
            assert!(sealed.menu(Runner).is_empty());
            let peer = sealed.view(Corp).unwrap();
            if let Some(previous) = &masked {
                assert_eq!(previous, &peer);
            }
            masked = Some(peer);
            for correct in [false, true] {
                let guess = if kind == "parity" {
                    Action::Answer((n % 2 == 1) == correct)
                } else {
                    Action::Runner(RunnerChoice::Amount(if correct { n } else { (n + 1) % 3 }))
                };
                let wire = record(&sealed, |a| *a == guess);
                assert_eq!(wire["kind"], "choice");
                assert!(wire.get("credits").is_none());
                let mut game = restore(&sealed);
                let selected = read(wire.clone()).selection(&game).unwrap();
                let fact = played_move(&game, &game.view(Corp).unwrap(), &wire, &selected).unwrap();
                assert_eq!(fact["kind"], "choice");
                selected.apply(&mut game, Corp).unwrap();
                let settled = restore(&game);
                let g = settled.trusted_game();
                assert_eq!(g.corp.credits, 5);
                assert_eq!(
                    g.runner.credits,
                    pool + if kind == "parity" && !correct { n } else { -n }
                );
                assert!(g.funding.is_none());
            }
        }
    }
}
