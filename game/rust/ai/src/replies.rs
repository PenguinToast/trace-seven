//! Bounded planning over a seat's possible observations. A player picks a
//! move before seeing the opponent's reply. Only a verified distribution
//! permits averaging, and only a complete response can justify committing.
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, HashSet},
    hash::Hash,
    sync::Arc,
};

mod bound;
pub use bound::upper_bound;

pub const STEP_PENALTY: f64 = 0.01;

/// None denotes an unpriced branch, distinct from no legal replies.
pub struct Outcome<S> {
    pub state: Option<S>,
    pub probability: f64,
}

impl<S> Outcome<S> {
    pub fn new(probability: f64, state: Option<S>) -> Self {
        Self { state, probability }
    }
}

type Branches<S> = Box<dyn Iterator<Item = Outcome<S>>>;

pub struct Move<S, A> {
    pub action: A,
    pub priority: i32,
    result: Transition<S>,
}

enum Transition<S> {
    Terminal(f64),
    Branch { outcomes: Branches<S>, chance: bool },
}

impl<S: 'static, A> Move<S, A> {
    pub fn terminal(action: A, value: f64) -> Self {
        Self {
            action,
            priority: 0,
            result: Transition::Terminal(value),
        }
    }

    /// The opponent chooses the least favorable feasible observation.
    pub fn replies<I>(action: A, replies: I) -> Self
    where
        I: IntoIterator<Item = Option<S>>,
        I::IntoIter: 'static,
    {
        let outcomes = Box::new(replies.into_iter().map(|s| Outcome::new(1., s)));
        Self {
            action,
            priority: 0,
            result: Transition::Branch {
                outcomes,
                chance: false,
            },
        }
    }

    /// Samples have to cover all the probability mass, including misses.
    pub fn chance<I>(action: A, samples: I) -> Self
    where
        I: IntoIterator<Item = Outcome<S>>,
        I::IntoIter: 'static,
    {
        Self {
            action,
            priority: 0,
            result: Transition::Branch {
                outcomes: Box::new(samples.into_iter()),
                chance: true,
            },
        }
    }
}

/// State and keys must be derived from the acting seat's visible facts.
pub trait Model {
    type State;
    type Action: Clone;
    type Key: Eq + Hash + Clone;
    fn key(&self, state: &Self::State) -> Option<Self::Key>;
    fn moves(
        &self,
        state: &Self::State,
    ) -> impl IntoIterator<Item = Move<Self::State, Self::Action>>;
    fn priority(&self, _: &Self::State) -> i32 {
        0
    }
    fn fallback(&self, _: &Self::State) -> f64 {
        f64::NEG_INFINITY
    }
}

#[derive(Debug)]
pub struct Proof<A> {
    pub action: A,
    pub value: f64,
    pub replies: Vec<Arc<Self>>,
    pub probabilities: Option<Vec<f64>>,
}

pub struct Search<A> {
    pub best: Option<Arc<Proof<A>>>,
    pub expanded: usize,
    pub work: usize,
}

struct Node<A> {
    proof: Option<Arc<Proof<A>>>,
    parents: Vec<usize>,
}

struct Edge<S, A> {
    parent: usize,
    action: A,
    outcomes: Branches<S>,
    probabilities: Option<Vec<f64>>,
    children: Vec<usize>,
    complete: bool,
}

impl<S, A: Clone> Edge<S, A> {
    fn backup(&self, nodes: &[Node<A>]) -> Option<Proof<A>> {
        if self.children.is_empty() {
            return None;
        }
        let replies = self
            .children
            .iter()
            .map(|&i| nodes[i].proof.clone())
            .collect::<Option<Vec<_>>>()?;
        let value = if let Some(weights) = &self.probabilities {
            let mass = weights.iter().sum::<f64>();
            if (mass - 1.).abs() > f64::EPSILON * weights.len() as f64 {
                return None;
            }
            replies
                .iter()
                .zip(weights)
                .map(|(p, w)| p.value * w)
                .sum::<f64>()
                / mass
        } else {
            replies
                .iter()
                .map(|p| p.value)
                .fold(f64::INFINITY, f64::min)
        };
        Some(Proof {
            action: self.action.clone(),
            value: value - STEP_PENALTY,
            replies,
            probabilities: self.probabilities.clone(),
        })
    }
}

struct Graph<'a, M: Model> {
    model: &'a M,
    states: HashMap<M::Key, usize>,
    nodes: Vec<Node<M::Action>>,
    edges: Vec<Edge<M::State, M::Action>>,
    queue: BinaryHeap<(i32, Reverse<usize>)>,
}

impl<M: Model> Graph<'_, M> {
    fn cycle(&self, parent: usize, child: usize) -> bool {
        let mut todo = vec![parent];
        let mut seen = HashSet::new();
        while let Some(i) = todo.pop() {
            if i == child {
                return true;
            }
            if seen.insert(i) {
                todo.extend(self.nodes[i].parents.iter().map(|&p| self.edges[p].parent));
            }
        }
        false
    }

    fn expand(&mut self, state: M::State, parent: Option<usize>) -> Option<usize> {
        let key = self.model.key(&state);
        if let Some(&child) = key.as_ref().and_then(|k| self.states.get(k)) {
            return (!parent.is_some_and(|p| self.cycle(p, child))).then_some(child);
        }
        let index = self.nodes.len();
        self.nodes.push(Node {
            proof: None,
            parents: vec![],
        });
        if let Some(k) = key {
            self.states.insert(k, index);
        }
        let bias = self.model.priority(&state);
        for m in self.model.moves(&state) {
            match m.result {
                Transition::Terminal(value) => self.improve(
                    index,
                    Proof {
                        action: m.action,
                        value,
                        replies: vec![],
                        probabilities: None,
                    },
                ),
                Transition::Branch { outcomes, chance } => {
                    self.queue
                        .push((bias.saturating_add(m.priority), Reverse(self.edges.len())));
                    self.edges.push(Edge {
                        parent: index,
                        action: m.action,
                        outcomes,
                        probabilities: chance.then(Vec::new),
                        children: vec![],
                        complete: false,
                    });
                }
            }
        }
        Some(index)
    }

    /// Each outstanding branch waits for one child. A better proof for a
    /// previously solved state propagates to all its completed dependents.
    fn improve(&mut self, i: usize, proof: Proof<M::Action>) {
        let mut changed = vec![(i, proof)];
        while let Some((i, p)) = changed.pop() {
            let node = &mut self.nodes[i];
            if p.value.is_nan()
                || p.value <= node.proof.as_ref().map_or(f64::NEG_INFINITY, |p| p.value)
            {
                continue;
            }
            let first = node.proof.replace(Arc::new(p)).is_none();
            for &e in &self.nodes[i].parents {
                let edge = &self.edges[e];
                if edge.complete {
                    if let Some(next) = edge.backup(&self.nodes) {
                        changed.push((edge.parent, next));
                    }
                } else if first {
                    self.queue.push((i32::MAX, Reverse(e)));
                }
            }
        }
    }

    fn admit(&mut self, i: usize) {
        let edge = &mut self.edges[i];
        let Some(outcome) = edge.outcomes.next() else {
            edge.complete = true;
            if let Some(p) = edge.backup(&self.nodes) {
                let parent = edge.parent;
                self.improve(parent, p);
            }
            return;
        };
        if let Some(weights) = &mut edge.probabilities {
            if !(0. ..=1.).contains(&outcome.probability) {
                return;
            }
            if outcome.probability == 0. {
                self.queue.push((i32::MAX, Reverse(i)));
                return;
            }
            weights.push(outcome.probability);
        }
        let parent = edge.parent;
        if let Some(s) = outcome.state
            && let Some(child) = self.expand(s, Some(parent))
        {
            self.edges[i].children.push(child);
            self.nodes[child].parents.push(i);
            if self.nodes[child].proof.is_some() {
                self.queue.push((i32::MAX, Reverse(i)));
            }
        }
    }
}

/// Priority allocates work only. Missing, impossible or cyclic policies
/// cannot justify a better score, even when the search budget expires.
pub fn search<M: Model>(
    model: &M,
    start: M::State,
    limit: usize,
    sufficient: impl Fn(&Proof<M::Action>) -> bool,
) -> Search<M::Action> {
    let mut g = Graph {
        model,
        states: HashMap::new(),
        nodes: vec![],
        edges: vec![],
        queue: BinaryHeap::new(),
    };
    let root = g
        .expand(start, None)
        .expect("a fresh root cannot form a cycle");
    let mut work = 0;
    while work < limit
        && let Some((_, Reverse(e))) = g.queue.pop()
    {
        g.admit(e);
        work += 1;
        if g.nodes[root].proof.as_deref().is_some_and(&sufficient) {
            break;
        }
    }
    Search {
        best: g.nodes[root].proof.take(),
        expanded: g.nodes.len(),
        work,
    }
}

#[cfg(test)]
mod tests;
