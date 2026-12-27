//! A timing setting can decide when to stop. The same decision, with
//! the same public knowledge and policy roll, must evaluate identically.
use crate::{Context, List, Memory, decide, memory_after};
use trace7_rules::{
    Action, Game, Side,
    puzzle::Position,
    run::{self, Choice},
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Timing {
    Smart,
    Manual,
    Hold,
    Payment,
    Start,
    Movement,
    Approach,
}

fn configure(g: &mut Game, seats: [Timing; 2]) {
    use Timing::*;
    run::configure(g, seats.map(|t| t == Manual));
    g.manual_funding = seats.map(|t| matches!(t, Manual | Payment));
    g.set_start_smart(seats.map(|t| !matches!(t, Manual | Hold | Start)));
    run::set_smart(
        g,
        !matches!(seats[Side::Runner as usize], Manual | Hold | Movement),
        seats.map(|t| !matches!(t, Manual | Hold | Approach)),
    );
}

fn compare(g: &Game, lists: &[List; 2], memories: &mut [[Memory; 2]; 3], played: usize) {
    use Timing::*;
    const POLICIES: [Timing; 7] = [Smart, Manual, Hold, Payment, Start, Movement, Approach];
    let seat = g.side;
    let menu = g.actions();
    let expected = g.observe(seat, &menu).unwrap();
    let context = |level| Context {
        level,
        practice: true,
        own: Some(&lists[seat as usize]),
        opponent: Some(&lists[seat.other() as usize]),
        roll: Some(0.36),
    };
    let baseline = memories.each_ref().map(|pair| &pair[seat as usize]);
    let choices: [_; 3] =
        std::array::from_fn(|i| decide(&expected, baseline[i], context(i as u8)).unwrap());
    for corp in POLICIES {
        for runner in POLICIES {
            let mut other = g.clone();
            configure(&mut other, [corp, runner]);
            let actual = other.observe(seat, &other.actions()).unwrap();
            assert!(
                actual == expected,
                "{seat:?} observation in {} for {corp:?}/{runner:?}",
                expected.phase
            );
            for (i, prior) in baseline.iter().enumerate() {
                let d = decide(&actual, prior, context(i as u8)).unwrap();
                assert_eq!(
                    d.index, choices[i].index,
                    "level {i}, {seat:?} for {corp:?}/{runner:?}"
                );
                assert!(
                    d.memory == choices[i].memory,
                    "level {i}, {seat:?} memory for {corp:?}/{runner:?}"
                );
            }
        }
    }
    // The scripted action can differ from the recommendation. A reopened
    // branch must remember the actual action in its new menu position.
    let mut reversed = menu.clone();
    reversed.reverse();
    let reopened = g.observe(seat, &reversed).unwrap();
    for (i, pair) in memories.iter_mut().enumerate() {
        let prior = &mut pair[seat as usize];
        let saved = serde_json::to_vec(&prior).unwrap();
        let restored: Memory = serde_json::from_slice(&saved).unwrap();
        let ctx = context(i as u8);
        let retry = decide(&reopened, &restored, ctx).unwrap();
        assert_eq!(reversed[retry.index], menu[choices[i].index]);
        assert_eq!(retry.memory, choices[i].memory);
        let recorded = memory_after(&expected, prior, ctx, played).unwrap();
        *prior = memory_after(&reopened, &restored, ctx, reversed.len() - 1 - played).unwrap();
        assert_eq!(*prior, recorded);
    }
}

#[test]
fn both_seats_evaluate_the_same_run_independently_of_timing() {
    let position: Position = serde_json::from_value(serde_json::json!({
        "id":"ai-timing", "side":"runner", "clicks":4, "target":{"kind":"steal","card":"offworld_office"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":6,
                "hand":["offworld_office"],"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,
                  "hand":["sure_gamble"],"deck":["creative_commission"]},
        "rig":["cleaver"],
        "servers":[{"id":"hq","ice":[{"id":"palisade","rezzed":false}]}]
    })).unwrap();
    let lists = position.decks().unwrap().map(|deck| {
        let mut counts = List::new();
        for id in deck.copies {
            *counts.entry(id).or_default() += 1;
        }
        counts
    });
    let mut g = position.open().unwrap();
    let mut memories = Default::default();
    let mut rezzed = false;
    let mut broke = false;
    for _ in 0..48 {
        let menu = g.actions();
        let i = menu
            .iter()
            .position(|a| match a {
                Action::Run(server) => server == "hq",
                Action::Rez { .. }
                | Action::Encounter(Choice::FullBreak { .. } | Choice::Steal) => true,
                _ => false,
            })
            .or_else(|| menu.iter().position(|a| *a == Action::Continue))
            .expect("run continues");
        compare(&g, &lists, &mut memories, i);
        match &menu[i] {
            Action::Rez { .. } => rezzed = true,
            Action::Encounter(Choice::FullBreak { .. }) => broke = true,
            Action::Encounter(Choice::Steal) => {
                assert!(rezzed && broke);
                g.apply(menu[i].clone()).unwrap();
                assert_eq!(g.corp.credits, 3);
                assert_eq!(g.runner.credits, 7);
                assert_eq!(g.runner.scored.len(), 1);
                assert_eq!(g.runner.scored[0].id.name(), "offworld_office");
                return;
            }
            _ => {}
        }
        g.apply(menu[i].clone()).unwrap();
    }
    panic!("Did not reach the HQ access");
}
