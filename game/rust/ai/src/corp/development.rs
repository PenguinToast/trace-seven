//! Compare buying another layer with funding the layers already on
//! the table. A line protects one objective with one shared rez bank.
use super::*;
use defense::Layer;

impl Seat<'_> {
    /// Preserve setups, including free payouts and the seeded choice.
    /// A family leader nominates a legal first action at the full
    /// priority of the continuation that it enables.
    pub(super) fn development_lines(
        &self,
        ranks: &[f64],
        first: usize,
        mut add: impl FnMut(usize, f64),
    ) {
        use std::cmp::Reverse;
        let mut best = [None; 6];
        add(first, ranks.iter().copied().fold(0., f64::max));
        for (i, a) in self.view.offers.iter().enumerate() {
            if ranks[i] <= 0. || !legal(a) {
                continue;
            }
            let group = match a.kind {
                OfferKind::Credit => 0,
                OfferKind::Draw => 1,
                OfferKind::Ability | OfferKind::Play if self.cash_gain(a) > 0 => 0,
                OfferKind::Play | OfferKind::Rez => match printed(a).map(|c| c.kind) {
                    Some(Kind::Ice) => 2,
                    Some(Kind::Asset | Kind::Upgrade) => 3,
                    Some(Kind::Agenda) => 4,
                    Some(Kind::Operation) => 5,
                    _ => continue,
                },
                _ => continue,
            };
            let key = (ranks[i], i == first, Reverse(i));
            if best[group].is_none_or(|old| key > old) {
                best[group] = Some(key);
            }
        }
        for (rank, _, Reverse(i)) in best.into_iter().flatten() {
            if i != first {
                let setup = self.development_setup(i, ranks).unwrap_or(i);
                if setup != first {
                    add(setup, rank);
                }
            }
        }
    }

    /// A final purchase may strand a different scoring room or open
    /// a central to a winning steal. Leave earlier actions to the
    /// normal income and setup comparisons while recovery is possible.
    pub(super) fn development_exposure(&self, a: &Offer) -> f64 {
        if self.clicks != 1 || a.kind != OfferKind::Play || cost(a) <= 0 || self.cash_gain(a) > 0 {
            return 0.;
        }
        let bank = self.credits - cost(a);
        let room = a.server.as_deref().map(|name| self.server(name));
        let mut loss = if self.breaks_reserve(bank, room) {
            0.5_f64
        } else {
            0.
        };
        let r = &self.view.runner;
        if self.opponent.is_some() && near_win(r, 3) {
            for name in ["hq", "rd"] {
                if room.is_some_and(|s| s.id == name) || name == "hq" && agenda(a) {
                    continue;
                }
                let site = self.server(name);
                if self.guard(site, self.credits).paid <= bank {
                    continue;
                }
                let risk = |cash| {
                    self.funded_central_win(
                        site,
                        self.coverage_after(site, cash, None),
                        cash,
                        None,
                        None,
                    )
                };
                if let (Some(before), Some(after)) = (risk(self.credits), risk(bank)) {
                    loss = loss.max((after - before) * (r.goal - r.points).max(1) as f64);
                }
            }
        }
        loss
    }

    pub(super) fn defend_development(
        &self,
        ranks: &[f64],
        first: Option<usize>,
        delayed: Option<(usize, i64, &Seen)>,
        mut add: impl FnMut(usize, f64),
    ) {
        let v = self.view;
        if self.opponent.is_none() || self.clicks == 0 || v.corp.deck == 0 {
            return;
        }
        let mut income = None;
        for room in &v.servers {
            let target = room.root.iter().find(|p| agenda(*p));
            // Only pay for the full central forecast when an ordinary
            // breach could finish. Multi-access has its own wider search.
            if target.is_none()
                && (!near_win(&v.runner, 3)
                    || !match room.id.as_str() {
                        "hq" => self.hq_risk(None, 1).1 > 0.,
                        "rd" => self.rd_risk(1).is_some_and(|(_, win)| win > 0.),
                        _ => false,
                    })
            {
                continue;
            }
            let before = self.coverage_after(room, self.credits, None);
            let (exposure, stake) = if let Some(p) = target {
                let Some(id) = p.id else { continue };
                let Some(points) = crate::prizes::prize(id, false) else {
                    continue;
                };
                let guard = self.scoring_guard(room, before, self.credits);
                if points == 0 || !self.can_contest(room, id, guard) {
                    continue;
                }
                let winning = near_win(&v.runner, points as i64);
                (
                    1.,
                    if winning {
                        points as f64
                    } else {
                        points as f64 / 2.
                    },
                )
            } else {
                let Some((_, win)) = self.central_odds(room, before, None) else {
                    continue;
                };
                if win <= 0. {
                    continue;
                }
                let points = (v.runner.goal - v.runner.points).max(1) as f64;
                if room.id == "hq"
                    && v.corp.deck > 1
                    && (self.hand.len() as i64) < v.corp.limit
                    && let Some(i) = v
                        .offers
                        .iter()
                        .position(|a| legal(a) && a.kind == OfferKind::Draw)
                    && ranks[i] > 0.
                    && let Some(saved) = self.dilution(before)
                    && saved > 0.
                {
                    add(i, points * saved.min(win));
                }
                (win, points)
            };
            // Moving the prize or closing the route with a purge also
            // denies the winning steal. Compare that relief with putting
            // the same resources into central ice.
            if room.id == "hq" {
                if let Some(i) = first {
                    let a = &v.offers[i];
                    if a.kind == OfferKind::Purge && self.purge_hq().is_some_and(|n| n > 0) {
                        add(i, exposure * stake);
                    }
                    if self.clicks > action_clicks(a)
                        && printed(a).is_some_and(|f| f.kind == Kind::Ice)
                        && let Some(name) = &a.server
                        && remote(self.server(name))
                        && let Some(p) = self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref())
                        && self.hand.iter().filter(agenda).count() == 1
                        && self
                            .secure_install(p, self.server(name), self.credits, 1)
                            .is_some()
                    {
                        add(i, exposure * stake);
                    }
                }
                if let Some((i, relief)) = self.secure_transfer(ranks, exposure, stake) {
                    add(i, relief);
                }
                if let Some((i, gain, target)) = delayed
                    && self.hq_risk(Some(target), self.hand.len()).1 == 0.
                {
                    add(i, exposure * stake + 0.5 * gain as f64);
                }
            }
            // Keep a payout that retains HQ cover alongside a transaction.
            let funds = *income.get_or_insert_with(|| {
                [false, true].map(|card| {
                    v.offers
                        .iter()
                        .enumerate()
                        .filter_map(|(i, a)| {
                            if (a.kind == OfferKind::Play) != card || a.prior_actions != 0 {
                                return None;
                            }
                            let gain = self.cash_gain(a);
                            (gain > 0 && rules(a).is_none_or(|d| d.pay_extra.is_empty()))
                                .then_some((i, gain))
                        })
                        .max_by(|&(i, g), &(j, h)| {
                            g.cmp(&h)
                                .then(ranks[i].total_cmp(&ranks[j]))
                                .then(j.cmp(&i))
                        })
                })
            });
            let mut protect = |first: usize, bank: i64, outer: Option<&Seen>| {
                let wall = self.coverage_after(room, bank, outer);
                if self.breaks_reserve(bank, Some(room)) {
                    return false;
                }
                let after = if let Some(target) = target {
                    let guard = self.scoring_guard(room, wall, bank);
                    if self.can_contest(room, target.id.unwrap(), guard) {
                        return false;
                    }
                    let layer = outer.map_or(Layer::Current, Layer::Outside);
                    self.reveal_risk(room, layer, bank, 0, target)
                } else {
                    if !wall.stop
                        && wall.tax <= before.tax
                        && wall.toll <= before.toll
                        && (!wall.purged || before.purged)
                    {
                        return false;
                    }
                    let funding = &v.offers[first];
                    let played = self
                        .hand
                        .iter()
                        .find(|p| funding.card.as_ref() == Some(&p.uid));
                    let Some(win) = self.funded_central_win(room, wall, bank, outer, played) else {
                        return false;
                    };
                    win
                };
                if after < exposure {
                    add(first, stake * (exposure - after));
                }
                after == 0.
            };
            if room
                .ice
                .iter()
                .chain(&room.root)
                .any(|p| !p.rezzed && !agenda(p))
            {
                for (i, gain) in funds.into_iter().flatten() {
                    protect(i, self.credits + gain, None);
                }
            }
            // Spend the deeper reply search on distinct, legal installs
            // from the ordinary ranking. A setup never creates an offer.
            let mut walls: Vec<_> = v
                .offers
                .iter()
                .enumerate()
                .filter(|(_, a)| {
                    legal(a)
                        && a.kind == OfferKind::Play
                        && a.server.as_deref() == Some(room.id.as_str())
                        && printed(*a).is_some_and(|c| c.kind == Kind::Ice)
                })
                .collect();
            walls.sort_by(|(i, _), (j, _)| ranks[*j].total_cmp(&ranks[*i]).then(i.cmp(j)));
            let mut considered = Vec::new();
            for (i, a) in walls {
                if considered.contains(&a.id) {
                    continue;
                }
                let Some(p) = self.hand.iter().find(|p| a.card.as_ref() == Some(&p.uid)) else {
                    continue;
                };
                considered.push(a.id);
                let bank = self.credits - cost(a);
                if !protect(i, bank, Some(p)) && a.prior_actions == 0 {
                    for (j, gain) in funds.into_iter().flatten() {
                        if action_clicks(&v.offers[j]) + action_clicks(a) <= self.clicks {
                            protect(j, bank + gain, Some(p));
                        }
                    }
                }
                if considered.len() == 3 {
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::corp::tests::office::Office;

    #[test]
    fn fund_the_install_and_rez_before_a_winning_central_attack() {
        let mut t = Office::listed(&[("gordian_blade", 1), ("sure_gamble", 8)]);
        t.add("project_atlas");
        t.put("enigma", "hq");
        let wall = t.add("ice_wall");
        t.rig("gordian_blade");
        t.game.runner.points = t.game.goal - 2;
        t.game.runner.credits = 10;
        t.game.corp.clicks = 2;
        t.game.corp.credits = 1;
        assert_eq!(t.act().kind, "credit");
        assert_eq!(t.act().server.as_deref(), Some("hq"));
        assert_eq!(t.site(wall), "hq");
        assert_eq!(t.game.corp.credits, 1);
    }

    #[test]
    fn fund_the_installed_gate_or_install_a_wall_against_the_current_breaker() {
        for tool in ["corroder", "gordian_blade"] {
            let mut t = Office::listed(&[(tool, 1), ("sure_gamble", 8)]);
            let goal = t.put("project_atlas", "new");
            let server = t.site(goal);
            t.put("enigma", &server);
            let wall = t.add("ice_wall");
            t.rig(tool);
            t.game.corp.clicks = 1;
            t.game.corp.credits = 2;
            t.game.runner.credits = 10;
            let a = t.pick();
            if tool == "corroder" {
                assert_eq!(a.kind, "credit");
            } else {
                assert_eq!(a.card, t.handle(wall));
                assert_eq!(a.server.as_deref(), Some(server.as_str()));
            }
        }
    }
}
