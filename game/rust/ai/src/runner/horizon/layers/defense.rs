//! Enumerate defenses once per possible hidden layout, independently of
//! which rig the Runner intends to build. The Corp may decline an outer
//! encounter to afford a more dangerous inner layer.
use super::*;

pub(in crate::runner) fn remembered(seat: &Seat<'_>, site: &Server) -> Vec<Option<Seen>> {
    site.ice
        .iter()
        .map(|ice| {
            let id = ice.print().filter(|_| !ice.rezzed)?;
            Some(seat.rez_layer(ice, id, site))
        })
        .collect()
}

pub(in crate::runner) struct World<'a> {
    pub(in crate::runner) chance: f64,
    pub(in crate::runner) replies: Vec<Vec<&'a Seen>>,
}

pub(in crate::runner) fn worlds<'a>(
    site: &'a Server,
    assignments: &'a [(Vec<Seen>, f64)],
    remembered: &'a [Option<Seen>],
    credits: i64,
    tax: i64,
) -> Vec<World<'a>> {
    assignments
        .iter()
        .map(|(hidden, chance)| {
            let mut unknown = hidden.iter();
            let guards: Vec<_> = site
                .ice
                .iter()
                .zip(remembered)
                .rev()
                .map(|(ice, known)| {
                    let face = if ice.print().is_none() {
                        unknown.next().expect("one print per unknown guard")
                    } else {
                        known.as_ref().unwrap_or(ice)
                    };
                    (face, (!ice.rezzed).then(|| (fee(face) + tax).max(0)))
                })
                .collect();
            World {
                chance: *chance,
                replies: defenses(&guards, credits),
            }
        })
        .collect()
}

pub(in crate::runner) fn fee(guard: &Seen) -> i64 {
    fee_for(guard, guard.print())
}

pub(in crate::runner) fn fee_for(slot: &Seen, face: Option<PrintId>) -> i64 {
    slot.rez_cost
        .unwrap_or_else(|| face.and_then(|id| id.card().cost).map_or(0, i64::from))
}

fn defenses<'a>(guards: &[(&'a Seen, Option<i64>)], credits: i64) -> Vec<Vec<&'a Seen>> {
    let mut replies = Vec::new();
    let payable = guards
        .iter()
        .enumerate()
        .filter_map(|(i, (_, fee))| fee.is_some_and(|n| n <= credits).then_some(i));
    // Greedy outside-first is the first reply. Then reserve one inner
    // rez before spending on the earlier layers (bounded as in defenses).
    for priority in std::iter::once(None).chain(payable.take(5).skip(1).map(Some)) {
        let mut left = credits;
        let mut live = Vec::with_capacity(guards.len());
        let mut all = true;
        for (i, &(guard, fee)) in guards.iter().enumerate() {
            let Some(cost) = fee else {
                live.push(guard);
                continue;
            };
            if cost > credits {
                continue;
            }
            let hold = priority
                .filter(|&j| j > i)
                .and_then(|j| guards[j].1)
                .unwrap_or(0);
            if left >= cost + hold {
                left -= cost;
                live.push(guard);
            } else {
                all = false;
            }
        }
        if !replies.contains(&live) {
            replies.push(live);
        }
        if all {
            break;
        }
    }
    replies
}

/// Keep the exact distribution if every ordered layout fits in the
/// sample budget. Stop immediately when one more would be needed.
pub(super) fn exact_layouts(
    pool: &mut [(PrintId, usize)],
    remaining: usize,
    layers: usize,
    limit: usize,
) -> Option<Vec<(Vec<PrintId>, f64)>> {
    fn enumerate(
        pool: &mut [(PrintId, usize)],
        remaining: usize,
        depth: usize,
        limit: usize,
        picks: &mut Vec<PrintId>,
        chance: f64,
        out: &mut Vec<(Vec<PrintId>, f64)>,
    ) -> bool {
        if depth == 0 {
            if out.len() == limit {
                return false;
            }
            out.push((picks.clone(), chance));
            return true;
        }
        for i in 0..pool.len() {
            let (print, count) = pool[i];
            if count == 0 {
                continue;
            }
            picks.push(print);
            pool[i].1 -= 1;
            let complete = enumerate(
                pool,
                remaining - 1,
                depth - 1,
                limit,
                picks,
                chance * count as f64 / remaining as f64,
                out,
            );
            pool[i].1 += 1;
            picks.pop();
            if !complete {
                return false;
            }
        }
        true
    }
    let mut out = Vec::new();
    enumerate(
        pool,
        remaining,
        layers,
        limit,
        &mut Vec::with_capacity(layers),
        1.,
        &mut out,
    )
    .then_some(out)
}
