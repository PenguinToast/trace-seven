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
    Game,
    observation::{Observation, Offer},
    priority::{self, Decision, Mode},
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

pub(crate) fn next(g: &mut Game) -> Option<()> {
    for _ in 0..128 {
        if g.is_finished() {
            return Some(());
        }
        let menu = g.actions();
        match priority::policy(g, &menu, Mode::Smart, true) {
            Decision::Stop => return Some(()),
            Decision::Combine => {
                g.combine().ok()?;
                return Some(());
            }
            Decision::Pass(i) => {
                g.apply_automatic(menu.get(i)?.clone()).ok()?;
            }
        }
    }
    None
}

fn advance<T>(
    v: &Observation,
    history: &History,
    world: &World,
    action: &Offer,
    pack: &impl Fn(Input<'_>) -> T,
) -> Option<Leaf<T>> {
    let branch = world.branch(v)?;
    let selected = branch.resolve(action)?;
    let mut histories = [History::default(), History::default()];
    histories[v.side as usize] = History {
        memory: history
            .memory
            .in_branch(v, &branch.view, &branch.addresses)?,
        belief_weight: history.belief_weight,
    };
    let mut paths: [Vec<T>; 2] = Default::default();
    let mut previous = [None, None];
    let mut g = branch.game;
    let lists = world.registered.as_ref().each_ref();
    for step in 0..=129 {
        if let Some(end) = g.result() {
            return Some(Leaf::Terminal(
                end.winning_side()
                    .map_or(0, |winner| if winner == v.side { 1 } else { -1 }),
            ));
        }
        let seat = g.side;
        let i = seat as usize;
        let menu = g.actions();
        let view = g.observe(seat, &menu).ok()?;
        let history = &mut histories[i];
        history.memory = history.memory.observed(&view);
        let e = if step == 0 {
            branch.evidence.clone()
        } else {
            Evidence::observe(&view, &history.memory, lists[0])
        };
        let mut ctx = context(&view, lists, &e);
        ctx.previous = previous[i];
        let features = encode_with_selections(&view, &ctx).ok()?;
        let own = lists[i];
        let opponent = lists[seat.other() as usize];
        let pick = if step == 0 {
            selected
        } else {
            let row = pack(Input {
                view: &view,
                history,
                previous: previous[i],
                own,
                opponent,
                features: &features,
            });
            if features.actions.len() > 1 {
                return Some(Leaf::Decision {
                    same: seat == v.side,
                    row,
                    forced: std::mem::take(&mut paths[i]),
                });
            }
            if step > 128 || menu.len() != 1 || features.actions.len() != 1 {
                return None;
            }
            paths[i].push(row);
            0
        };
        previous[i] = Some(*features.actions.get(pick)?);
        history.memory = trace7_ai::memory_after(
            &view,
            &history.memory,
            trace7_ai::Context {
                own: Some(own),
                opponent: Some(opponent),
                level: 2,
                practice: true,
                roll: None,
            },
            pick,
        )
        .ok()?;
        g.apply(menu.get(pick)?.clone()).ok()?;
        next(&mut g)?;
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
            let run = |a| advance(v, history, world, a, &pack);
            Some([run(actions[0])?, run(actions[1])?])
        })
        .collect();
    Comparison {
        rejected: samples.len() - pairs.len(),
        pairs,
    }
}
