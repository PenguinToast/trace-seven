//! Corp draw planning uses the same finishing search as a tutor. The
//! known R&D prefix is fixed, and all remaining draws are without replacement.
//! Only the provider is committed. Once the cards arrive we plan again.
use super::*;
use crate::draw::{self, Line};

#[derive(Debug, PartialEq)]
pub(crate) struct Dig {
    pub action: usize,
    pub probability: f64,
    pub draws: usize,
    pub outs: Vec<PrintId>,
    pub sets: Vec<Vec<PrintId>>,
}

#[derive(Clone, Copy)]
struct Provider {
    action: usize,
    count: usize,
    clicks: i64,
    cash: i64,
}

fn provider(action: usize, a: &Offer) -> Option<Provider> {
    if a.early_answer || a.secondary || a.play_warning {
        return None;
    }
    let (count, gain, lost) = match a.kind {
        "draw" => (1, 0, false),
        "play" if !printed(a)?.has_subtype("terminal") => {
            rules(a)?.ai.iter().find_map(|h| match *h {
                Hint::Refill {
                    credits,
                    draw,
                    lose_click,
                } if draw > 0 => Some((usize::from(draw), i64::from(credits), lose_click)),
                _ => None,
            })?
        }
        _ => return None,
    };
    Some(Provider {
        action,
        count,
        clicks: a.click_cost.max(1) + i64::from(lost),
        cash: gain - cost(a),
    })
}

// Weight is used only to prioritize the bounded tactical probes. The
// final score comes from exact count-vector odds over all live hands.
struct Candidates<'a> {
    ids: &'a [PrintId],
    pool: &'a List,
    fixed: &'a [PrintId],
    draws: usize,
    unknown: usize,
}
impl Candidates<'_> {
    fn expand(
        &self,
        n: usize,
        from: usize,
        hand: &mut Vec<PrintId>,
        taken: usize,
        weight: f64,
        found: &mut Vec<(f64, Vec<PrintId>)>,
    ) {
        for i in from..self.ids.len() {
            let id = self.ids[i];
            if id.card().kind == Kind::Agenda && hand.iter().any(|p| p.card().kind == Kind::Agenda)
            {
                continue;
            }
            let copies = 1 + hand.iter().filter(|&&p| p == id).count();
            let need = copies.saturating_sub(self.fixed.iter().filter(|&&p| p == id).count());
            let total = usize::from(self.pool[&id]);
            if need > total || need > 0 && taken >= self.draws {
                continue;
            }
            let w = if need > 0 {
                weight * (total - need + 1) as f64 / need as f64 * (self.draws - taken) as f64
                    / (self.unknown - taken) as f64
            } else {
                weight
            };
            hand.push(id);
            if hand.len() == n {
                found.push((w, hand.clone()));
            } else {
                self.expand(n, i, hand, taken + usize::from(need > 0), w, found);
            }
            hand.pop();
        }
    }
}

impl Seat<'_> {
    fn evaluate_draw(
        &self,
        p: Provider,
        pool: &List,
        unknown: usize,
        ids: &[PrintId],
    ) -> Option<(f64, Dig)> {
        let mut race = self.race();
        race.funds += p.cash;
        race.clicks -= p.clicks;
        if race.funds < 0 || race.clicks < 1 {
            return None;
        }
        let action = &self.view.offers[p.action];
        let hand: Vec<_> = self
            .hand
            .iter()
            .filter(|f| action.card.as_ref() != Some(&f.uid))
            .map(|p| Seen {
                id: p.id,
                uid: p.uid.clone(),
                ..Default::default()
            })
            .collect();
        let after = Seat {
            hand: &hand,
            credits: race.funds,
            clicks: race.clicks,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let fixed: Vec<_> = self
            .memory
            .knowledge
            .depths()
            .iter()
            .take(p.count)
            .flatten()
            .copied()
            .collect();
        let draws = p.count - fixed.len();
        let mut choices: Vec<_> = fixed
            .iter()
            .copied()
            .filter(|id| ids.contains(id))
            .collect();
        if draws > 0 {
            choices.extend(ids.iter().filter(|id| pool[*id] > 0).copied());
        }
        let mut distinct = Vec::new();
        for id in choices {
            if !distinct.contains(&id) {
                distinct.push(id);
            }
            if distinct.len() == 8 {
                break;
            }
        }
        let candidates = Candidates {
            ids: &distinct,
            pool,
            fixed: &fixed,
            draws,
            unknown,
        };
        let mut lines = Vec::<Line>::new();
        for size in 1..=p.count.min(3) {
            let mut combos = Vec::new();
            candidates.expand(size, 0, &mut Vec::new(), 0, 1., &mut combos);
            combos.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (_, needs) in combos.into_iter().take(if size == 2 { 16 } else { 8 }) {
                // If a strict subset is already a win, this hand has a
                // winning line. Count its probability mass only once.
                if lines.iter().any(|l| {
                    l.needs.iter().all(|id| {
                        needs.iter().filter(|n| *n == id).count()
                            >= l.needs.iter().filter(|n| *n == id).count()
                    })
                }) {
                    continue;
                }
                let fetched: Vec<_> = needs
                    .iter()
                    .map(|&id| Seen {
                        id: Some(id),
                        ..Default::default()
                    })
                    .collect();
                if after
                    .discovery_after(&fetched, Some(p.action), race)
                    .is_some()
                {
                    lines.push(Line { needs, value: 20. });
                }
            }
        }
        if lines.is_empty() {
            return None;
        }
        let limit = self.view.corp.limit;
        let fallback = (limit - self.hand.len() as i64).clamp(0, 2)
            - ((hand.len() + p.count) as i64 - limit).max(0)
            - (p.clicks - 1)
            + p.cash.min(0);
        let odds = draw::odds(pool, unknown, draws, &fixed, &lines, fallback as f64);
        if odds.probability <= 0. {
            return None;
        }
        let mut dig = Dig {
            action: p.action,
            probability: odds.probability,
            draws: p.count,
            outs: Vec::new(),
            sets: Vec::new(),
        };
        for (line, probable) in lines.into_iter().zip(odds.probable) {
            if probable <= 0. {
                continue;
            }
            if line.needs.len() == 1 {
                dig.outs.push(line.needs[0]);
            } else {
                dig.sets.push(line.needs);
            }
        }
        if p.clicks > 1 && action.kind == "draw" && dig.sets.is_empty() {
            return None;
        }
        Some((odds.score, dig))
    }

    pub(crate) fn corp_dig(&self) -> Option<Dig> {
        let c = &self.view.corp;
        if self.level != ARCHITECT
            || !self.practice
            || self.clicks < 2
            || c.deck < 2
            || self.own.is_none()
            || self.view.phase != "action"
        {
            return None;
        }
        let mut offers = Vec::<Provider>::new();
        for (index, a) in self.view.offers.iter().enumerate() {
            let Some(p) = provider(index, a) else {
                continue;
            };
            if p.count as i64 >= c.deck
                || p.clicks >= self.clicks
                || offers
                    .iter()
                    .any(|o| o.count == p.count && o.cash == p.cash && o.clicks == p.clicks)
            {
                continue;
            }
            offers.push(p);
        }
        if offers.is_empty() {
            return None;
        }
        offers.sort_by_key(|p| std::cmp::Reverse(p.count));
        offers.truncate(3);
        if c.deck >= 3
            && self.clicks >= 3
            && !offers
                .iter()
                .any(|p| p.count > 1 && p.clicks == 1 && p.cash >= 0)
            && let Some(&basic) = offers
                .iter()
                .find(|p| self.view.offers[p.action].kind == "draw")
        {
            offers.push(Provider {
                count: 2,
                clicks: 2,
                ..basic
            });
        }
        let mut pool = self.remaining_corp_deck()?;
        let mut ids: Vec<_> = pool
            .keys()
            .filter(|&&id| search::useful(id))
            .copied()
            .collect();
        if ids.is_empty() {
            return None;
        }
        ids.sort_by_key(|&id| (std::cmp::Reverse(pool[&id]), id.name()));
        let mut unknown = c.deck as usize;
        for id in self.memory.knowledge.depths().iter().flatten() {
            let n = pool.get_mut(id)?;
            *n = n.checked_sub(1)?;
            unknown = unknown.checked_sub(1)?;
        }
        offers
            .into_iter()
            .filter_map(|p| self.evaluate_draw(p, &pool, unknown, &ids))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|(score, _)| *score > 2.)
            .map(|(_, d)| d)
    }
}
