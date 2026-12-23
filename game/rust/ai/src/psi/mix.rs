use super::{Bid, Contest, History, Outcome};

// At most three bids per seat. Extreme points of the lower envelope are
// pure bids, intersections on an edge, or a tie between all three columns.
pub(super) type Weights = [f64; 3];
pub(super) type Matrix = [Weights; 3];

pub(super) fn mix(rows: &[Weights], columns: usize) -> Weights {
    let mut best = [0.; 3];
    let mut value = f64::NEG_INFINITY;
    let mut consider = |weights: Weights| {
        let total = weights.iter().sum::<f64>();
        if total == 0. {
            return;
        }
        let p = weights.map(|w| w / total);
        if p.iter().any(|&w| w < 0.) {
            return;
        }
        let floor = (0..columns)
            .map(|j| rows.iter().zip(p).map(|(r, w)| r[j] * w).sum())
            .fold(f64::INFINITY, f64::min);
        if floor > value + 1e-9 {
            best = p;
            value = floor;
        }
    };
    for i in 0..rows.len() {
        let mut unit = [0.; 3];
        unit[i] = 1.;
        consider(unit);
    }
    for a in 0..columns {
        for b in 0..a {
            let diff = |i: usize| rows[i][a] - rows[i][b];
            for i in 0..rows.len() {
                for j in 0..i {
                    if diff(i) * diff(j) < 0. {
                        let mut edge = [0.; 3];
                        edge[i] = diff(j);
                        edge[j] = -diff(i);
                        consider(edge);
                    }
                }
            }
        }
    }
    if rows.len() == 3 && columns == 3 {
        let a = |i: usize| rows[i][1] - rows[i][0];
        let b = |i: usize| rows[i][2] - rows[i][0];
        consider([
            a(1) * b(2) - a(2) * b(1),
            a(2) * b(0) - a(0) * b(2),
            a(0) * b(1) - a(1) * b(0),
        ]);
    }
    best
}

// Survival has priority over value. If a reply always wins for the
// opponent, balance against the remaining replies, then allow the last
// eight comparable voluntary bids to influence at most half the mix.
pub(super) fn decisive(
    bids: &[Bid],
    contest: Contest,
    history: &History,
    win: Outcome,
    loss: Outcome,
) -> Option<Weights> {
    let replies = usize::from(contest.limit) + 1;
    for survival in [true, false] {
        let succeeds = |b: &Bid, j: usize| {
            if survival {
                b.outcomes[j] != loss
            } else {
                b.outcomes[j] == win
            }
        };
        let mut payoff: Matrix = [[0.; 3]; 3];
        let mut possible = [false; 3];
        let mut n = 0;
        for (j, yes) in possible.iter_mut().enumerate().take(replies) {
            *yes = bids.iter().any(|b| succeeds(b, j));
            if *yes {
                for (row, bid) in payoff.iter_mut().zip(bids) {
                    row[n] = f64::from(u8::from(succeeds(bid, j)));
                }
                n += 1;
            }
        }
        if n == 0
            || payoff[..bids.len()]
                .iter()
                .any(|row| row[..n].iter().all(|&v| v == 1.))
        {
            continue;
        }
        let mut p = mix(&payoff[..bids.len()], n);
        if n < replies {
            let mut hits = [0.; 3];
            let mut count = 0.;
            for &(previous, amount) in &history.samples {
                let reply = usize::from(amount);
                if previous != contest || reply >= replies || !possible[reply] {
                    continue;
                }
                count += 1.;
                for (i, bid) in bids.iter().enumerate() {
                    if succeeds(bid, reply) {
                        hits[i] += p[i];
                    }
                }
            }
            let total = hits.iter().sum::<f64>();
            if total > 0. {
                let weight = f64::min(0.5, count / (4. + count));
                for (v, h) in p.iter_mut().zip(hits) {
                    *v = (1. - weight) * *v + weight * h / total;
                }
            }
        }
        return Some(p);
    }
    None
}

pub(super) fn draw(p: Weights, n: usize, terminal: bool, roll: Option<f64>) -> usize {
    let mut order = [0, 1, 2];
    let order = &mut order[..n];
    let mut best = 0;
    for &i in order.iter() {
        if p[i] > p[best] {
            best = i;
        }
    }
    if let Some(roll) = roll {
        if terminal {
            order.sort_by(|&i, &j| p[j].partial_cmp(&p[i]).unwrap());
        }
        let mut cumulative = 0.;
        for &i in order.iter() {
            cumulative += p[i];
            if roll < cumulative {
                return i;
            }
        }
    }
    best
}

pub(super) fn price(pool: i64, available: i64, amount: usize) -> f64 {
    let bid = amount as i64;
    let cash = (bid - (available - pool).max(0)).max(0);
    0.2 * (bid - cash) as f64 + 0.6 * cash as f64 + (pool.min(3) - (pool - cash)).max(0) as f64
}
