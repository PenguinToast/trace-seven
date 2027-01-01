//! A card left in R&D can fund another scoring turn. Reserve forced
//! draws until a score wins before its own triggers resolve.
use super::*;
use trace7_rules::cards::economy::FollowUp;

impl Seat<'_> {
    pub(crate) fn spends_last_turns(&self, draws: i64) -> bool {
        let c = &self.view.corp;
        let need = c.goal - c.points;
        if self.opponent.is_none() || c.deck >= need + draws + 3 {
            return false;
        }
        c.deck - draws < self.scoring_draws()
    }

    /// Count the draws still needed to reach a score, whether R&D
    /// is being spent on a reward or lost to a forced trash.
    pub(super) fn scoring_draws(&self) -> i64 {
        let c = &self.view.corp;
        let need = c.goal - c.points;
        let mut forced = 0;
        let mut largest = 0;
        for p in self
            .view
            .servers
            .iter()
            .flat_map(|s| s.root_contents())
            .filter(|p| agenda(*p))
        {
            let value = i64::from(printed(p).and_then(|f| f.points).unwrap_or_default());
            largest = largest.max(value);
            if !near_win(c, value) {
                forced = forced.max(schedule::mandatory_draw(p));
            }
        }
        for p in self.hand.iter().filter(|p| agenda(*p)) {
            largest = largest.max(i64::from(
                printed(p).and_then(|f| f.points).unwrap_or_default(),
            ));
        }
        let turns = if largest > 0 {
            (need + largest - 1) / largest
        } else {
            1
        };
        forced + turns
    }

    /// A quoted free play still performs the operation's full draw.
    pub(super) fn operation_draw(&self, a: &Offer) -> Option<i64> {
        let c = &self.view.corp;
        let d = rules(a)?;
        let tags = card_tags(self.view.runner.effective_tags());
        let terms = match d.optional_draw(tags) {
            Some((_, true)) => return Some(90),
            Some((terms, false)) => terms,
            None => self.quote_income(d.play_economy(), cost(a)),
        };
        if terms.draw == 0 || terms.lose_click {
            return None;
        }
        let priority = match terms.follow_up {
            FollowUp::Install | FollowUp::Play | FollowUp::Recover => 93,
            FollowUp::Return(_) => 90,
            FollowUp::None => {
                if c.deck <= terms.draw || self.spends_last_turns(terms.draw) {
                    return Some(0);
                }
                let room = self.hand.len() as i64 <= c.limit;
                if terms.credits == 0 {
                    return Some(if room { 60 } else { 0 });
                }
                // A refill is worth one more credit of tempo only when the
                // drawn card can usefully replace the operation.
                let net = terms.credits - cost(a) + i64::from(room);
                return Some(self.net_income_priority(net));
            }
            _ => return None,
        };
        Some(
            if self.opponent.is_some()
                && (c.deck < terms.draw || self.spends_last_turns(terms.net_draw()))
            {
                0
            } else {
                priority
            },
        )
    }

    pub(crate) fn draw_reserve(&self, a: &Offer) -> Option<i64> {
        match a.kind {
            OfferKind::Play => self.operation_draw(a),
            OfferKind::Ability => {
                let terms = a.direct_ability()?.economy(0);
                let deck = self.view.corp.deck;
                match terms.follow_up {
                    FollowUp::ReturnAny if self.opponent.is_some() && deck >= terms.draw => {
                        if self.hand.iter().filter(agenda).count() >= 2
                            || self.hq_risk(None, self.installed_accesses("hq") as usize).1 >= 0.25
                        {
                            return Some(100);
                        }
                        (self.hand.len() as i64 + 2 <= self.view.corp.limit).then_some(80)
                    }
                    FollowUp::Install if terms.draw > 0 => Some(
                        if deck <= terms.draw || self.spends_last_turns(terms.draw) {
                            0
                        } else if self.level == ARCHITECT
                            && deck > terms.draw + 2
                            && !self
                                .view
                                .servers
                                .iter()
                                .any(|s| s.root_contents().any(agenda))
                        {
                            180
                        } else {
                            82
                        },
                    ),
                    _ => None,
                }
            }
            OfferKind::Score if self.opponent.is_some() => {
                let card = self
                    .view
                    .servers
                    .iter()
                    .flat_map(|s| s.root_contents())
                    .find(|p| Some(&p.uid) == a.card.as_ref())?;
                let wins = near_win(&self.view.corp, i64::from(printed(card)?.points?));
                (!wins && schedule::mandatory_draw(card) > self.view.corp.deck).then_some(-1)
            }
            _ => None,
        }
    }

    pub(super) fn last_window(&self, id: PrintId) -> bool {
        let c = &self.view.corp;
        let need = c.goal - c.points;
        if self.opponent.is_none() || c.deck <= 2 || c.deck > need * 2 {
            return false;
        }
        let Some(target) = self.hand.iter().find(|p| p.id == Some(id)) else {
            return false;
        };
        if schedule::mandatory_draw(target) > 0 {
            return false;
        }
        let value = i64::from(id.card().points.unwrap_or_default());
        let mut prizes: Vec<_> = self
            .hand
            .iter()
            .filter(|p| agenda(*p))
            .filter_map(|p| Some(i64::from(printed(p)?.points?)))
            .collect();
        prizes.sort_unstable_by(|a, b| b.cmp(a));
        let mut total = 0;
        for (i, points) in prizes.into_iter().enumerate() {
            total += points;
            if total >= need {
                return c.deck <= 2 * (i as i64 + 1) && total - points + value >= need;
            }
        }
        false
    }
}
