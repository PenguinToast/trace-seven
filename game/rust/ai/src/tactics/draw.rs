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
            || !self.view.runner.tagged()
            || self.lethal_on_current_tags()
        {
            return false;
        }
        let guaranteed = self.guaranteed_draw(prefix, n);
        if guaranteed.is_empty() {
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
        candidate.lethal_on_current_tags()
    }

    pub(super) fn damage_draw(&self) -> Option<usize> {
        let c = &self.view.corp;
        if self.level == APPRENTICE || !self.view.runner.tagged() || !self.practice {
            return None;
        }
        let prefix = self.memory.knowledge.depths();
        if c.deck <= 4 || !prefix.is_empty() {
            for (i, a) in self.view.offers.iter().enumerate() {
                if a.kind != "rez" || a.secondary || a.early_answer {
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
            .position(|a| a.kind == "draw" && !a.early_answer)?;
        for n in 1..self.clicks.min(4) {
            if self.winning_damage_draw(prefix, n as usize, self.clicks - n, 0) {
                return Some(draw);
            }
        }
        // Hard also digs for a possible winning tag attack, but only if
        // the payment and action clicks are reachable after the draw.
        if self.level == ARCHITECT
            && self.opponent.is_some()
            && c.deck > 2
            && prefix.first().is_none_or(Option::is_none)
            && let Some(pool) = self.remaining_corp_deck()
        {
            for &id in pool.keys() {
                let Some(d) = definition(id) else {
                    continue;
                };
                if id.card().kind != Kind::Operation
                    || !self.conditions(d, self.view.runner.tags, false)
                    || i64::from(id.card().cost.unwrap_or_default())
                        > self.credits + self.clicks - 2
                    || !d.ai.iter().any(|h| {
                        matches!(
                            h,
                            Hint::TaggedDamage { .. }
                                | Hint::DamagePerTag { .. }
                                | Hint::MeatPerTag(_)
                        )
                    })
                {
                    continue;
                }
                let card = Seen {
                    id: Some(id),
                    ..Default::default()
                };
                if self.strike(&card, d, self.view.runner.tags).damage
                    > self.view.runner.hand_size as i64
                {
                    return Some(draw);
                }
            }
        }
        None
    }
}
