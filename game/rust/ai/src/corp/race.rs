//! Weigh the risk of discarding agendas against finding a live answer.
use super::*;
use crate::prizes::prize;
use trace7_rules::cards::{CorpEffect, ai::Setup};

pub(super) fn transaction(card: &Seen) -> Option<i64> {
    rules(card)?.ai.iter().find_map(|h| match *h {
        Hint::Refill {
            credits: n @ 1.., ..
        } => Some(i64::from(n)),
        _ => None,
    })
}

fn answer(id: PrintId) -> bool {
    id.card().kind == Kind::Ice
        || definition(id).is_some_and(|d| {
            d.ai.iter().any(|h| matches!(h, Hint::Scoring(_)))
                || d.play
                    .iter()
                    .chain(d.abilities.iter().flat_map(|a| a.effects()))
                    .any(|e| {
                        matches!(
                            e,
                            Effect::Corp(CorpEffect::Recycle(_) | CorpEffect::RecycleIfChosen(_))
                        )
                    })
        })
}

impl Seat<'_> {
    // Rank the investment below a basic credit while the scoring and
    // rez reserve is short. Once funded, the strength boost beats idle cash.
    pub(super) fn invest_in_ice(&self, a: &Offer) -> Option<i64> {
        let threshold = rules(a)?.ai.iter().find_map(|h| match h {
            Hint::StrengthThreshold(n) => Some(i64::from(*n)),
            _ => None,
        })?;
        let ice = self
            .view
            .servers
            .iter()
            .flat_map(|s| &s.ice)
            .find(|ice| a.card.as_ref() == Some(&ice.uid))?;
        Some(
            if self.credits > 6 && ice.counters.advancement < threshold {
                21
            } else {
                0
            },
        )
    }

    pub(super) fn dig_through_flood(&self, agendas: i64, deployed: bool) -> bool {
        let c = &self.view.corp;
        // Multiaccess is already live. Look for a countermeasure while
        // there is still room to discard two blanks if the draw misses.
        if agendas < c.limit - 1
            && self.rig().filter_map(rules).any(|d| {
                d.ai.iter()
                    .any(|h| matches!(h, Hint::Setup(Setup::GrowingAccess) | Hint::ExtraAccess))
            })
        {
            return true;
        }
        if deployed || agendas > c.limit {
            return false;
        }
        let Some(pool) = self.remaining_corp_deck() else {
            return false;
        };
        if agendas < c.limit {
            return pool.iter().any(|(&id, &n)| n > 0 && answer(id));
        }
        if c.discard.iter().any(agenda) {
            return false;
        }
        if let Some(id) = self.memory.knowledge.top() {
            return answer(id);
        }
        let Some(hq) = self.view.servers.iter().find(|s| s.id == "hq") else {
            return false;
        };
        let cover = self.guard(hq, self.credits);
        let r = &self.view.runner;
        if cover.stop || cover.tax > r.credits as f64 {
            return false;
        }
        let mut peak = self
            .hand
            .iter()
            .filter_map(|p| prize(p.id?, true))
            .max()
            .unwrap_or_default();
        let (mut tools, mut risks) = (0usize, 0usize);
        for (&id, &count) in &pool {
            if count == 0 {
                continue;
            }
            if let Some(value) = prize(id, true) {
                peak = peak.max(value);
                risks += count as usize;
            } else if answer(id) {
                tools += count as usize;
            }
        }
        tools > risks && (risks == 0 || r.points + 2 * (peak as i64) < r.goal)
    }
}

impl Seat<'_> {
    /// Several good plays can be competing for one open server. Reprice the
    /// remaining actions after each install before reserving all three clicks.
    pub(super) fn expects_draw(&self, first: usize, scores: &[f64]) -> bool {
        let offers = &self.view.offers;
        let Some(credit) = offers.iter().find(|a| a.kind == "credit" && legal(a)) else {
            return false;
        };
        let mut cash = self.credits;
        let mut hand = self.hand.to_vec();
        let mut projected = Vec::<Server>::new();
        let mut candidate = &offers[first];
        for clicks in (1..self.clicks).rev() {
            if candidate.kind == "credit" {
                cash += 1;
                // A newly affordable operation was absent from the original
                // menu. Its future priority cannot be inferred from that menu.
                if hand.iter().any(|card| {
                    transaction(card).is_some()
                        && printed(card).and_then(|p| p.cost).map(i64::from) == Some(cash)
                }) {
                    return false;
                }
            } else {
                if candidate.kind != "play" || candidate.click_cost > 1 {
                    return false;
                }
                let Some(position) = hand
                    .iter()
                    .position(|p| Some(&p.uid) == candidate.card.as_ref())
                else {
                    return false;
                };
                let card = hand.remove(position);
                if printed(&card).is_some_and(|c| c.kind == Kind::Ice) {
                    let Some(dest) = candidate.server.as_deref() else {
                        return false;
                    };
                    let target = if let Some(site) = projected.iter_mut().find(|s| s.id == dest) {
                        site
                    } else {
                        let original = self.server(dest);
                        projected.push(Server {
                            id: dest.to_owned(),
                            ice: original.ice.clone(),
                            root: original.root.clone(),
                            lingering: original.lingering.clone(),
                            marked: original.marked,
                        });
                        projected.last_mut().unwrap()
                    };
                    cash -= target.ice.len() as i64;
                    target.ice.push(card);
                } else if rules(&card).is_some_and(|d| matches!(d.play, [Effect::Gain(_)]))
                    && self.cash_gain(candidate) > 0
                {
                    cash += self.cash_gain(candidate);
                } else {
                    return false;
                }
            }
            let next = Seat {
                hand: &hand,
                credits: cash,
                clicks,
                estimates: Default::default(),
                new_server: Default::default(),
                ..*self
            };
            candidate = credit;
            let mut score = next.development_rank(credit) as f64 / 10.;
            for (a, &prior) in offers.iter().zip(scores) {
                if a.kind != "play"
                    || prior < 0.
                    || !legal(a)
                    || cost(a) > cash
                    || a.click_cost > clicks
                    || !hand.iter().any(|p| Some(&p.uid) == a.card.as_ref())
                {
                    continue;
                }
                if rules(a).is_some_and(|d| {
                    d.requires
                        .contains(&trace7_rules::cards::Condition::FirstAction)
                }) {
                    continue;
                }
                let value = if let Some(face) = printed(a).filter(|c| c.kind == Kind::Ice) {
                    let dest = a.server.as_deref().unwrap_or_default();
                    let target = projected
                        .iter()
                        .find(|s| s.id == dest)
                        .unwrap_or_else(|| next.server(dest));
                    next.ice_install(a, face, target)
                } else {
                    next.development_rank(a) as f64 / 10.
                };
                if value > score {
                    candidate = a;
                    score = value;
                }
            }
            if (hand.len() as i64) < self.view.corp.limit
                && next.draw_priority(hand.len() as i64) as f64 / 10. > score
            {
                return true;
            }
        }
        false
    }
}
