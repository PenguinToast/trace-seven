//! Compare two legal intents in a common hypothetical deal. The executor
//! owns the game. The feature callback gets only each acting seat's inputs.
use crate::{
    features::{ActionRow, Encoded, encode_with_selections},
    hypotheses::context,
    worlds::{Evidence, World},
};
use sha2::{Digest, Sha256};
use trace7_ai::{List, Memory};
use trace7_rules::{
    DecisionPoint, Side,
    observation::{Observation, Offer},
};
#[cfg(test)]
mod tests;

/// Typed after validating a numeric configuration at the boundary.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Budget(usize);
const INVALID: &str = "Invalid joint proposal weights";
impl TryFrom<f64> for Budget {
    type Error = &'static str;
    fn try_from(n: f64) -> Result<Self, Self::Error> {
        if !n.is_finite() || n.fract() != 0.0 || n < 1. || n > u32::MAX as f64 {
            return Err(INVALID);
        }
        Ok(Self(n as usize))
    }
}

/// Gumbel top-k uses the same keyed uniform per proposal regardless of
/// scoring method. Stable ties preserve pairing even at extreme weights.
pub fn draw_worlds(weights: &[f64], budget: Budget, key: &str) -> Result<Vec<usize>, &'static str> {
    if budget.0 > weights.len() || weights.iter().any(|n| !n.is_finite()) {
        return Err(INVALID);
    }
    let mut draws = weights
        .iter()
        .enumerate()
        .map(|(i, &w)| {
            let digest = Sha256::digest(format!("refine/{key}/{i}").as_bytes());
            let bits = u32::from_le_bytes(digest[..4].try_into().unwrap());
            let u = (f64::from(bits) + 0.5) / 4294967296.0;
            (i, w - (-u.ln()).ln())
        })
        .collect::<Vec<_>>();
    draws.sort_by(|(_, a), (_, b)| b.total_cmp(a));
    Ok(draws[..budget.0].iter().map(|(i, _)| *i).collect())
}

#[derive(Default, Debug, Clone, PartialEq)]
pub struct History {
    pub memory: Memory,
    pub belief_weight: Option<f64>,
}

pub struct Input<'a> {
    pub view: &'a Observation,
    pub own: &'a List,
    pub opponent: &'a List,
    pub history: &'a History,
    pub previous: Option<ActionRow>,
    pub features: &'a Encoded,
}

#[derive(Debug, PartialEq)]
pub enum Leaf<T> {
    Terminal(i8),
    Decision { same: bool, row: T, forced: Vec<T> },
}
#[derive(Debug, PartialEq)]
pub struct Comparison<T> {
    pub pairs: Vec<[Leaf<T>; 2]>,
    pub rejected: usize,
}

/// Both samplers stop on the same decisions and reject a world if the
/// automatic pass chain has not reached a decision in 128 iterations.
pub(crate) fn next(point: DecisionPoint) -> Option<DecisionPoint> {
    point
        .settle_smart_with_limit(128)
        .ok()
        .map(|(next, _)| next)
}

fn remember(view: &Observation, memory: &Memory, lists: [&List; 2], pick: usize) -> Option<Memory> {
    trace7_ai::memory_after(
        view,
        memory,
        trace7_ai::Context {
            own: Some(lists[view.side as usize]),
            opponent: Some(lists[view.side.other() as usize]),
            level: 2,
            practice: true,
            roll: None,
        },
        pick,
    )
    .ok()
}

fn advance<T>(
    mut point: DecisionPoint,
    root: Side,
    history: History,
    selected: ActionRow,
    lists: [&List; 2],
    pack: &impl Fn(Input<'_>) -> T,
) -> Option<Leaf<T>> {
    let mut histories = [History::default(), History::default()];
    histories[root as usize] = history;
    let mut paths: [Vec<T>; 2] = Default::default();
    let mut previous = [None, None];
    previous[root as usize] = Some(selected);
    // The root choice has been played. Allow up to 128 forced moves
    // followed by one observation of the resulting decision or outcome.
    for step in 1..=129 {
        point = next(point)?;
        if let Some(end) = point.game().result() {
            return Some(Leaf::Terminal(
                end.winning_side()
                    .map_or(0, |winner| if winner == root { 1 } else { -1 }),
            ));
        }
        let view = point.observation().ok()?;
        let i = view.side as usize;
        let history = &mut histories[i];
        history.memory = history.memory.observed(&view);
        let e = Evidence::observe(&view, &history.memory, lists[0]);
        let mut ctx = context(&view, lists, &e);
        ctx.previous = previous[i];
        let features = encode_with_selections(&view, &ctx).ok()?;
        let row = pack(Input {
            view: &view,
            history,
            previous: previous[i],
            own: lists[i],
            opponent: lists[view.side.other() as usize],
            features: &features,
        });
        if features.actions.len() > 1 {
            return Some(Leaf::Decision {
                same: view.side == root,
                row,
                forced: std::mem::take(&mut paths[i]),
            });
        }
        if step > 128 || point.menu().len() != 1 || features.actions.len() != 1 {
            return None;
        }
        paths[i].push(row);
        previous[i] = Some(features.actions[0]);
        history.memory = remember(&view, &history.memory, lists, 0)?;
        point = point.play(0).ok()?;
    }
    None
}

/// Both children must be valid. A partially successful pair would bias a
/// comparison towards the action with fewer incompatible positions.
pub fn leaves<T>(
    v: &Observation,
    history: &History,
    samples: &[World],
    actions: [&Offer; 2],
    pack: impl Fn(Input<'_>) -> T,
) -> Comparison<T> {
    let pairs: Vec<_> = samples
        .iter()
        .filter_map(|world| {
            let start = world.decision(v)?;
            let lists = world.registered.as_ref().each_ref();
            let initial = history
                .memory
                .in_branch(v, &start.view, &start.addresses)?
                .observed(&start.view);
            let ctx = context(&start.view, lists, &start.evidence);
            let features = encode_with_selections(&start.view, &ctx).ok()?;
            let run = |point: DecisionPoint, pick| {
                let branch = History {
                    memory: remember(&start.view, &initial, lists, pick)?,
                    belief_weight: history.belief_weight,
                };
                let row = *features.actions.get(pick)?;
                advance(point.play(pick).ok()?, v.side, branch, row, lists, &pack)
            };
            let first = start.resolve(actions[0])?;
            let left = run(start.game.clone(), first)?;
            let second = start.resolve(actions[1])?;
            Some([left, run(start.game, second)?])
        })
        .collect();
    Comparison {
        rejected: samples.len() - pairs.len(),
        pairs,
    }
}
