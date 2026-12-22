use super::integer;

type Bids = [f64; 3];

// For each pure opposing bid, evaluate the expected payoff of our mixture.
// Enumerate vertices in the same order as the public policy so near ties
// select the same bid for a fixed private roll.
pub(super) fn mix(words: &mut [f64]) -> Option<()> {
    let &[n, m, ref data @ ..] = &*words else {
        return None;
    };
    let n = integer(n, 3)?;
    let m = integer(m, 3)?;
    if n == 0 || m == 0 || data.len() != n * m || !data.iter().all(|p| p.is_finite()) {
        return None;
    }
    let mut rows = [[0.; 3]; 3];
    for (row, values) in rows.iter_mut().zip(data.chunks_exact(m)) {
        row[..m].copy_from_slice(values);
    }
    let mut best = [0.; 3];
    let mut value = f64::NEG_INFINITY;
    let mut consider = |weights: Bids| {
        let total: f64 = weights[..n].iter().sum();
        if total == 0. {
            return;
        }
        let p = weights.map(|w| w / total);
        if p.iter().any(|&w| w < 0. || !w.is_finite()) {
            return;
        }
        let mut rewards = [0.; 3];
        for (weight, row) in p.iter().zip(&rows) {
            for (reward, value) in rewards.iter_mut().zip(row) {
                *reward += weight * value;
            }
        }
        let floor = rewards[..m].iter().copied().fold(f64::INFINITY, f64::min);
        if floor > value + 1e-9 {
            best = p;
            value = floor;
        }
    };
    for i in 0..n {
        let mut weights = [0.; 3];
        weights[i] = 1.;
        consider(weights);
    }
    for a in 0..m {
        for b in 0..a {
            let d = rows.map(|r| r[a] - r[b]);
            for i in 0..n {
                for j in 0..i {
                    if d[i] * d[j] < 0. {
                        let mut weights = [0.; 3];
                        weights[i] = d[j];
                        weights[j] = -d[i];
                        consider(weights);
                    }
                }
            }
        }
    }
    if n == 3 && m == 3 {
        // Interior optimum at the intersection of three equal payoffs.
        let a = rows.map(|r| r[1] - r[0]);
        let b = rows.map(|r| r[2] - r[0]);
        consider([
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]);
    }
    words[..n].copy_from_slice(&best[..n]);
    Some(())
}
