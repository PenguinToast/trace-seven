use super::integer;

const MAX_NEED: usize = 32;
const MAX_AGENDAS: usize = 64;

fn combinations(n: usize, k: usize) -> f64 {
    if k > n {
        return 0.;
    }
    let mut ways = 1.;
    for i in 1..=k.min(n - k) {
        ways = ways * (n - i + 1) as f64 / i as f64;
    }
    ways
}

// Header shared by HQ and R&D. Ineligible cards occupy a draw slot but
// haven't been assigned points. An eligible zero-point agenda still hits.
struct Sample<'a> {
    size: usize,
    draws: usize,
    need: usize,
    points: &'a [f64],
}

fn sample(words: &[f64]) -> Option<Sample<'_>> {
    let &[size, draws, need, count, ref rest @ ..] = words else {
        return None;
    };
    let size = integer(size, 512)?;
    let draws = integer(draws, size)?;
    let need = integer(need, MAX_NEED)?;
    let points = rest.get(..integer(count, size.min(MAX_AGENDAS))?)?;
    if points.iter().any(|&n| integer(n, MAX_NEED).is_none()) {
        return None;
    }
    Some(Sample {
        size,
        draws,
        need,
        points,
    })
}

pub(super) fn breach(words: &mut [f64]) -> Option<()> {
    let Sample {
        size,
        draws,
        need,
        points,
    } = sample(words)?;
    if draws == 0 {
        words[..2].fill(0.);
        return Some(());
    }
    let blanks = size - points.len();
    let total = combinations(size, draws);
    let hit = 1. - combinations(blanks, draws) / total;
    let win = if draws == 1 {
        points.iter().filter(|&&p| p >= need as f64).count() as f64 / size as f64
    } else if need <= 1 && points.iter().all(|&p| p > 0.) {
        hit
    } else if points.iter().sum::<f64>() < need as f64 {
        0.
    } else {
        // Descending cardinality prevents taking a card twice. All winning
        // totals share the last column. Complete each sample with blanks.
        let rows = draws.min(points.len()) + 1;
        let width = need + 1;
        let mut counts = vec![0.; rows * width];
        counts[0] = 1.;
        for (i, &p) in points.iter().enumerate() {
            for k in (1..rows.min(i + 2)).rev() {
                for n in 0..=need {
                    counts[k * width + need.min(n + p as usize)] += counts[(k - 1) * width + n];
                }
            }
        }
        let mut wins = 0.;
        for k in 0..rows {
            wins += counts[k * width + need] * combinations(blanks, draws - k);
        }
        wins / total
    };
    words[0] = hit;
    words[1] = win;
    Some(())
}

// Deep Dive keeps only the best one or two eligible agendas. Condition on
// the rank of the last prize, then choose any remaining cards below it.
pub(super) fn dive(words: &mut [f64]) -> Option<()> {
    let Sample {
        size,
        draws,
        need,
        points,
    } = sample(words)?;
    let (&picks, fixed) = words.get(4 + points.len()..)?.split_first()?;
    let picks = integer(picks, 2)?;
    if picks == 0 || draws > 8 || words.len() <= need {
        return None;
    }
    let mut best = 0.;
    let mut second = 0.;
    for &p in fixed {
        integer(p, MAX_NEED)?;
        second = f64::max(second, f64::min(p, best));
        best = f64::max(best, p);
    }
    let mut sorted = [0.; MAX_AGENDAS];
    let sorted = &mut sorted[..points.len()];
    sorted.copy_from_slice(points);
    sorted.sort_unstable_by(f64::total_cmp);
    let mut tail = [0.; MAX_NEED + 1];
    let mut count = |ways: f64, first: f64, next: f64| {
        let prize = if picks == 1 {
            best.max(first)
        } else {
            (best + second).max(first + next).max(best + first)
        };
        for w in tail.iter_mut().take(1 + need.min(prize as usize)).skip(1) {
            *w += ways;
        }
    };
    let blanks = size - sorted.len();
    count(combinations(blanks, draws), 0., 0.);
    if draws > 0 {
        for (i, &p) in sorted.iter().enumerate().rev() {
            let rest = if picks == 1 { blanks + i } else { blanks };
            count(combinations(rest, draws - 1), p, 0.);
            if picks == 2 && draws > 1 {
                let ways = combinations(blanks + i, draws - 2);
                for &higher in sorted[i + 1..].iter().rev() {
                    count(ways, higher, p);
                }
            }
        }
    }
    words[0] = 1.;
    let total = combinations(size, draws);
    for i in 1..=need {
        words[i] = tail[i] / total;
    }
    Some(())
}
