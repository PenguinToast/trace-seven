//! Small policy trees independently exercise decisions before and after
//! uncertainty. The model contains no game internals.
use super::*;
type State = &'static str;
type Edge = Move<State, State>;
const START: State = "start";
const CEILING: f64 = 12.;

struct Tree<F> {
    moves: F,
    fallback: fn(State) -> f64,
    keyed: bool,
}
impl<F: Fn(State) -> Vec<Edge>> Tree<F> {
    fn new(moves: F) -> Self {
        Self {
            moves,
            fallback: |_| f64::NEG_INFINITY,
            keyed: true,
        }
    }
    fn best(&self, limit: usize) -> Arc<Proof<State>> {
        search(self, START, limit, |_| false).best.unwrap()
    }
    fn upper(&self, limit: usize) -> f64 {
        upper_bound(self, START, limit, CEILING, None)
    }
}
impl<F: Fn(State) -> Vec<Edge>> Model for Tree<F> {
    type State = State;
    type Action = State;
    type Key = State;
    fn key(&self, s: &&'static str) -> Option<State> {
        self.keyed.then_some(s)
    }
    fn moves(&self, s: &&'static str) -> impl IntoIterator<Item = Edge> {
        (self.moves)(s)
    }
    fn fallback(&self, s: &&'static str) -> f64 {
        (self.fallback)(s)
    }
}

fn draw(hit: f64, miss: f64, unknown: bool, safe: f64) -> Tree<impl Fn(State) -> Vec<Edge>> {
    Tree::new(move |s| match s {
        START => vec![
            Edge::terminal("central", safe),
            Edge::chance(
                "draw",
                [
                    Outcome::new(hit, Some("breaker")),
                    Outcome::new(miss, (!unknown).then_some("blank")),
                ],
            ),
        ],
        "breaker" | "blank" => vec![
            Edge::terminal("bank", 1.),
            Edge::replies(
                "remote",
                [
                    Some("dark"),
                    Some(if s == "breaker" { "break" } else { "stop" }),
                ],
            ),
        ],
        _ => vec![Edge::terminal(
            s,
            match s {
                "dark" => 12.,
                "break" => 8.,
                _ => 0.,
            },
        )],
    })
}

#[test]
fn adapt_the_attack_to_the_draw_but_price_the_best_legal_defense() {
    let p = draw(0.75, 0.25, false, 4.).best(40);
    assert_eq!(p.action, "draw");
    assert_eq!(p.probabilities.as_deref(), Some([0.75, 0.25].as_slice()));
    let actions = |p: &Proof<State>| p.replies.iter().map(|p| p.action).collect::<Vec<_>>();
    assert_eq!(actions(&p), ["remote", "bank"]);
    assert_eq!(p.replies[0].probabilities, None);
    assert_eq!(actions(&p.replies[0]), ["dark", "break"]);
    assert!((p.value - (0.75 * 7.99 + 0.25 - 0.01)).abs() < 1e-9);
    assert_eq!(draw(0.4, 0.6, false, 4.).best(40).action, "central");
}

#[test]
fn commit_to_the_rez_before_the_random_damage_card_is_known() {
    let tree = Tree::new(|s| match s {
        START => vec![
            Edge::terminal("save", 3.),
            Edge::replies("attack", [Some("rez"), Some("dark")]),
        ],
        "rez" => vec![Edge::chance(
            "damage",
            [
                Outcome::new(0.5, Some("keep breaker")),
                Outcome::new(0.5, Some("lose breaker")),
            ],
        )],
        _ => vec![Edge::terminal(
            s,
            match s {
                "dark" => 4.,
                "keep breaker" => 10.,
                _ => 0.,
            },
        )],
    });
    let best = tree.best(12);
    assert_eq!(best.action, "attack");
    assert_eq!(best.value, 3.99);
}

#[test]
fn incomplete_distributions_and_unpriced_misses_cannot_prove_a_run() {
    assert_eq!(draw(0.95, 0.05, true, 4.).best(40).action, "central");
    for miss in [0., 0.1, -1., f64::NAN] {
        assert_eq!(draw(0.95, miss, false, 4.).best(40).action, "central");
    }
    assert_eq!(draw(0.95, 0.05, false, 4.).best(2).action, "central");
    let certain = draw(1., 0., true, 4.).best(40);
    assert_eq!(certain.action, "draw");
    assert_eq!(certain.probabilities.as_deref(), Some([1.].as_slice()));
    assert_eq!(certain.replies.len(), 1);
}

#[test]
fn returning_to_the_same_decision_cannot_reroll_the_result() {
    let tree = Tree::new(|s| {
        if s == "hit" {
            vec![Edge::terminal("steal", 100.)]
        } else {
            vec![
                Edge::terminal("bank", 1.),
                Edge::chance(
                    "try",
                    [
                        Outcome::new(0.5, Some("hit")),
                        Outcome::new(0.5, Some(START)),
                    ],
                ),
            ]
        }
    });
    assert_eq!(tree.best(10).action, "bank");
}

#[test]
fn a_complete_bound_equals_the_proof_and_shorter_search_stays_optimistic() {
    let tree = draw(0.75, 0.25, false, 3.);
    let best = tree.best(40);
    assert_eq!(best.action, "draw");
    assert_eq!(tree.upper(40), best.value);
    for limit in 0..20 {
        assert!(tree.upper(limit) >= best.value);
    }
}

#[test]
fn retain_unpriced_chance_mass_before_committing_to_jack_out() {
    let tree = Tree::new(|s| {
        if s == START {
            vec![
                Edge::terminal("jack", 4.),
                Edge::chance(
                    "continue",
                    [Outcome::new(0.5, Some("known")), Outcome::new(0.25, None)],
                ),
            ]
        } else {
            vec![Edge::terminal("finish", 2.)]
        }
    });
    let best = tree.best(40);
    assert_eq!(best.action, "jack");
    let upper = tree.upper(40);
    assert_eq!(upper, 0.5 * 2. + 0.5 * CEILING - STEP_PENALTY);
    assert_eq!(tree.upper(4), upper);
    assert!(upper > best.value);
}

#[test]
fn one_affordable_stopping_rez_can_bound_an_incomplete_defense() {
    let mut tree = Tree::new(|s| {
        if s == START {
            vec![
                Edge::replies("attack", [Some("wall"), None]),
                Edge::replies("illegal bypass", []),
                Edge::chance("empty stack", []),
            ]
        } else {
            vec![]
        }
    });
    assert_eq!(tree.upper(40), f64::NEG_INFINITY);
    tree.fallback = |s| if s == "wall" { 2. } else { 1. };
    assert_eq!(tree.upper(40), 2. - STEP_PENALTY);
}

#[test]
fn a_cycle_or_fresh_unkeyed_continuation_keeps_the_bound_optimistic() {
    let mut tree = Tree::new(|s| {
        vec![
            Edge::terminal("wait", 1.),
            Edge::replies("repeat", [Some(s)]),
        ]
    });
    assert_eq!(tree.best(40).value, 1.);
    assert_eq!(tree.upper(40), CEILING - STEP_PENALTY);
    tree.keyed = false;
    assert!(tree.upper(8) > 11.);
}
