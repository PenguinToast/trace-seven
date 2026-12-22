use super::integer;

const MAX_LAYERS: usize = 5;
const MAX_PRINTS: usize = 64;

struct Worlds<'a> {
    output: &'a mut [f64],
    layers: usize,
    chosen: [usize; MAX_LAYERS],
    used: usize,
}

impl Worlds<'_> {
    fn emit(&mut self, probability: f64) -> bool {
        let width = self.layers + 1;
        let start = width * self.used;
        let Some(row) = self.output.get_mut(start..start + width) else {
            return false;
        };
        row[0] = probability;
        for (slot, &id) in row[1..].iter_mut().zip(&self.chosen) {
            *slot = id as f64;
        }
        self.used += 1;
        true
    }

    fn visit(&mut self, counts: &mut [usize], remaining: usize, depth: usize, weight: f64) -> bool {
        if depth == self.layers {
            return self.emit(weight);
        }
        for id in 0..counts.len() {
            if counts[id] == 0 {
                continue;
            }
            let share = counts[id] as f64 / remaining as f64;
            self.chosen[depth] = id;
            counts[id] -= 1;
            let fits = self.visit(counts, remaining - 1, depth + 1, weight * share);
            counts[id] += 1;
            if !fits {
                return false;
            }
        }
        true
    }

    fn stratify(&mut self, counts: &[usize], total: usize, limit: usize) {
        let share = 1. / limit as f64;
        let strides = [
            share,
            std::f64::consts::SQRT_2,
            3_f64.sqrt(),
            5_f64.sqrt(),
            7_f64.sqrt(),
        ];
        self.used = 0;
        let mut left = [0; MAX_PRINTS];
        for i in 0..limit {
            left[..counts.len()].copy_from_slice(counts);
            for (depth, &stride) in strides[..self.layers].iter().enumerate() {
                let quantile = ((i as f64 + 0.5) * stride).fract();
                let mut rank = (quantile * (total - depth) as f64) as usize;
                // Selecting by rank in the remaining counts avoids building
                // and splicing a deck of physical copies for each world.
                for (id, copies) in left[..counts.len()].iter_mut().enumerate() {
                    if rank < *copies {
                        self.chosen[depth] = id;
                        *copies -= 1;
                        break;
                    }
                    rank -= *copies;
                }
            }
            self.emit(share);
        }
    }
}

// Each row is a probability followed by title indices, outermost first.
// Preserve exact order for small pools, stratify larger ones reproducibly.
pub(super) fn assignments(words: &mut [f64]) -> Option<()> {
    let &[layers, limit, n, ref pool @ ..] = &*words else {
        return None;
    };
    let layers = integer(layers, MAX_LAYERS)?;
    let limit = integer(limit, 24)?;
    let n = integer(n, MAX_PRINTS)?;
    let mut counts = [0; MAX_PRINTS];
    for (slot, &c) in counts.iter_mut().zip(pool.get(..n)?) {
        *slot = integer(c, 512)?;
    }
    let total = counts.iter().sum();
    if limit == 0 || layers == 0 || total < layers {
        return None;
    }
    let mut worlds = Worlds {
        output: words.get_mut(1..1 + (layers + 1) * limit)?,
        layers,
        chosen: [0; MAX_LAYERS],
        used: 0,
    };
    if !worlds.visit(&mut counts[..n], total, 0, 1.) {
        worlds.stratify(&counts[..n], total, limit);
    }
    words[0] = worlds.used as f64;
    Some(())
}
