//! Enumerate defenses once per possible hidden layout, independently of
//! which rig the Runner intends to build. The Corp may decline an outer
//! encounter to afford a more dangerous inner layer.
use super::*;
use std::borrow::Cow;

pub(in crate::runner) struct World<'a> {
    pub(in crate::runner) chance: f64,
    pub(in crate::runner) replies: Vec<Reply<'a>>,
}

#[derive(PartialEq)]
pub(in crate::runner) struct Reply<'a> {
    pub(in crate::runner) guards: Vec<Cow<'a, Seen>>,
    pub(in crate::runner) spent: i64,
}

struct Slot<'a> {
    card: &'a Seen,
    face: PrintId,
    cost: Option<i64>,
}

pub(in crate::runner) fn worlds<'a>(
    seat: &Seat<'_>,
    site: &'a Server,
    assignments: &[(Vec<PrintId>, f64)],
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
                .rev()
                .map(|card| {
                    let face = card
                        .print()
                        .unwrap_or_else(|| *unknown.next().expect("one print per unknown guard"));
                    Slot {
                        card,
                        face,
                        cost: purchase(card, face, tax),
                    }
                })
                .collect();
            World {
                chance: *chance,
                replies: defenses(seat, site, &guards, credits),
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

/// A free rez still activates the card. An active layer makes no purchase.
pub(in crate::runner) fn purchase(slot: &Seen, face: PrintId, tax: i64) -> Option<i64> {
    (!slot.rezzed).then(|| (fee_for(slot, Some(face)) + tax).max(0))
}

fn defenses<'a>(
    seat: &Seat<'_>,
    site: &Server,
    guards: &[Slot<'a>],
    credits: i64,
) -> Vec<Reply<'a>> {
    let payable = guards
        .iter()
        .enumerate()
        .filter_map(|(i, slot)| slot.cost.filter(|&n| n <= credits).map(|n| (i, n)));
    let affordable = payable.clone().map(|(_, n)| n).sum::<i64>() <= credits;
    let quote = |reserve: Option<(usize, i64)>| {
        let mut left = credits;
        let mut live = Vec::with_capacity(guards.len());
        for (i, slot) in guards.iter().enumerate() {
            if let Some(cost) = slot.cost {
                let hold = reserve.filter(|&(at, _)| i < at).map_or(0, |(_, n)| n);
                if left < cost + hold {
                    continue;
                }
                left -= cost;
            }
            live.push(seat.defending_layer(slot.card, slot.face, site, left));
        }
        Reply {
            guards: live,
            spent: credits - left,
        }
    };
    // Ordinarily reserve a specific inner rez. Even when every rez is
    // affordable, declining the outer ones can leave stronger defenders.
    let mut replies = vec![quote(None)];
    for (index, price) in payable.skip(usize::from(!affordable)).take(4) {
        let reserve = if affordable {
            if index + 1 == guards.len() {
                break;
            }
            (index + 1, credits)
        } else {
            (index, price)
        };
        let reply = quote(Some(reserve));
        if affordable && reply.guards.iter().all(|p| replies[0].guards.contains(p)) {
            continue;
        }
        if !replies.contains(&reply) {
            replies.push(reply);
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
