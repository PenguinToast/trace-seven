//! Settle a central approach before using the remaining clicks
//! and permanent resources in another room.
use super::*;

impl Seat<'_> {
    fn probe_commitment(
        &self,
        site: &Server,
        layer: Layer<'_>,
        rez: i64,
        wall: Guard,
    ) -> Option<Commitment> {
        let clicks = self.runner_turn_clicks();
        let income = self.runner_window_at(self.view.runner.credits, clicks, 1);
        let quote = |g: Guard, event: Option<PrintId>, extra: i64, price: i64, grant: i64| {
            if g.stop || g.single_use || g.grip > 0 || g.damage > 0 || g.gate.is_some() {
                return None;
            }
            // Prefer the earlier arrival; if two methods take the
            // same time keep the larger remaining bank. Never combine
            // the smaller debit of one with the speed of the other.
            g.passages()
                .filter_map(|(spent, toll)| {
                    let path = Commitment::passage(
                        toll.ceil() as i64,
                        self.view.corp.bad_pub + grant,
                        self.runner_accounts(site).ordinary,
                    );
                    let debit = price - path.delta;
                    let duration = 1 + extra + spent;
                    let free = income.draw_limit(debit, duration)? as i64;
                    let earned = clicks - duration - free;
                    Some(Commitment {
                        clicks: duration + earned,
                        delta: -debit,
                        earned,
                        event,
                        ..path
                    })
                })
                .min_by_key(|c| (c.clicks, -c.delta, c.hosted))
        };
        if let Some(cost) = quote(wall, None, 0, 0, 0) {
            return Some(cost);
        }
        // A disclosed bypass may be the only workable entry.
        // The later contest may use a *different* copy if available.
        if self.memory.known_hand().is_empty() {
            return None;
        }
        let replies = answers::Answers::new(self, self.opponent?, site, layer, rez, None);
        replies
            .known_entries()
            .filter_map(|(id, g, n, price, gift)| quote(g, Some(id), n, price, gift))
            .min_by_key(|c| (c.clicks, -c.delta, c.event))
    }
    /// Wage clicks needed to enter with the full price are committed
    /// even on a miss. After launch no further wages are possible.
    /// Defer if drawing a new hand would change the crossing itself.
    pub(super) fn probe_theft(
        &self,
        path: Commitment,
        cost: crate::plans::budget::Spend,
        live: bool,
    ) -> Option<(Commitment, Commitment)> {
        let r = &self.view.runner;
        let grip = r.hand_size as i64 - i64::from(path.event.is_some());
        let clicks = self.runner_turn_clicks();
        let spare = clicks - path.clicks - cost.clicks;
        if cost.cards > grip || spare < 0 {
            return None;
        }
        let receipts = self.runner_window_at(
            r.credits + path.delta,
            clicks,
            usize::from(self.view.active.is_corp()),
        );
        let fee = crate::accounts::run_charge(cost.credits, path.temporary).pool;
        let wages =
            (0..=if live { 0 } else { spare }).find(|&n| receipts.bank(path.earned + n) >= fee)?;
        let prepared = Commitment {
            clicks: path.clicks + wages,
            earned: path.earned + wages,
            ..path
        };
        let hit = Commitment {
            clicks: prepared.clicks + cost.clicks,
            delta: prepared.delta - fee,
            temporary: 0,
            cards: cost.cards,
            ..prepared
        };
        Some((prepared, hit))
    }

    /// One free route and at most two optional purchases. The
    /// live decision already has an exact price and denial quote.
    pub(super) fn central_routes(
        &self,
        site: &Server,
        wall: Option<Wall<'_>>,
        target: &Seen,
        live: Option<Probe>,
        probes: &mut Vec<(Route, Probe)>,
    ) -> Option<(Probe, [Option<Probe>; 2])> {
        let mut pass = Probe {
            price: 0,
            through: 1.,
            crossing: Some(Commitment::clicks(1)),
            repeated: if live.is_none() && site.id == "hq" && site.ice.is_empty() {
                self.cash_visits(self.guard(site, 0))
            } else {
                (0, 0)
            },
        };
        let mut payments = [live, None];
        if live.is_none()
            && let Some(wall) = wall
        {
            let mut route = |outer: Option<&Seen>, price: i64| -> Option<Probe> {
                let key = (site.id == "hq", outer.and_then(|x| x.id), price, target.id?);
                if let Some((_, p)) = probes.iter().find(|(k, _)| *k == key) {
                    return Some(*p);
                }
                let layer = outer.map_or(Layer::Current, Layer::Outside);
                let through = self.reveal_risk(site, layer, price, 0, target);
                let mut probe = Probe {
                    price,
                    through,
                    crossing: None,
                    repeated: (0, 0),
                };
                if through == 1. {
                    let wall = self.coverage_with(site, price, layer);
                    probe.crossing = self.probe_commitment(site, layer, price, wall);
                    if site.id == "hq" {
                        probe.repeated = self.cash_visits(wall);
                    }
                }
                probes.push((key, probe));
                Some(probe)
            };
            // The floor is every existing layer that works for
            // free. Spending on others is optional, including
            // declining the proposed layer but rezzing inside it.
            if !site.ice.is_empty() {
                pass = route(None, 0)?;
                if wall.buy.is_some()
                    && let Some(inner) = self.installed_wall(site)
                    && inner.rez > 0
                {
                    payments[1] = route(None, inner.rez);
                }
            }
            if wall.buy.is_some() || wall.rez > 0 {
                payments[0] = route(wall.layer(), wall.rez);
            }
        }
        Some((pass, payments))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::corp::tests::office::Office;

    fn after_probe(t: &Office, room: &str) -> f64 {
        let v = t.observe();
        let s = crate::Seat::new(&v, &t.memory, t.context());
        let hq = s.server("hq");
        let wall = s.guard(hq, 0);
        let prior = s.probe_commitment(hq, Layer::Current, 0, wall).unwrap();
        let target = s.hand.iter().find(agenda).unwrap();
        let stage = Start {
            index: 0,
            room: s.server(room),
            first: Some(target),
            layer: None,
            bank: s.bank(),
        };
        s.lane_reply(stage, 0, 0, target, 0, prior)
    }

    #[test]
    fn two_two_credit_breaks_need_two_credits_before_the_first_of_four_clicks() {
        let mut t = Office::listed(&[("corroder", 1)]);
        t.rig("corroder");
        t.live("wall_of_static", "hq");
        let gate = t.live("wall_of_static", "new");
        t.add("project_atlas");
        for (bank, chance) in [(0, 0.), (2, 1.)] {
            t.game.runner.credits = bank;
            assert_eq!(after_probe(&t, &t.site(gate)), chance);
        }
    }

    #[test]
    fn paying_for_an_hq_theft_can_close_the_contest_that_a_miss_leaves_open() {
        let mut t = Office::listed(&[("corroder", 1)]);
        t.rig("corroder");
        t.live("ice_wall", "hq");
        let gate = t.live("wall_of_static", "new");
        t.add("project_atlas");
        let prize = t.copy("napd_contract");
        t.game.runner.credits = 4;
        let v = t.observe();
        let s = crate::Seat::new(&v, &t.memory, t.context());
        let hq = s.server("hq");
        let wall = s.guard(hq, 0);
        let crossing = s.probe_commitment(hq, Layer::Current, 0, wall).unwrap();
        let (fee, _) = s.continued_stake(hq, prize.id).unwrap();
        assert!(
            s.probe_theft(crossing, fee, true).is_none(),
            "an encounter cannot earn the missing credit"
        );
        let (miss, hit) = s.probe_theft(crossing, fee, false).unwrap();
        assert_eq!((miss.clicks, hit.clicks), (2, 2));
        let target = s.hand.iter().find(agenda).unwrap();
        let room = t.site(gate);
        let score = Start {
            index: 0,
            room: s.server(&room),
            first: Some(target),
            layer: None,
            bank: s.bank(),
        };
        assert_eq!(s.lane_reply(score, 0, 0, target, 0, miss), 1.);
        assert_eq!(s.lane_reply(score, 0, 0, target, 0, hit), 0.);

        // One credit of the grant pays Ice Wall. One more pays part
        // of the contract. It cannot be spent again in the remote.
        let mut v = t.observe();
        v.corp.bad_pub = 2;
        let s = crate::Seat::new(&v, &t.memory, t.context());
        let hq = s.server("hq");
        let crossing = s
            .probe_commitment(hq, Layer::Current, 0, s.guard(hq, 0))
            .unwrap();
        let (_, hit) = s.probe_theft(crossing, fee, true).unwrap();
        assert_eq!((hit.delta, hit.clicks, hit.temporary), (-3, 1, 0));
        assert_eq!(s.lane_reply(score, 0, 0, target, 0, hit), 1.);
    }

    #[test]
    fn two_revealed_bypasses_can_cross_two_rooms_but_one_copy_cannot() {
        for n in [1, 2] {
            let mut t = Office::listed(&[("inside_job", n)]);
            t.live("wall_of_static", "hq");
            let gate = t.live("wall_of_static", "new");
            t.add("project_atlas");
            for _ in 0..n {
                t.add("inside_job");
            }
            t.memory
                .knowledge
                .remember_public(&[], &["inside_job", "inside_job"][..usize::from(n)]);
            t.game.runner.credits = 4;
            assert_eq!(after_probe(&t, &t.site(gate)), if n == 1 { 0. } else { 1. });
        }
    }

    #[test]
    fn advances_committed_before_a_score_can_price_the_runner_out() {
        let mut t = Office::standard();
        let mut p = t.copy("utopia_fragment");
        p.faceup = true;
        t.game.corp.points += 3;
        t.game.corp.scored.push(p);
        let gate = t.live("enigma", "new");
        t.rig("yog_0");
        t.add("send_a_message");
        t.game.corp.credits = 5;
        for (bank, chance) in [(0, 0.), (1, 1.)] {
            t.game.runner.credits = bank;
            let v = t.observe();
            let s = crate::Seat::new(&v, &t.memory, t.context());
            let target = s.hand.iter().find(agenda).unwrap();
            let room = s.server(&t.site(gate));
            let stage = Start {
                index: 0,
                room,
                first: Some(target),
                layer: None,
                bank: s.bank(),
            };
            let (_, w) = s.bank().window(target, 0, 0, 1).unwrap();
            assert_eq!(w.exposed, 2);
            assert_eq!(
                s.lane_reply(stage, 0, 0, target, w.exposed, Commitment::default()),
                chance
            );
        }
    }
}
