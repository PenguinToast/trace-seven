//! Central exposure over a small number of Runner turns. A compulsory
//! draw moves the same physical slot to HQ, so it cannot pay out twice.
use super::*;
use crate::prizes::prize;
use defense::Guard;

pub(super) struct Piles {
    values: Vec<f64>,
    deck: usize,
}

#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Width {
    hq: f64,
    rd: f64,
}

pub(super) struct Reply {
    pub hand: Vec<usize>,
    pub top: usize,
    pub attacks: Vec<Width>,
}

#[derive(Default)]
pub(super) struct Exposure {
    pub points: f64,
    hq: f64,
    rd: f64,
    #[cfg(test)]
    route: Vec<Width>,
}

impl Piles {
    pub(super) fn known(seat: &Seat<'_>, prefix: impl Iterator<Item = PrintId>) -> Option<Self> {
        let mut pool = seat.remaining_corp_deck()?;
        let points = |id| prize(id, false).unwrap_or_default() as f64;
        let mut values: Vec<_> = seat.hand.iter().map(|p| p.id.map_or(0., points)).collect();
        let deck = values.len();
        let size = deck + seat.view.corp.deck as usize;
        for id in prefix {
            let present = pool.get_mut(&id)?;
            *present = present.checked_sub(1)?;
            values.push(points(id));
        }
        let unknown = size.checked_sub(values.len())?;
        let total = pool
            .into_iter()
            .map(|(id, n)| points(id) * f64::from(n))
            .sum::<f64>();
        values.resize(size, total / unknown.max(1) as f64);
        Some(Self { values, deck })
    }
    pub(super) fn reserve(&mut self, slot: usize, points: i64) {
        self.values[slot] += points as f64
    }
    pub(super) fn draws(&self, count: usize) -> std::ops::Range<usize> {
        self.deck..self.deck + count
    }
    pub(super) fn exposure(&self, replies: &[Reply]) -> Exposure {
        // At most three turns. Reuse the per-turn scratch space across
        // alternatives rather than allocating on every candidate route.
        let mut best = Exposure {
            points: -1.,
            ..Default::default()
        };
        let mut seen = vec![0.; self.values.len()];
        let mut scratch = Vec::new();
        let mut path = Vec::with_capacity(replies.len());
        self.visit(
            replies,
            &mut seen,
            &mut scratch,
            &mut path,
            &mut best,
            0.,
            Width::default(),
        );
        best
    }
    #[allow(clippy::too_many_arguments)]
    fn visit(
        &self,
        replies: &[Reply],
        seen: &mut [f64],
        scratch: &mut Vec<(usize, f64)>,
        path: &mut Vec<Width>,
        best: &mut Exposure,
        points: f64,
        exposed: Width,
    ) {
        let Some((reply, tail)) = replies.split_first() else {
            if points > best.points
                || points == best.points && exposed.hq + exposed.rd > best.hq + best.rd
            {
                best.points = points;
                best.hq = exposed.hq;
                best.rd = exposed.rd;
                #[cfg(test)]
                best.route.clone_from(path);
            }
            return;
        };
        let discount = 0.8f64.powi(path.len() as i32);
        for &width in &reply.attacks {
            let undo = scratch.len();
            let mut stake = points;
            let mut result = exposed;
            let mut add = |slot: usize, chance: f64, random: bool| {
                let previous = seen[slot];
                let fresh = if random {
                    (1. - previous) * chance
                } else {
                    (chance - previous).max(0.)
                };
                scratch.push((slot, previous));
                seen[slot] += fresh;
                stake += fresh * self.values[slot] * discount;
                fresh
            };
            if width.hq > 0. {
                for &slot in &reply.hand {
                    result.hq += add(slot, width.hq / reply.hand.len() as f64, true)
                }
            }
            for j in 0..width.rd.ceil() as usize {
                let slot = self.deck + reply.top + j;
                if slot >= self.values.len() {
                    break;
                }
                result.rd += add(slot, (width.rd - j as f64).min(1.), false);
            }
            path.push(width);
            self.visit(tail, seen, scratch, path, best, stake, result);
            path.pop();
            for (slot, old) in scratch.drain(undo..) {
                seen[slot] = old;
            }
        }
    }
}

impl Seat<'_> {
    pub(super) fn attacks(&self, size: usize, hq: Guard, rd: Guard) -> Vec<Width> {
        self.split_access(size, Some([hq, rd]))
            .into_iter()
            .map(|(rd, hq)| Width { rd: rd as f64, hq })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::position;
    use trace7_rules::Side;
    use trace7_rules::id;

    fn example(top: &[&str], turns: Option<[f64; 3]>) -> Exposure {
        let mut view = position(Side::Corp, "action");
        view.servers = ["hq", "rd"]
            .into_iter()
            .map(|id| Server {
                id: id.into(),
                ..Default::default()
            })
            .collect();
        view.corp.deck = 4;
        view.corp.hand_size = 4;
        view.runner.credits = 30;
        let prize = id("offworld_office").unwrap();
        let blank = id("hedge_fund").unwrap();
        for (i, print) in [prize, blank, blank, blank].into_iter().enumerate() {
            view.hand.push(Seen {
                uid: i.to_string(),
                id: Some(print),
                ..Default::default()
            });
        }
        let memory = Memory::default();
        let list = List::from([(prize, 2), (blank, 6)]);
        let seat = Seat::new(
            &view,
            &memory,
            Context {
                level: ARCHITECT,
                own: Some(&list),
                ..Default::default()
            },
        );
        let values = Piles::known(&seat, top.iter().map(|p| id(p).unwrap())).unwrap();
        let replies: Vec<_> = if let Some(widths) = turns {
            widths
                .into_iter()
                .enumerate()
                .map(|(top, rd)| Reply {
                    top,
                    hand: vec![],
                    attacks: vec![Width { rd, hq: 0. }],
                })
                .collect()
        } else {
            (0..2)
                .map(|top| Reply {
                    top,
                    hand: (0..4).chain(values.draws(top)).collect(),
                    attacks: seat.attacks(4 + top, Guard::default(), Guard::default()),
                })
                .collect()
        };
        values.exposure(&replies)
    }
    #[test]
    fn split_the_first_turn_then_resample_hq_after_a_known_prize_moves_there() {
        let result = example(&["offworld_office", "hedge_fund"], None);
        let first = 1. - 0.75_f64.powi(3);
        let second = 1. - 0.8_f64.powi(4);
        assert_eq!(
            result.route.iter().map(|w| w.rd).collect::<Vec<_>>(),
            [1., 0.]
        );
        assert!((result.hq - 4. * (first + (1. - first) * second)).abs() < 1e-10);
        assert!((result.points - 2. * (1. + first + 0.8 * (1. - first) * second)).abs() < 1e-10);
    }
    #[test]
    fn overlapping_breaches_only_add_the_unseen_fraction_after_a_mandatory_draw() {
        let result = example(&["hedge_fund"], Some([2.5, 2., 2.]));
        assert_eq!(result.rd, 4.);
        assert!((result.points - (1.5 + 0.8 * 0.5 + 0.8 * 0.8) * 2. / 3.).abs() < 1e-10);
    }
}
