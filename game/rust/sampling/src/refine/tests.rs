use super::*;
use crate::{
    features::ActionRow,
    worlds::{tests::observe, worlds},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use trace7_rules::observation::OfferKind;
use trace7_rules::{
    Game, PrintId, Side,
    Side::{Corp, Runner},
    puzzle::Position,
};

struct Trial {
    game: Game,
    seat: Observation,
    lists: [List; 2],
    history: History,
    samples: Vec<World>,
}

fn sample(seat: &Observation, lists: &[List; 2], n: u32) -> Vec<World> {
    let evidence = Evidence::observe(seat, &Memory::default(), &lists[0]);
    let samples = worlds(seat, lists.each_ref(), &evidence, n, 0).unwrap();
    assert_eq!(samples.len(), n as usize);
    samples
}
fn trial(side: Side, progress: u8) -> Trial {
    let decks = [
        (
            include_str!("../../../../data/sparringCorp.json"),
            "spar-weyland",
        ),
        (include_str!("../../../../data/decks.json"), "docklands"),
    ]
    .map(|(text, key)| serde_json::from_str::<Value>(text).unwrap()[key].take());
    let lists = decks
        .each_ref()
        .map(|l| serde_json::from_value::<List>(l["cards"].clone()).unwrap());
    let [mut rd, mut stack] = lists.each_ref().map(|l| {
        let mut v = l
            .iter()
            .flat_map(|(&id, &n)| std::iter::repeat_n(id.name(), n as usize))
            .collect::<Vec<_>>();
        v.sort_unstable();
        v
    });
    for id in [
        "off_the_books",
        "off_the_books",
        "send_a_message",
        "sprint",
        "hedge_fund",
        "tithe",
        "ballista",
    ] {
        let i = rd.iter().position(|&p| p == id).unwrap();
        rd.remove(i);
    }
    let grip = stack.drain(..3).collect::<Vec<_>>();
    let p:Position=serde_json::from_value(json!({
        "id":"refine","side":side,"target":{"kind":"points"},"clicks":1,
        "servers":[{"id":"remote1","ice":[],"root":[{"id":"off_the_books","counters":{"advancement":progress}}]}],
        "corp":{"identity":decks[0]["identity"],"credits":5,"scored":["off_the_books","send_a_message"],
            "hand":["sprint","hedge_fund"],"deck":["tithe","ballista"],"discard":rd},
        "runner":{"identity":decks[1]["identity"],"credits":5,"hand":grip,"deck":stack}
    })).unwrap();
    let mut game = p.open().unwrap();
    game.objective = None;
    game.combine().unwrap();
    let seat = observe(&game);
    let samples = sample(&seat, &lists, 3);
    Trial {
        seat,
        game,
        lists,
        samples,
        history: History {
            belief_weight: Some(0.31),
            ..History::default()
        },
    }
}

fn action<'a>(v: &'a Observation, kind: &str) -> &'a Offer {
    v.offers
        .iter()
        .find(|a| a.kind == kind)
        .unwrap_or_else(|| panic!("{kind}: {:?}", v.offers))
}

#[derive(Debug, PartialEq)]
struct Probe {
    phase: &'static str,
    previous: Option<ActionRow>,
    belief: Option<f64>,
    runs: u8,
}
fn probe(t: &Trial, i: Input<'_>) -> Probe {
    assert_eq!(i.opponent, &t.lists[i.view.side.other() as usize]);
    assert_eq!(i.own, &t.lists[i.view.side as usize]);
    assert!(crate::worlds::rival(i.view).visible_hand.is_empty());
    assert!(!i.features.actions.is_empty());
    Probe {
        phase: i.view.phase,
        previous: i.previous,
        belief: i.history.belief_weight,
        runs: i.history.memory.run_visits("remote1"),
    }
}

fn previous(t: &Trial, a: &Offer) -> ActionRow {
    let v = &t.seat;
    let at = v.offers.iter().position(|x| std::ptr::eq(a, x)).unwrap();
    let e = Evidence::observe(v, &t.history.memory, &t.lists[0]);
    encode_with_selections(v, &context(v, t.lists.each_ref(), &e))
        .unwrap()
        .actions[at]
}

#[test]
fn paired_terminal_results_follow_root_intent_and_reject_incompatible_or_unregistered_branches() {
    let t = trial(Corp, 3);
    let fresh = observe(&t.game);
    // A second, independent enumeration has no reusable action key.
    let score = action(&fresh, "score");
    let sprint = t
        .seat
        .offers
        .iter()
        .find(|a| a.id.is_some_and(|p| p.name() == "sprint"))
        .unwrap();
    let before = t.history.clone();
    let compare = |samples: &[World], actions| {
        leaves(&t.seat, &t.history, samples, actions, |i| probe(&t, i))
    };
    let r = compare(&t.samples, [score, sprint]);
    assert_eq!((r.rejected, r.pairs.len()), (0, 3));
    assert!(
        r.pairs
            .iter()
            .all(|p| p == &[Leaf::Terminal(1), Leaf::Terminal(-1)])
    );
    assert_eq!(t.history, before);
    let mut invalid = t.samples[0].clone();
    invalid.clicks = 2;
    let r = compare(&[invalid, t.samples[1].clone()], [sprint, score]);
    assert_eq!(
        r,
        Comparison {
            pairs: vec![[Leaf::Terminal(-1), Leaf::Terminal(1)]],
            rejected: 1
        }
    );
    let unavailable = Offer {
        kind: OfferKind::Play,
        id: None,
        ..Default::default()
    };
    let r = compare(&t.samples, [score, &unavailable]);
    assert!(r.pairs.is_empty());
    assert_eq!(r.rejected, 3);
    let mut unregistered = t.samples[0].clone();
    std::sync::Arc::make_mut(&mut unregistered.registered)[1].clear();
    let r = leaves(
        &t.seat,
        &t.history,
        &[unregistered],
        [score, sprint],
        |_| panic!("Unregistered leaf"),
    );
    assert!(r.pairs.is_empty());
    assert_eq!(r.rejected, 1);
}

#[test]
fn advance_preserves_current_history_and_credit_gives_runner_a_fresh_decision() {
    let t = trial(Corp, 2);
    let advance = action(&t.seat, "advance");
    let credit = action(&t.seat, "credit");
    let r = leaves(&t.seat, &t.history, &t.samples, [advance, credit], |i| {
        probe(&t, i)
    });
    assert_eq!((r.rejected, r.pairs.len()), (0, 3));
    for [a, b] in r.pairs {
        assert_eq!(
            a,
            Leaf::Decision {
                same: true,
                forced: vec![],
                row: Probe {
                    phase: "action",
                    previous: Some(previous(&t, advance)),
                    belief: Some(0.31),
                    runs: 0
                }
            }
        );
        assert_eq!(
            b,
            Leaf::Decision {
                same: false,
                forced: vec![],
                row: Probe {
                    phase: "action",
                    previous: None,
                    belief: None,
                    runs: 0
                }
            }
        );
    }
}

fn hand(i: Input<'_>) -> Vec<PrintId> {
    i.view.hand.iter().map(|p| p.id.unwrap()).collect()
}
#[test]
fn run_history_stays_private_and_mandatory_draw_updates_only_corp_even_when_order_changes() {
    let mut t = trial(Runner, 2);
    let run = t
        .seat
        .offers
        .iter()
        .find(|a| a.kind == "run" && a.server.as_deref() == Some("remote1"))
        .unwrap();
    let credit = action(&t.seat, "credit");
    let r = leaves(&t.seat, &t.history, &t.samples, [run, credit], |i| {
        probe(&t, i)
    });
    assert_eq!((r.rejected, r.pairs.len()), (0, 3));
    // Reverse which sibling owns the original decision and which one forks
    // it. The opponent's forced path and our remembered visit must agree.
    let mut reversed = leaves(&t.seat, &t.history, &t.samples, [credit, run], |i| {
        probe(&t, i)
    });
    for pair in &mut reversed.pairs {
        pair.swap(0, 1);
    }
    assert_eq!(r, reversed);
    for [a, b] in r.pairs {
        assert_eq!(
            a,
            Leaf::Decision {
                same: true,
                forced: vec![],
                row: Probe {
                    phase: "movement",
                    previous: Some(previous(&t, run)),
                    belief: Some(0.31),
                    runs: 1
                }
            }
        );
        let Leaf::Decision {
            same: false,
            forced,
            row,
        } = b
        else {
            panic!("missing Corp decision")
        };
        assert_eq!(
            forced,
            [Probe {
                phase: "start-window",
                previous: None,
                belief: None,
                runs: 0
            }]
        );
        assert_eq!(row.phase, "action");
        assert!(row.previous.is_some());
        assert_eq!((row.belief, row.runs), (None, 0));
    }
    assert_eq!(t.history.memory.run_visits("remote1"), 0);
    t.game.corp.hand.reverse();
    t.game.corp.deck.reverse();
    t.game.runner.deck.reverse();
    let next = observe(&t.game);
    assert_eq!(
        leaves(
            &next,
            &t.history,
            &sample(&next, &t.lists, 3),
            [run, credit],
            hand
        ),
        leaves(&t.seat, &t.history, &t.samples, [run, credit], hand)
    );
}

#[test]
fn equal_and_weighted_draws_share_keyed_noise_without_replacement() {
    let uniform = vec![0.0; 12];
    let key = "19/runner/7";
    let all = Budget::try_from(12.).unwrap();
    let five = Budget::try_from(5.).unwrap();
    let order = draw_worlds(&uniform, all, key).unwrap();
    assert_ne!(draw_worlds(&uniform, all, "19/runner/8").unwrap(), order);
    let last = order[11];
    let mut weighted = uniform.clone();
    weighted[last] = 1000.;
    let mut promoted = order.clone();
    promoted.rotate_right(1);
    for (scores, mut expected) in [(uniform, order), (weighted, promoted)] {
        let selected = draw_worlds(&scores, five, key).unwrap();
        assert_eq!(selected, expected[..5]);
        assert_eq!(selected.iter().collect::<BTreeSet<_>>().len(), 5);
        assert_eq!(draw_worlds(&scores, all, key).unwrap(), expected);
        assert_eq!(
            draw_worlds(
                &scores.iter().map(|n| n - 5000.).collect::<Vec<_>>(),
                five,
                key
            )
            .unwrap(),
            selected
        );
        assert_eq!(draw_worlds(&scores, five, key).unwrap(), selected);
        expected.sort_unstable();
        assert_eq!(expected, (0..12).collect::<Vec<_>>());
    }
}

#[test]
fn invalid_weights_or_budgets_never_shrink_the_sample() {
    for n in [0., -1., 1.5, 3., f64::NAN, f64::INFINITY] {
        assert_eq!(
            Budget::try_from(n).and_then(|b| draw_worlds(&[0., 0.], b, "deal")),
            Err(INVALID)
        );
    }
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            draw_worlds(&[0., value], Budget::try_from(1.).unwrap(), "deal"),
            Err(INVALID)
        );
    }
}

#[test]
fn paired_moves_share_the_sampled_hq_and_mandatory_draw_for_either_selection_method() {
    let t = trial(Runner, 2);
    let credit = action(&t.seat, "credit");
    let draw = action(&t.seat, "draw");
    let pool = sample(&t.seat, &t.lists, 12);
    let before = t.history.clone();
    for weights in [vec![0.; 12], (0..12).map(|i| -f64::from(i)).collect()] {
        let selected = draw_worlds(&weights, Budget::try_from(4.).unwrap(), "11/runner/5")
            .unwrap()
            .into_iter()
            .map(|i| pool[i].clone())
            .collect::<Vec<_>>();
        assert_eq!(
            selected
                .iter()
                .map(|x| &x.seed)
                .collect::<BTreeSet<_>>()
                .len(),
            4
        );
        for moves in [[draw, credit], [credit, draw]] {
            let r = leaves(&t.seat, &t.history, &selected, moves, hand);
            assert_eq!((r.rejected, r.pairs.len()), (0, 4));
            for (w, pair) in selected.iter().zip(r.pairs) {
                let hq = &w.deal.hands[0];
                let mut row = hq.clone();
                row.push(w.deal.decks[0][0]);
                for leaf in pair {
                    assert_eq!(
                        leaf,
                        Leaf::Decision {
                            same: false,
                            row: row.clone(),
                            forced: vec![hq.clone()]
                        }
                    );
                }
            }
        }
    }
    assert_eq!(t.history, before);
}
