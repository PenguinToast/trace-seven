//! Draws are certain only when the prefix is known or a copy cannot
//! fit outside the draw. Every known print counts against the same
//! registered quantities, even below the cards about to be drawn.
use super::*;

impl Seat<'_> {
    fn guaranteed_draw(&self, prefix: &[Option<PrintId>], n: usize) -> Vec<PrintId> {
        let mut known = prefix.iter().take(n).flatten().copied().collect::<Vec<_>>();
        let outside =
            self.view.corp.deck - n as i64 - prefix.iter().skip(n).flatten().count() as i64;
        if known.len() == n || !(0..3).contains(&outside) {
            return known;
        }
        let Some(mut pool) = self.remaining_corp_deck() else {
            return known;
        };
        for id in prefix.iter().flatten() {
            let Some(count) = pool.get_mut(id).filter(|n| **n > 0) else {
                return known;
            };
            *count -= 1;
        }
        for (id, copies) in pool {
            known.extend(std::iter::repeat_n(
                id,
                (copies as usize).saturating_sub(outside as usize),
            ));
        }
        known
    }

    pub(crate) fn winning_damage_draw(
        &self,
        prefix: &[Option<PrintId>],
        n: usize,
        clicks: i64,
        price: i64,
    ) -> bool {
        if !self.practice
            || self.level == APPRENTICE
            || clicks < 1
            || self.credits < price
            || n as i64 > self.view.corp.deck
            || !self.live_damage_window()
        {
            return false;
        }
        let guaranteed = self.guaranteed_draw(prefix, n);
        if guaranteed.is_empty() || self.lethal_from_hq() || self.lethal_response().is_some() {
            return false;
        }
        let mut hand = self
            .hand
            .iter()
            .map(|p| Seen {
                id: p.id,
                uid: p.uid.clone(),
                ..Default::default()
            })
            .collect::<Vec<_>>();
        hand.extend(guaranteed.into_iter().enumerate().map(|(i, id)| Seen {
            id: Some(id),
            uid: format!("draw:{i}"),
            ..Default::default()
        }));
        let candidate = Seat {
            hand: &hand,
            clicks,
            credits: self.credits - price,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        candidate.lethal_from_hq() || candidate.lethal_response().is_some()
    }

    pub(super) fn damage_draw(&self) -> Option<usize> {
        let c = &self.view.corp;
        if self.level == APPRENTICE || !self.live_damage_window() || !self.practice {
            return None;
        }
        let prefix = self.memory.knowledge.depths();
        if c.deck <= 4 || !prefix.is_empty() {
            for (i, a) in self.view.offers.iter().enumerate() {
                if a.kind != OfferKind::Rez || a.secondary || a.early_answer {
                    continue;
                }
                let Some(id) = a.id else {
                    continue;
                };
                let n = effects(id, Event::Rezzed)
                    .filter_map(|e| {
                        if let Effect::Draw(n) = e {
                            Some(n as usize)
                        } else {
                            None
                        }
                    })
                    .sum();
                if n > 0 && self.winning_damage_draw(prefix, n, self.clicks, cost(a)) {
                    return Some(i);
                }
            }
        }
        if self.clicks < 2 {
            return None;
        }
        let draw = self
            .view
            .offers
            .iter()
            .position(|a| a.kind == OfferKind::Draw && !a.early_answer)?;
        for n in 1..self.clicks.min(4) {
            if self.winning_damage_draw(prefix, n as usize, self.clicks - n, 0) {
                return Some(draw);
            }
        }
        None
    }

    /// An unknown top can enable a kill, but it cannot certify one.
    pub(crate) fn speculative_hit(&self) -> Option<(usize, f64)> {
        let v = self.view;
        let prefix = self.memory.knowledge.depths();
        if !self.practice
            || self.opponent.is_none()
            || self.clicks < 2
            || !v.runner.tagged()
            || !self.live_damage_window()
            || prefix.first().is_some_and(Option::is_some)
        {
            return None;
        }
        let draw = v
            .offers
            .iter()
            .position(|a| a.kind == OfferKind::Draw && !a.early_answer)?;
        let mut pool = self.remaining_corp_deck()?;
        for id in prefix.iter().flatten() {
            let count = pool.get_mut(id)?;
            *count = count.checked_sub(1)?;
        }
        let mut hits = 0;
        let mut unseen = 0;
        for (id, copies) in pool {
            let n = i64::from(copies);
            unseen += n;
            let Some(d) = definition(id) else { continue };
            if id.card().kind != Kind::Operation
                || !d.tag_scaled_damage()
                || !self.conditions(d, v.runner.tags, false)
            {
                continue;
            }
            let spare = self.clicks - 1 - play_clicks(id);
            let bank = self.credits + spare - i64::from(id.card().cost.unwrap_or_default());
            if spare < 0 || bank < 0 {
                continue;
            }
            let card = Seen {
                id: Some(id),
                ..Default::default()
            };
            let hit = self.strike(&card, d, v.runner.tags);
            if hit.bid <= bank && hit.damage > v.runner.hand_size as i64 {
                hits += n;
            }
        }
        (hits > 0).then(|| (draw, hits as f64 / unseen as f64))
    }
}
