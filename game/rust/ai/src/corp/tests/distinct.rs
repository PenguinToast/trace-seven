use super::{office::*, score::Reward};
use crate::{
    Seat,
    tests::pilot::{Pilot, registered},
};
use serde_json::json;
use trace7_rules::observation::OfferKind;
use trace7_rules::{
    Phase,
    Side::{Corp, Runner},
    id,
    observation::{DistinctActions, Offer},
};

fn initial(credits: i16) -> Office {
    let mut t = Office::prepared(Pilot::open(json!({
        "side":"corp","clicks":3,
        "corp":{"identity":"mirrormorph_endless_iteration","credits":credits,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":vec!["sure_gamble";8]}
    })));
    t.game.turn = 1;
    t.game.serial = 2;
    t.game.goal = 6;
    t.game.corp.clicks = 3;
    t
}

fn shift(t: &mut Office, target: Option<(trace7_rules::Uid, bool)>) -> Vec<Offer> {
    let mut decisions = vec![];
    for _ in 0..30 {
        if t.game.winner.is_some() || t.game.active != Corp {
            return decisions;
        }
        if t.game.phase == Phase::Response && t.game.can_combine() {
            t.game.combine().unwrap();
            continue;
        }
        if t.game.side == Runner {
            t.pass();
            continue;
        }
        // Resolve the physical target before each move. Moving a card
        // between zones is allowed to rotate its public handle.
        let prior = target.map(|(uid, can_score)| (t.handle(uid), can_score));
        let a = t.step();
        if let Some((handle, can_score)) = prior {
            assert!(
                can_score || a.kind != "play" || a.card != handle,
                "premature exposure: {:?}",
                summary(&decisions)
            );
        }
        if !matches!(a.kind, OfferKind::Continue) {
            decisions.push(a);
        }
    }
    panic!("incomplete shift {:?}", summary(&decisions));
}
fn summary(decisions: &[Offer]) -> Vec<(&str, Option<&str>, Option<&str>)> {
    decisions
        .iter()
        .map(|a| (a.kind.key(), a.id.map(|p| p.name()), a.mode.as_deref()))
        .collect()
}
fn first_turn(credits: i16, hand: &[&str], draws: &[&str]) -> (Office, Vec<Offer>) {
    let mut t = initial(credits);
    t.game.corp.deck.clear();
    for (print, n) in registered("adv-hb") {
        let name = print.name();
        let count = hand.iter().chain(draws).filter(|x| **x == name).count();
        for _ in count..usize::from(n) {
            t.top(name);
        }
    }
    for &name in hand.iter().rev() {
        t.add(name);
    }
    t.add(draws[0]); // mandatory draw
    for &name in draws[1..].iter().rev() {
        t.top(name);
    }
    t.own = registered("adv-hb");
    let decisions = shift(&mut t, None);
    assert_eq!(t.game.active, Runner, "{:?}", summary(&decisions));
    (t, decisions)
}

#[test]
fn an_income_action_or_a_reward_covers_the_last_advance_before_the_runner_acts() {
    let (t, choices) = first_turn(6, &["project_ingatan"], &["nanomanagement"]);
    assert!(
        choices
            .iter()
            .any(|a| a.kind == "credit" || a.mode.as_deref() == Some("gain")),
        "{:?}",
        summary(&choices)
    );
    assert_eq!(
        t.game.corp.scored.first().map(|p| p.id.name()),
        Some("project_ingatan"),
        "{:?}",
        summary(&choices)
    );
    assert_eq!(t.game.corp.credits, 0);
    assert_eq!(t.game.corp.points, 2);
}

#[test]
fn the_second_operation_cannot_earn_an_extra_action() {
    let (t, choices) = first_turn(
        5,
        &["project_ingatan", "nanomanagement"],
        &["hedge_fund", "bran_1_0"],
    );
    assert_eq!(
        choices[0].id,
        Some(id("hedge_fund").unwrap()),
        "{:?}",
        summary(&choices)
    );
    for name in ["project_ingatan", "nanomanagement"] {
        assert!(
            t.game.corp.hand.iter().any(|p| p.id.name() == name),
            "{:?}",
            summary(&choices)
        );
    }
}

#[test]
fn a_trash_ability_and_an_operation_can_chain_but_two_operations_cannot() {
    for (bass, cash, agenda, scores) in [
        (true, 12, "melies_city_luxury_line", true),
        (true, 11, "melies_city_luxury_line", false),
        (false, 11, "architect_deployment_test", true),
        (false, 13, "melies_city_luxury_line", false),
    ] {
        let mut t = initial(cash);
        t.opponent = registered("adv-criminal");
        if bass {
            t.put("bass_ch1r180g4", "new");
        } else {
            t.add("nanomanagement");
        }
        let prize = t.add(agenda);
        t.add("nanomanagement");
        let choices = shift(&mut t, Some((prize, scores)));
        assert_eq!(t.scored(prize), scores, "{cash} {:?}", summary(&choices));
    }
}

#[test]
fn take_an_extra_action_for_a_transaction_or_bank_the_guaranteed_credit() {
    for (next, mode, cash) in [("hedge_fund", "action", 9), ("project_ingatan", "gain", 6)] {
        let (t, choices) = first_turn(4, &[], &["bran_1_0", next]);
        assert_eq!(
            choices.get(3).and_then(|a| a.mode.as_deref()),
            Some(mode),
            "{:?}",
            summary(&choices)
        );
        assert_eq!(t.game.corp.credits, cash, "{:?}", summary(&choices));
        assert_eq!(
            t.game
                .servers
                .iter()
                .flat_map(|s| &s.ice)
                .next()
                .unwrap()
                .id
                .name(),
            "bran_1_0"
        );
        let zone = if mode == "gain" {
            &t.game.corp.hand
        } else {
            &t.game.corp.discard
        };
        assert!(zone.iter().any(|p| p.id.name() == next));
    }
}

#[test]
fn the_restricted_action_cannot_repeat_an_advance_or_operation() {
    let mut t = initial(7);
    t.opponent = pool(&[("sure_gamble", 3)]);
    let agenda = t.put("project_atlas", "new");
    t.add("biotic_labor");
    t.game.corp.clicks = 1;
    let plan = |t: &Office, taken: DistinctActions, suppressed: bool| {
        let mut v = t.observe();
        if suppressed {
            v.corp.active_identity = None;
        }
        v.corp.distinct_actions = Some(DistinctActions { count: 2, ..taken });
        Seat::new(&v, &t.memory, t.context())
            .fast_score()
            .map(|line| line.reward)
    };
    let drawn = DistinctActions {
        install: true,
        draw: true,
        ..Default::default()
    };
    assert_eq!(plan(&t, drawn, false), Some(Some(Reward::Action)));
    assert_eq!(
        plan(
            &t,
            DistinctActions {
                install: true,
                advance: true,
                ..Default::default()
            },
            false
        ),
        None
    );
    assert_eq!(
        plan(
            &t,
            DistinctActions {
                install: true,
                operation: true,
                ..Default::default()
            },
            false
        ),
        None
    );
    assert_eq!(plan(&t, drawn, true), None);
    t.game.piece_mut(agenda).unwrap().advancement = 1;
    t.game.corp.credits = 5;
    assert_eq!(
        plan(
            &t,
            DistinctActions {
                advance: true,
                credit: true,
                ..Default::default()
            },
            false
        ),
        Some(Some(Reward::Gain))
    );
}

#[test]
fn count_winning_click_operations_then_combine_restricted_and_unrestricted_actions() {
    for (agenda, operation) in [
        ("project_ingatan", "nanomanagement"),
        ("project_atlas", "biotic_labor"),
    ] {
        let mut t = initial(7);
        t.add(agenda);
        for _ in 0..3 {
            t.add("ice_wall");
        }
        t.top(operation);
        t.top(operation);
        t.own = pool(&[
            (agenda, 1),
            (operation, 2),
            ("hedge_fund", 8),
            ("ice_wall", 3),
        ]);
        t.opponent = pool(&[("corroder", 1), ("sure_gamble", 8)]);
        t.rig("corroder");
        t.game.corp.points = t.game.goal - 2;
        let v = t.observe();
        let seat = Seat::new(&v, &t.memory, t.context());
        let (index, odds) = seat.draw_for_score().unwrap();
        assert_eq!(v.offers[index].kind, "draw");
        assert!((odds - 0.2).abs() < 1e-9);
        let choices = shift(&mut t, None);
        assert_eq!(choices[0].kind, "draw", "{:?}", summary(&choices));
        assert_eq!(t.game.winner, Some(Corp), "{:?}", summary(&choices));
        assert_eq!(t.game.corp.scored[0].id, id(agenda).unwrap());
        assert_eq!(t.game.corp.credits, 0);
    }
}
