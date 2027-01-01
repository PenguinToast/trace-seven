//! Value one further score in the same room before the full goal is
//! known. A continuation is conditional on the first score surviving.
use super::*;

pub(in crate::corp) fn reusable(ice: &Seen) -> bool {
    let Some(id) = ice.id else { return false };
    let Some(d) = definition(id) else {
        return false;
    };
    d.ice.is_some_and(|i| i.lose_rows.is_none())
        && !ice.forecast_rows(None).iter().any(|r| r.effect.self_trash)
        && !d.triggers.iter().any(|trigger| {
            trace7_rules::cards::effects(id, trigger.on)
                .any(|e| matches!(e, Effect::DerezSelf | Effect::TrashSelf))
        })
}

/// Exact bank after the first award. A room we had to defend in a
/// projected first window has already paid its rez bill. Ice still
/// facedown after a live fast score has not.
#[derive(Clone, Copy)]
pub(super) struct Repeat {
    pub bank: Bank,
    pub turn: i64,
    pub unpaid: i64,
    pub receipts: [i64; 4],
    pub risk: f64,
}

impl Seat<'_> {
    /// As an alternative to a known second prize, consider disjoint
    /// outcomes of *one* compulsory draw from an exact remaining
    /// list. The first window already paid for that draw. Unknown
    /// categories have zero value, rather than renormalizing the hits.
    pub(super) fn next_room_value(
        &self,
        held: Option<&Seen>,
        draws: &std::cell::OnceCell<Vec<(Seen, f64)>>,
        line: Repeat,
        mut reply: impl FnMut(&Seen, i64, i64) -> f64,
    ) -> f64 {
        if line.turn >= 3 || line.bank.goal.wins(line.bank.points) {
            return 0.;
        }
        let mut price = |p: &Seen| {
            self.further_score(p, line, false, |t, a| reply(p, t, a))
                .map_or(0., |(_, v)| v)
        };
        if let Some(p) = held {
            return price(p);
        }
        draws
            .get_or_init(|| self.lane_draws().unwrap_or_default())
            .iter()
            .map(|(p, chance)| chance * price(p))
            .sum()
    }

    fn further_score(
        &self,
        p: &Seen,
        line: Repeat,
        draw: bool,
        mut risk: impl FnMut(i64, i64) -> f64,
    ) -> Option<(schedule::Window, f64)> {
        let Repeat {
            mut bank,
            turn,
            unpaid,
            receipts,
            risk: prior,
        } = line;
        if turn >= 3
            || bank.goal.wins(bank.points)
            || !lane::comparable(p)
            || self.view.runner.tagged()
                && self
                    .rig()
                    .any(|p| p.live_text().is_some_and(Self::tagged_mill))
        {
            return None;
        }
        // The prefix may have collected withdrawals and used cards
        // from HQ. Spend only further basic wages and the *increment*
        // of finite automatic receipts after the first award.
        let income = |t: usize| self.corp_window_at(0, 0, t).bank(0) + receipts[t];
        let taken = income(turn as usize);
        // Following a live score the first compulsory draw is still
        // ahead. No replay of this turn's clicks after seeing it.
        if draw {
            debug_assert_eq!(turn, 0);
            bank.credits += bank.clicks;
            bank.clicks = 3;
            bank.deck -= 1;
        }
        let (end, w) = bank.funded_window(p, unpaid, turn + i64::from(draw), 3, |t, spare| {
            let before = income(t as usize);
            (
                bank.credits + spare + before - taken,
                income(t as usize + 1) - before,
            )
        })?;
        if end.deck == 0 && !end.goal.wins(end.points) {
            return None;
        }
        let id = p.id?;
        let exposure = risk(w.install, w.exposed);
        // These are replies with the same grip and rig. Bound the
        // overlap conservatively instead of multiplying independent
        // chances. A later, uncommitted stage can always be declined.
        let survives = (1. - prior - exposure).max(0.);
        let points = end.points.min(end.goal.target) - bank.points;
        let (gain, stolen) = self.goal_stakes(id, points, crate::prizes::prize(id, false)? as i64);
        let value = survives * gain - exposure * stolen;
        // A live score counts as the first opportunity today; a
        // preparation's first score instead occupies turn one or later.
        (value > 0.).then_some((w, value / (w.score + i64::from(turn == 0)) as f64))
    }
}

#[derive(Default)]
pub(in crate::corp) struct RoomPrices {
    rooms: Vec<(usize, i64)>,
    replies: Vec<((usize, PrintId, i64, i64), f64)>,
}

impl Seat<'_> {
    pub(in crate::corp) fn reuse_after_score(
        &self,
        i: usize,
        next: &Seen,
        draw: bool,
        bank: Bank,
        prices: &mut RoomPrices,
    ) -> Option<(schedule::Window, i64, f64)> {
        let room = &self.view.servers[i];
        if !lane::comparable(next)
            || !draw
                && !self.view.offers.iter().any(|a| {
                    a.kind == OfferKind::Play
                        && a.card.as_ref() == Some(&next.uid)
                        && a.server.as_ref() == Some(&room.id)
                        && cost(a) == 0
                        && a.click_cost <= 1
                        && legal(a)
                })
        {
            return None;
        }
        let rez = match prices.rooms.iter().find(|(idx, _)| *idx == i) {
            Some(&(_, fee)) => fee,
            None => {
                let fee = self.protection_price(room, Layer::Current);
                prices.rooms.push((i, fee));
                fee
            }
        };
        let start = Start {
            index: 0,
            room,
            first: None,
            layer: None,
            bank,
        };
        let line = Repeat {
            bank,
            turn: 0,
            unpaid: rez,
            receipts: [0; 4],
            risk: 0.,
        };
        let id = next.id?;
        let (window, value) = self.further_score(next, line, draw, |turn, exposed| {
            let key = (i, id, turn, exposed);
            if let Some((_, risk)) = prices.replies.iter().find(|(k, _)| *k == key) {
                return *risk;
            }
            let risk = if self.opponent.is_some() {
                self.lane_reply(start, rez, turn, next, exposed, Commitment::default())
            } else {
                // Without a registration use only the visible stop;
                // don't presume an unaffordable toll remains so.
                if self.coverage_after(room, rez, None).stop {
                    0.
                } else {
                    1.
                }
            };
            prices.replies.push((key, risk));
            risk
        })?;
        Some((window, rez, value))
    }
}
