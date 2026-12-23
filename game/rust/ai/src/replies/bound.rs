//! Bounded optimistic proof. One priced defense is enough to cap a move.
//! Unknown chance mass still receives the best possible valuation.
use super::*;
struct Bound<'a, M: Model> {
    model: &'a M,
    ceiling: f64,
    seen: HashMap<M::Key, f64>,
    left: usize,
}

impl<M: Model> Bound<'_, M> {
    fn visit(&mut self, state: M::State, depth: usize, cutoff: f64) -> f64 {
        let ceiling = self.ceiling;
        if depth >= 64 || self.left == 0 {
            return ceiling;
        }
        let key = self.model.key(&state);
        if let Some(k) = &key
            && let Some(v) = self.seen.get(k)
        {
            return *v;
        }
        if let Some(k) = key.clone() {
            self.seen.insert(k, ceiling);
        }
        let mut best = self.model.fallback(&state);
        if best >= cutoff {
            return ceiling;
        }
        let mut pending = vec![];
        for m in self.model.moves(&state) {
            if self.left == 0 {
                return ceiling;
            }
            self.left -= 1;
            match m.result {
                Transition::Terminal(v) => best = best.max(v),
                Transition::Branch { outcomes, chance } => pending.push((outcomes, chance)),
            }
            if best >= cutoff {
                return ceiling;
            }
        }
        for (outcomes, chance) in pending {
            if best >= ceiling - STEP_PENALTY {
                break;
            }
            let mut price = ceiling;
            if self.left > 0 {
                let (mut count, mut mass, mut sum) = (0, 0., 0.);
                for outcome in outcomes {
                    self.left -= 1;
                    count += 1;
                    if chance && !(0. ..=1.).contains(&outcome.probability) {
                        mass = f64::INFINITY;
                        break;
                    }
                    if !chance || outcome.probability > 0. {
                        let child = outcome
                            .state
                            .map_or(ceiling, |s| self.visit(s, depth + 1, ceiling));
                        if chance {
                            mass += outcome.probability;
                            sum += outcome.probability * child;
                        } else {
                            price = price.min(child);
                            if price - STEP_PENALTY <= best {
                                break;
                            }
                        }
                    }
                    if self.left == 0 {
                        break;
                    }
                }
                if count == 0 {
                    price = f64::NEG_INFINITY;
                } else if chance && mass <= 1. + f64::EPSILON * count as f64 {
                    price = if mass >= 1. {
                        sum / mass
                    } else {
                        sum + (1. - mass) * ceiling
                    };
                }
            }
            best = best.max(price - STEP_PENALTY);
            if best >= cutoff {
                return ceiling;
            }
        }
        if let Some(k) = key {
            self.seen.insert(k, best);
        }
        best
    }
}

/// A finite ceiling must bound all reachable terminal and fallback scores.
/// Unvisited root moves retain the ceiling if the cutoff is met.
pub fn upper_bound<M: Model>(
    model: &M,
    start: M::State,
    limit: usize,
    ceiling: f64,
    cutoff: Option<f64>,
) -> f64 {
    assert!(
        ceiling.is_finite(),
        "a bounded search needs a finite ceiling"
    );
    Bound {
        model,
        ceiling,
        seen: HashMap::new(),
        left: limit,
    }
    .visit(start, 0, cutoff.unwrap_or(ceiling).min(ceiling))
}
