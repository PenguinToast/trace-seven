//! Weigh the risk of discarding agendas against finding a live answer.
use super::*;
use crate::prizes::prize;
use trace7_rules::cards::{CorpEffect, ai::Setup};

pub(super) fn transaction(card: &Seen) -> Option<i64> {
    let terms = rules(card)?.refill()?;
    (terms.credits > 0).then_some(terms.credits)
}

pub(super) fn answer(id: PrintId) -> bool {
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
    /// A dedicated agenda counter can advance an offered ice without
    /// spending a click or credit. Prefer the attacked server, a complete
    /// transfer for an operation in hand, or a first counter on a defense.
    pub(crate) fn free_ice_counter(&self, a: &Offer) -> Option<i64> {
        use trace7_rules::cards::{
            Cost, Orders,
            orders::{Placement, Rule},
        };
        if !self.corp() || self.level != ARCHITECT {
            return None;
        }
        let d = match a.kind {
            OfferKind::Ability if cost(a) == 0 && a.click_cost == 0 => rules(a)?,
            OfferKind::Select if a.pick_purpose == Some(PickPurpose::Advance) => {
                rules(self.view.focus.as_ref()?)?
            }
            _ => return None,
        };
        let [ability] = d.abilities else { return None };
        let [
            Effect::Corp(CorpEffect::Orders(Orders::PlaceOn {
                count,
                target: Placement::AdvanceableIce,
            })),
        ] = ability.effects()
        else {
            return None;
        };
        if !matches!(ability.cost, Cost::Agenda(1)) {
            return None;
        }
        if a.kind == OfferKind::Ability {
            return (a.ability_id == Some(ability.id)).then_some(125);
        }
        let (site, ice) = self
            .view
            .servers
            .iter()
            .find_map(|s| Some((s, s.ice.iter().find(|p| Some(&p.uid) == a.card.as_ref())?)))?;
        let n = ice.counters.advancement;
        let transfer = self.hand.iter().filter_map(rules).any(|d| matches!(
            d.order_rule, Some(Rule::Transfer { amount_limit: Some((limit, _)), ice_only: false, .. })
            if n < i64::from(*limit) && n + i64::from(*count) >= i64::from(*limit)
        ));
        let attacked = self.view.run.as_ref().is_some_and(|r| r.server == site.id);
        Some(
            120 + 12 * i64::from(attacked)
                + 6 * i64::from(transfer)
                + 3 * i64::from(n == 0)
                + i64::from(site.root_contents().any(agenda)),
        )
    }

    pub(super) fn pending_strength_bonus(&self, a: &Offer) -> Option<bool> {
        let bonus = rules(a)?.protection?;
        let ice = self
            .view
            .servers
            .iter()
            .flat_map(|s| &s.ice)
            .find(|ice| a.card.as_ref() == Some(&ice.uid))?;
        let pending = bonus.awaiting_advancement(ice.ice_advancement())?;
        Some(pending && !ice.suppressed)
    }

    // Rank the investment below a basic credit while the scoring and
    // rez reserve is short. Once funded, the strength boost beats idle cash.
    pub(super) fn invest_in_ice(&self, a: &Offer) -> Option<i64> {
        if let Some(pending) = self.pending_strength_bonus(a) {
            return Some(if pending && self.credits > 6 { 21 } else { 0 });
        }
        if self.level != ARCHITECT || self.credits <= 6 || rules(a)?.strength.is_none() {
            return None;
        }
        let (site, ice) = self.view.servers.iter().find_map(|s| {
            Some((
                s,
                s.ice
                    .iter()
                    .find(|p| p.rezzed && !p.suppressed && a.card.as_ref() == Some(&p.uid))?,
            ))
        })?;
        let defended = match site.id.as_str() {
            "rd" => self.view.corp.deck > 0,
            "hq" => self.hand.iter().any(agenda),
            "archives" => self.view.corp.discard.iter().any(agenda),
            _ => {
                site.root_contents().any(agenda)
                    || self.hand.iter().any(agenda) && install::vacant(site)
            }
        };
        if !defended {
            return Some(0);
        }
        let before = self.guard(site, self.credits);
        if before.stop || before.toll > self.contest_bank(3) + self.run_funding(site) {
            return Some(0);
        }
        // A single counter may not cross a pump threshold. Compare
        // funded routes up to the remaining advances on this turn.
        for n in 1..=self.clicks.min(3) {
            let bank = self.credits - cost(a) - n + 1;
            if bank < before.paid || self.breaks_reserve(bank, None) {
                break;
            }
            let Some(alternative) = self.armored_after(ice, site, n) else {
                continue;
            };
            let improved = self.coverage_with(
                site,
                bank,
                defense::Layer::Substitute {
                    slot: ice,
                    alternative: &alternative,
                },
            );
            if improved.stop || improved.toll > before.toll {
                return Some(21);
            }
        }
        Some(0)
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
    pub(super) fn expects_draw(
        &self,
        first: usize,
        scores: &[f64],
        income_reserve: Option<i64>,
    ) -> bool {
        let offers = &self.view.offers;
        let Some(credit) = offers
            .iter()
            .find(|a| a.kind == OfferKind::Credit && legal(a))
        else {
            return false;
        };
        let mut cash = self.credits;
        let mut hand = self.hand.to_vec();
        let mut projected = Vec::<Server>::new();
        let mut candidate = &offers[first];
        for clicks in (1..self.clicks).rev() {
            if candidate.kind == OfferKind::Credit {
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
                if candidate.kind != OfferKind::Play || candidate.click_cost > 1 {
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
                    if income_reserve.is_some() {
                        return false;
                    }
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
                if a.kind != OfferKind::Play
                    || prior < 0.
                    || !legal(a)
                    || cost(a) > cash
                    || a.click_cost > clicks
                    || !hand.iter().any(|p| Some(&p.uid) == a.card.as_ref())
                {
                    continue;
                }
                if rules(a).is_some_and(|d| d.requires_first_action()) {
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
            let draw = ((hand.len() as i64) < self.view.corp.limit)
                .then(|| next.draw_priority(hand.len() as i64) as f64 / 10.);
            if let Some(reserve) = income_reserve {
                // Do not spend a click promised to an installed account or
                // a play that the current balance hides from the menu.
                let unlocks = hand.iter().filter_map(printed).any(|card| {
                    card.kind == Kind::Operation
                        && card
                            .cost
                            .is_some_and(|n| self.credits < i64::from(n) && i64::from(n) <= cash)
                });
                if unlocks {
                    return false;
                }
                if offers.iter().any(|a| {
                    !matches!(
                        a.kind,
                        OfferKind::Credit | OfferKind::Draw | OfferKind::Play
                    ) && a.click_cost > 0
                        && a.click_cost <= clicks
                        && legal(a)
                        && next.development_rank(a) as f64 / 10.
                            >= draw.unwrap_or_default().max(score)
                }) {
                    return false;
                }
                if cash < reserve {
                    continue;
                }
            }
            if draw.is_some_and(|priority| priority > score) {
                return true;
            }
        }
        false
    }
}
