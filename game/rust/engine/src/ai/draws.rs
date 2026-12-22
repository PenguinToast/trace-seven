use super::integer;

const MAX_DRAWS: usize = 64;
const MAX_TITLES: usize = 32;
const MAX_HITS: usize = 64;
const MAX_NEEDS: usize = 3;
const GROUPS: usize = 8;

#[derive(Clone, Copy, Default)]
struct Title {
    copies: usize,
    fixed: usize,
}

#[derive(Clone, Copy, Default)]
struct Hit {
    index: usize,
    value: f64,
    need: [usize; MAX_NEEDS],
    count: usize,
}

pub(super) fn evaluate(words: &mut [f64]) -> Option<()> {
    let &[unknown, draws, fallback, n, m, ref data @ ..] = &*words else {
        return None;
    };
    let unknown = integer(unknown, 512)?;
    let draws = integer(draws, unknown)?;
    let n = integer(n, MAX_TITLES)?;
    let m = integer(m, MAX_HITS)?;
    if !fallback.is_finite() {
        return None;
    }

    let mut storage = [Hit::default(); MAX_HITS];
    let hits = &mut storage[..m];
    let mut fields = data.iter().copied();
    for (index, h) in hits.iter_mut().enumerate() {
        h.index = index;
        h.value = fields.next()?;
        if !h.value.is_finite() {
            return None;
        }
        h.count = integer(fields.next()?, MAX_NEEDS)?;
        for id in &mut h.need[..h.count] {
            *id = integer(fields.next()?, n.checked_sub(1)?)?;
        }
    }
    let mut pool = [Title::default(); MAX_TITLES];
    for t in &mut pool[..n] {
        t.copies = integer(fields.next()?, unknown)?;
        t.fixed = integer(fields.next()?, 512)?;
    }
    if fields.next().is_some() {
        return None;
    }
    // Keep equal payoffs in input order, even for +0 and -0.
    hits.sort_unstable_by(|a, b| {
        b.value
            .partial_cmp(&a.value)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.index.cmp(&b.index))
    });
    let probable = &mut words[2..2 + hits.len()];
    probable.fill(0.);
    let miss = if hits.iter().all(|h| h.count <= 1) {
        singles(hits, &pool, unknown, draws, probable)
    } else {
        joint(hits, &pool, unknown, draws, probable)?
    };
    let mut score = 0.;
    for h in hits {
        score += probable[h.index] * h.value;
    }
    words[0] = 1. - miss;
    words[1] = score + miss * fallback;
    Some(())
}

fn singles(
    hits: &[Hit],
    pool: &[Title],
    unknown: usize,
    draws: usize,
    probable: &mut [f64],
) -> f64 {
    let mut seen = [false; MAX_TITLES];
    let mut outs = 0;
    let mut miss = 1.;
    for h in hits {
        let id = h.need[0];
        if h.count == 0 || pool[id].fixed > 0 {
            probable[h.index] = miss;
            return 0.;
        }
        if seen[id] {
            continue;
        }
        seen[id] = true;
        outs += pool[id].copies;
        // Only the reduction in miss probability belongs to this line.
        let mut next = 1.;
        for left in (unknown - draws + 1..=unknown).rev() {
            next *= left.saturating_sub(outs) as f64 / left as f64;
            if next == 0. {
                break;
            }
        }
        probable[h.index] = miss - next;
        miss = next;
        if miss == 0. {
            break;
        }
    }
    miss
}

type Ways = [f64; MAX_DRAWS + 1];

fn choose(copies: usize, draws: usize) -> Ways {
    let mut ways = [0.; MAX_DRAWS + 1];
    ways[0] = 1.;
    for k in 1..=draws.min(copies) {
        ways[k] = ways[k - 1] * (copies - k + 1) as f64 / k as f64;
    }
    ways
}

struct Group {
    cap: usize,
    copies: usize,
    ways: Ways,
}

// Each title occupies three bits. Two copies cover a single-copy line as
// well as a pair. A subset check finds the best line without allocating
// or rebuilding the multiset at each leaf.
fn mask(group: usize, copies: usize) -> u32 {
    ((1 << copies) - 1) << (group * MAX_NEEDS)
}

fn joint(
    hits: &[Hit],
    pool: &[Title],
    unknown: usize,
    draws: usize,
    probable: &mut [f64],
) -> Option<f64> {
    if draws > MAX_DRAWS {
        return None;
    }
    let mut groups = Vec::<Group>::with_capacity(GROUPS);
    let mut lines = Vec::with_capacity(hits.len());
    let mut index = [None; MAX_TITLES];
    let mut filler = unknown;
    for h in hits {
        // A known card supplies one physical copy, independently for each
        // possible plan. Preserve the order of its remaining requirements.
        let mut remaining = [0; MAX_NEEDS];
        let mut count = 0;
        for (i, &id) in h.need[..h.count].iter().enumerate() {
            if h.need[..i].iter().filter(|&&other| other == id).count() >= pool[id].fixed {
                remaining[count] = id;
                count += 1;
            }
        }
        let need = &remaining[..count];
        if count > draws
            || need
                .iter()
                .any(|&id| need.iter().filter(|&&other| other == id).count() > pool[id].copies)
        {
            continue;
        }
        if lines.is_empty() && (need.is_empty() || unknown == draws) {
            probable[h.index] = 1.;
            return Some(0.);
        }
        let mut required = 0;
        for (i, &id) in need.iter().enumerate() {
            if need[..i].contains(&id) {
                continue;
            }
            let n = need.iter().filter(|&&other| other == id).count();
            let t = *index[id].get_or_insert(groups.len());
            if t == groups.len() {
                if t >= GROUPS {
                    return None;
                }
                let copies = pool[id].copies;
                filler = filler.checked_sub(copies)?;
                groups.push(Group {
                    cap: n,
                    copies,
                    ways: choose(copies, draws),
                });
            }
            groups[t].cap = groups[t].cap.max(n);
            required |= mask(t, n);
        }
        lines.push((h.index, required));
        if required == 0 {
            break;
        }
    }
    if lines.is_empty() {
        return Some(1.);
    }

    let mut samples = Samples {
        draws,
        groups: &groups,
        lines: &lines,
        probable,
        miss: 0.,
    };
    samples.visit(0, 0, 0, &choose(filler, draws));
    let total = samples.probable.iter().fold(samples.miss, |n, p| n + p);
    for p in samples.probable {
        *p /= total;
    }
    Some(samples.miss / total)
}

struct Samples<'a> {
    draws: usize,
    groups: &'a [Group],
    lines: &'a [(usize, u32)],
    probable: &'a mut [f64],
    miss: f64,
}

impl Samples<'_> {
    // ways[k] counts all k-card subsets matching the current buckets.
    // Extra copies above the largest need still consume draw slots.
    fn visit(&mut self, t: usize, min: usize, have: u32, ways: &Ways) {
        let Some(group) = self.groups.get(t) else {
            let mass = ways[self.draws];
            if mass > 0. {
                if let Some(&(i, _)) = self.lines.iter().find(|&&(_, need)| have & need == need) {
                    self.probable[i] += mass;
                } else {
                    self.miss += mass;
                }
            }
            return;
        };
        for n in 0..=group.cap.min(self.draws - min) {
            let mut next = [0.; MAX_DRAWS + 1];
            let most = if n == group.cap {
                group.copies.min(self.draws - min)
            } else {
                n
            };
            for k in n..=most {
                for j in min..=self.draws - k {
                    next[j + k] += ways[j] * group.ways[k];
                }
            }
            self.visit(t + 1, min + n, have | mask(t, n), &next);
        }
    }
}
