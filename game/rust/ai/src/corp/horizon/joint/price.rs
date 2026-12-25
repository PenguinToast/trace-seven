//! Project the scoring window that survives an optional central
//! payment or refusal. The same physical prize cannot change hands
//! at a central and still reach the protected score.
use super::*;

impl Seat<'_> {
    pub(super) fn joint_goal<'a>(
        &'a self,
        central: &'a Server,
        room: &'a Server,
        target: &'a Seen,
        draw: bool,
        chance: f64,
    ) -> Option<Pair<'a>> {
        let id = target.id?;
        if !lane::comparable(target)
            || self.delayed_advances() > 0
            || !draw && self.fast_from_hand(target, self.credits + 3)
        {
            return None;
        }
        let (gain, stolen) = self.goal_stakes(
            id,
            i64::from(id.card().points?),
            crate::prizes::prize(id, false)? as i64,
        );
        Some(Pair {
            central,
            room,
            target,
            next: self
                .hand
                .iter()
                .filter(|p| p.uid != target.uid && lane::comparable(p))
                .min_by_key(|p| (p.id == target.id, left(p))),
            draw,
            chance,
            gain,
            stolen,
        })
    }

    /// Resolve the timing of a score under one commitment. The Income
    /// quote for future turns contains no more plays from HQ.
    fn joint_score(
        &self,
        pair: Pair<'_>,
        line: Line<'_>,
        paid: i64,
        prior: Commitment,
        prices: &mut Prices,
    ) -> Option<Progress> {
        // A central probe precedes next turn's setup. No advance
        // refund or income transaction can borrow its cash back.
        let funds = if line.stage {
            line.funds
        } else {
            line.funds.pay(0, paid)?
        };
        let start = Start {
            index: 0,
            room: pair.room,
            first: line.stage.then_some(pair.target),
            layer: line.wall.layer(),
            bank: Bank {
                credits: funds.cash,
                clicks: funds.clicks,
                ..self.bank()
            },
        };
        let rez = line.wall.rez;
        let (bank, w) = if line.stage {
            let timeline = self.corp_timeline(self.credits, self.clicks);
            self.bank().committed_window(
                &timeline,
                line.funds,
                pair.target,
                rez + paid,
                line.funding.receipts,
            )?
        } else {
            let funding = lane::Funding {
                wages_taken: Some(funds.wages_taken()),
                ..line.funding
            };
            let Some(window) = self.lane_window(start, rez, pair.target, false, funding) else {
                return Some(Progress::default());
            };
            window
        };
        // Both attempts share one hidden hand. The later reply may
        // save, draw or install a persistent tool using the previous
        // turn. Do not resample a fresh grip for a second attempt.
        let mut response = |target: &Seen, turn, exposed| {
            let key = Reply {
                target: target.id.unwrap(),
                wall: line.wall.layer().and_then(|p| p.id),
                rez,
                turn,
                prior,
                exposed,
            };
            if let Some((_, risk)) = prices.risks.iter().find(|(k, _)| *k == key) {
                return *risk;
            }
            let risk = self.lane_reply(start, rez, turn, target, exposed, prior);
            prices.risks.push((key, risk));
            risk
        };
        // A theft can happen *before* the score. Charging it at
        // the scoring deadline would make imminent losses appear
        // cheaper when we stall. Carry a single hand forward and
        // charge only new exposure on each intervening turn.
        let mut risk = 0_f64;
        let mut loss = 0.;
        for turn in w.install..w.score {
            let reachable = response(pair.target, turn, w.exposed).max(risk);
            loss += (reachable - risk) * pair.stolen / (turn + 1) as f64;
            risk = reachable;
        }
        let score = pair.gain * (1. - risk) / w.score as f64 - loss;
        let first = pair.chance * if line.stage { score } else { score.max(0.) };
        let mut progress = Progress { first, second: 0. };
        // The second offer only exists after the first score. Reuse
        // the paid defense and bank, never the original wallet. Charge
        // either reply as a threat to the joint outcome even when its
        // overlap with the other reply is unknown.
        if first > 0.
            && bank.points < bank.goal
            && let Some(next) = pair.next
            && let Some((_, later)) = bank.funded_window(next, 0, w.score, 3, |turn, spare| {
                let income =
                    |t: usize| self.corp_window_at(0, 0, t).bank(0) + line.funding.receipts[t];
                let before = income(turn as usize);
                (
                    bank.credits + spare + before - income(w.score as usize),
                    income(turn as usize + 1) - before,
                )
            })
            && let Some(id) = next.id
            && let Some(stolen) = crate::prizes::prize(id, false)
        {
            let price = response(next, later.install, later.exposed);
            let survives = (1. - risk - price).max(0.);
            let reward = (later.points - bank.points).min(bank.goal - bank.points);
            let (gain, loss) = self.goal_stakes(id, reward, stolen as i64);
            progress.second = (survives * gain - price * loss).max(0.) / later.score as f64;
        }
        Some(progress)
    }

    /// Rezzing the outer layer is optional. A cheaper, persistent
    /// stop can preserve a scoring window even when the complete
    /// stack costs too much. Use one alternative, then reprice
    /// accessible replies against the *reduced* defense.
    pub(super) fn joint_price(
        &self,
        pair: Pair<'_>,
        line: Line<'_>,
        live: Option<Probe>,
        prices: &mut Prices,
    ) -> Option<Choice> {
        let full = self.price_reserve(pair, line, live, prices);
        if line.wall.buy.is_some() || line.wall.rez == 0 || pair.room.ice.len() < 2 {
            return full;
        }
        let cheaper = *prices.cheaper.get_or_insert_with(|| {
            let cap = pair.room.ice.iter().map(defense::fee).min()?;
            if cap >= line.wall.rez {
                return None;
            }
            let g = self.coverage_with(pair.room, cap, Layer::Current);
            g.stop.then_some(g.paid)
        });
        let lean = cheaper.and_then(|rez| {
            let wall = Wall { rez, ..line.wall };
            self.price_reserve(pair, Line { wall, ..line }, live, prices)
        });
        match (full, lean) {
            (Some(a), Some(b)) => Some(a.or(b)),
            (a, b) => a.or(b),
        }
    }

    /// If both bare central approaches can force the Corp to buy a
    /// stop, those purchases spend the same bank. Allow either prize
    /// through, or keep both and carry the combined fee forward.
    /// Ignore complex encounters and paid entry. Declining one attack
    /// gets the optimistic single-probe value, never two captures.
    pub(super) fn paired_denial(
        &self,
        pair: Pair<'_>,
        line: Line<'_>,
        other: &Server,
        inner: Option<Wall<'_>>,
        choices: [&Choice; 2],
        prices: &mut Prices,
    ) -> f64 {
        let [a, b] = choices;
        let value = a.value().min(b.value());
        let decline = a.pass.max(b.pass);
        if decline >= value || self.runner_turn_clicks() < 2 {
            return value;
        }
        let fee = |site: &Server, wall: Wall<'_>| {
            let ice = wall.ice;
            (wall.rez > 0
                && site.ice.len() + usize::from(wall.buy.is_some()) == 1
                && crate::runs::entry_fees(self.view, site, true, true) == (0, 0)
                && rules(ice).is_some_and(|d| d.triggers.is_empty() && d.abilities.is_empty())
                && ice
                    .forecast_rows(None)
                    .iter()
                    .all(|r| r.effect.end == Some("run")))
            .then_some(wall.rez)
        };
        let Some(a) = line.central.and_then(|w| fee(pair.central, w)) else {
            return value;
        };
        let Some(b) = inner.and_then(|w| fee(other, w)) else {
            return value;
        };
        // A third probe at the room cannot reclaim either committed
        // Runner click. Price the best case where both stops hold.
        let paid = self.joint_score(pair, line, a + b, Commitment::clicks(2), prices);
        value.min(paid.map_or(decline, |p| p.value().max(decline)))
    }

    /// A successful probe can both collect Runner points and remove
    /// the *same* future Corp score. The central and direct attacks
    /// compete for Runner actions. Use the worse reply, not the sum
    /// of two independently funded attacks.
    fn price_reserve(
        &self,
        pair: Pair<'_>,
        line: Line<'_>,
        live: Option<Probe>,
        prices: &mut Prices,
    ) -> Option<Choice> {
        let committed = if live.is_some() {
            (self.runner_turn_clicks() - self.view.runner.clicks).max(0)
        } else {
            1
        };
        // HQ changes with each card spent or staged. R&D offers
        // exactly the same first breach on every preparation.
        let key = if pair.central.id == "hq" {
            (true, line.removed, pair.target.id.filter(|_| line.stage))
        } else {
            (false, 0, None)
        };
        let idx = match prices.stakes.iter().position(|(k, _)| *k == key) {
            Some(i) => i,
            None => {
                let p = self.central_prizes(
                    pair.central,
                    0,
                    line.removed,
                    line.stage.then_some(pair.target),
                )?;
                if p.partial {
                    return None;
                }
                prices.stakes.push((key, p));
                prices.stakes.len() - 1
            }
        };
        let stake = &prices.stakes[idx].1;
        let total = stake.total;
        let share = stake.share;
        let ends = stake.ends;
        let payment = stake.payment;
        let overlap = if !line.stage && (pair.central.id == "rd") == pair.draw {
            stake.share
        } else {
            0.
        };
        let second_lost = if pair.central.id == "hq" && pair.next.is_some() {
            stake.share
        } else {
            0.
        };
        let income = self.successful_run_income(&pair.central.id);
        let has_stake = total > 0. || overlap > 0. || second_lost > 0. || income > 0;
        let quiet = self
            .joint_score(
                pair,
                line,
                0,
                Commitment::clicks(if live.is_some() { committed } else { 0 }),
                prices,
            )?
            .value();
        if !has_stake && live.is_none() {
            return Some(Choice {
                quiet,
                pass: quiet,
                pay: None,
            });
        }
        let stake = &prices.stakes[idx].1;
        let wall = line.central.filter(|_| has_stake);
        let target = if stake.target.id.is_some() {
            &stake.target
        } else {
            pair.target
        };
        let (pass, payments) =
            self.central_routes(pair.central, wall, target, live, &mut prices.probes)?;
        let mut branch = |p: Probe| {
            let retreat =
                self.joint_score(pair, line, p.price, Commitment::clicks(committed), prices)?;
            if p.through == 0. {
                return Some(retreat.value());
            }
            // Unpriced hidden tools or consumables get one attack this
            // turn. The quiet branch already covers the direct attack
            // on the room. Combine them only with a settled passage.
            let mut crossing = p
                .crossing
                .unwrap_or_else(|| Commitment::clicks(self.runner_turn_clicks()));
            crossing.clicks = crossing.clicks.max(committed);
            crossing.delta += income;
            let after = if crossing == Commitment::clicks(committed) {
                retreat
            } else {
                self.joint_score(pair, line, p.price, crossing, prices)?
            };
            let kept = if let Some((cost, mass)) = payment.filter(|_| p.crossing.is_some()) {
                let probability = mass.clamp(0., 1.);
                if probability <= 0. {
                    return None;
                }
                let (prepared, paid) = self.probe_theft(crossing, cost, live.is_some())?;
                let miss = if prepared == crossing {
                    after
                } else {
                    self.joint_score(pair, line, p.price, prepared, prices)?
                };
                let hit = self.joint_score(pair, line, p.price, paid, prices)?;
                // A lost score or win belongs to the hit branch only.
                miss.value() * (1. - probability)
                    + probability
                        * hit.kept(
                            (overlap / probability).min(1.),
                            (second_lost / probability).min(1.),
                            (ends / probability).min(1.),
                        )
            } else {
                after.kept(overlap, second_lost, ends)
            };
            let breached = kept - total;
            let retreat = retreat.value();
            let mut value = retreat + p.through * (breached - retreat).min(0.);
            let (runs, delta) = p.repeated;
            if payment.is_none() && runs > 1 && total > 0. && share > 0. && share < 1. {
                // A solved layer can leave HQ open to repeated
                // sampling just like a declined one. Deduct the
                // tolls and give up this turn's attack on the room.
                let size = self.hand.len() - line.removed - usize::from(line.stage);
                let key = (size, runs);
                let multiple = match prices.visits.iter().find(|(k, _)| *k == key) {
                    Some(&(_, p)) => p,
                    None => {
                        let p = self.hq_share(size, runs);
                        prices.visits.push((key, p));
                        p
                    }
                };
                if multiple > share {
                    let sampled = multiple / share;
                    let next = self.joint_score(
                        pair,
                        line,
                        p.price,
                        Commitment {
                            delta: income + delta,
                            ..Commitment::clicks(self.runner_turn_clicks())
                        },
                        prices,
                    )?;
                    let kept = next.kept(overlap * sampled, second_lost * sampled, ends);
                    value = value.min(kept - total * sampled);
                }
            }
            Some(value)
        };
        let paid = payments
            .into_iter()
            .flatten()
            .filter_map(&mut branch)
            .max_by(f64::total_cmp);
        let pass = branch(pass)?;
        Some(Choice {
            pay: paid,
            pass,
            quiet,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corp::tests::office::Office;

    #[test]
    fn delaying_the_score_does_not_discount_a_steal_available_today() {
        let mut t = Office::listed(&[("gordian_blade", 1)]);
        let gate = t.live("enigma", "new");
        t.rig("gordian_blade");
        t.add("project_atlas");
        t.game.corp.clicks = 1;
        t.game.runner.credits = 4;
        for bank in [3, 1] {
            t.game.corp.credits = bank;
            let v = t.observe();
            let s = crate::Seat::new(&v, &t.memory, t.context());
            let site = s.server(&t.site(gate));
            let p = s.hand.iter().find(agenda).unwrap();
            let pair = s.joint_goal(s.server("hq"), site, p, false, 1.).unwrap();
            let plan = Line {
                central: None,
                wall: s.installed_wall(site).unwrap(),
                funds: Budget::new(s.credits, 1),
                removed: 0,
                stage: true,
                funding: Default::default(),
            };
            // If left alone, three credits can finish next turn;
            // one credit needs two turns. Neither budget changes
            // the cost of stealing now through the rezzed guard.
            let offer = s
                .joint_score(pair, plan, 0, Commitment::default(), &mut Prices::default())
                .unwrap();
            assert_eq!(offer.value(), -pair.stolen);
        }
    }
}
