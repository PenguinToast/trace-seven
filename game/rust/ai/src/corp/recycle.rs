//! Recycle agendas in a single batch. Both pickers leave selected copies
//! in their original zones until confirmation, so forecasts and choices
//! use the same plan without storing additional private information.
use super::*;

pub(crate) fn capacity(d: &Definition) -> Option<u8> {
    use trace7_rules::cards::{CorpEffect::Batch, orders::Batch::RevealFacedownAndShuffle};
    d.abilities
        .iter()
        .flat_map(|a| a.effects())
        .find_map(|step| {
            if let Effect::Corp(Batch(RevealFacedownAndShuffle(limit))) = step {
                Some(*limit)
            } else {
                None
            }
        })
}

pub(super) struct Recycle<'a> {
    pub from_archives: Vec<&'a Seen>,
    pub from_hand: Vec<&'a Seen>,
}

impl Recycle<'_> {
    pub(super) fn total(&self) -> i64 {
        (self.from_archives.len() + self.from_hand.len()) as i64
    }
}

impl Seat<'_> {
    /// A score accelerated by recycling can move the winning breach
    /// to R&D. Check the *payment*, including the cards still in Archives,
    /// before committing to the first action of the scoring line.
    pub(super) fn protect_recycle(&self, line: &score::Line<'_>) -> Option<(usize, f64)> {
        if line.recycle == 0 || self.opponent.is_none() || self.level != ARCHITECT {
            return None;
        }
        let target = self
            .hand
            .iter()
            .chain(self.view.servers.iter().flat_map(|s| s.root_contents()))
            .find(|p| p.uid == line.target)?;
        let payment = self.recycling_plan(target, line.recycle);
        let left = self
            .view
            .corp
            .discard
            .iter()
            .chain(self.server("archives").root_contents())
            .filter(|p| !payment.from_archives.iter().any(|f| p.uid == f.uid))
            .filter_map(|p| crate::prizes::prize(p.id?, true))
            .sum::<usize>();
        if near_win(&self.view.runner, left as i64) {
            return None;
        }
        let rd = self.server("rd");
        let width = self.installed_accesses("rd") as usize;
        let (hit, risk) = self.shuffled_risk(&payment, width)?;
        let before = self.rd_risk(width)?;
        let urgent = risk >= 0.75
            || (risk > 0. && hit >= 0.5 && hit > before.0)
            || risk >= 0.25 && risk > before.1;
        let reserve = line.remaining_bank;
        let prevented = hit + self.view.runner.goal as f64 * risk;
        let adequate = |g: defense::Guard| g.stop || g.tax > self.view.runner.credits as f64 + 3.;
        if urgent && !adequate(self.coverage_after(rd, reserve, None)) {
            let budget = if risk >= 0.75 { self.credits } else { reserve };
            if reserve < self.credits && self.coverage_after(rd, budget + 1, None).stop {
                return self
                    .view
                    .offers
                    .iter()
                    .position(|a| a.kind == OfferKind::Credit && legal(a))
                    .map(|i| (i, prevented));
            }
            if let Some(i) = self
                .view
                .offers
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    if a.kind != OfferKind::Play
                        || !legal(a)
                        || a.server.as_deref() != Some("rd")
                        || printed(a)?.kind != Kind::Ice
                    {
                        return None;
                    }
                    let ice = self.hand.iter().find(|p| a.card.as_ref() == Some(&p.uid))?;
                    adequate(self.coverage_after(rd, self.credits - cost(a), Some(ice)))
                        .then_some((defense::fee(ice), i))
                })
                .min()
                .map(|(_, i)| i)
            {
                return Some((i, prevented));
            }
        }
        Some((line.action, 0.))
    }

    pub(super) fn recycle_choice(&self, offer: &Offer) -> Option<i64> {
        if !matches!(
            offer.pick_purpose,
            Some(PickPurpose::Trash | PickPurpose::Recycle)
        ) {
            return None;
        }
        let limit = rules(self.view.focus.as_ref()?).and_then(capacity)?;
        if offer.unselect {
            return Some(-20);
        }
        let card = offer.card.as_ref()?;
        if self.view.run.is_some() && offer.pick_purpose == Some(PickPurpose::Trash) {
            let keep_out = self.view.run.as_ref().is_some_and(|run| run.server == "hq")
                && self.rescue_from_hq(limit).contains(&card.as_str());
            return Some(if keep_out { 180 } else { -20 });
        }
        let target = self.memory.intent.advance_recipient(self.view).or_else(|| {
            self.view
                .servers
                .iter()
                .flat_map(|s| s.root_contents())
                .find(agenda)
        });
        if self.view.active.is_corp()
            && self.view.run.is_none()
            && let Some(target) = target
        {
            let plan = self.recycling_plan(target, limit);
            let take = if offer.pick_purpose == Some(PickPurpose::Trash) {
                plan.from_hand
            } else {
                plan.from_archives
            };
            return Some(if take.iter().any(|p| &p.uid == card) {
                160
            } else {
                -20
            });
        }
        Some(if agenda(offer) { 160 } else { -20 })
    }

    fn exposure(&self, name: &str, size: usize) -> f64 {
        if size == 0 {
            return 0.;
        }
        let guard = self.guard(self.server(name), self.credits);
        if guard.stop || guard.tax > (self.view.runner.credits + 3) as f64 {
            return 0.;
        }
        if name == "archives" {
            return 1.;
        }
        let extra = self
            .memory
            .knowledge
            .expected_extra_accesses(self.view, self.opponent, name);
        ((self.installed_accesses(name) + extra) / size as f64).min(1.)
    }

    pub(super) fn recycling_plan(&self, target: &Seen, capacity: u8) -> Recycle<'_> {
        let cap = left(target).clamp(0, i64::from(capacity)) as usize;
        let eligible = |p: &&Seen| p.uid != target.uid && agenda(*p);
        let mut archives: Vec<_> = self
            .view
            .corp
            .discard
            .iter()
            .filter(|p| p.facedown_in_archives)
            .filter(eligible)
            .collect();
        let mut hand: Vec<_> = self.hand.iter().filter(eligible).collect();
        let count = cap.min(archives.len() + hand.len());
        let slots = count.saturating_sub(archives.len());
        let prize = |p: &Seen, bin| {
            p.id.and_then(|id| crate::prizes::prize(id, bin))
                .unwrap_or(0)
        };
        let need = (self.view.runner.goal - self.view.runner.points).max(0) as usize;
        if count > 0 && archives.len() > count {
            let clear = archives.iter().any(|p| prize(p, true) >= need)
                && self.exposure("archives", archives.len()) > 0.;
            archives.sort_by_key(|p| {
                if clear {
                    usize::MAX - prize(p, true)
                } else {
                    prize(p, false)
                }
            });
        }
        if slots > 0 && hand.len() > slots {
            let size = self.hand.len()
                - usize::from(self.hand.iter().any(|p| p.uid == target.uid))
                - slots;
            let hide = hand.iter().any(|p| prize(p, false) >= need)
                && self.exposure("hq", size)
                    > self.exposure("rd", self.view.corp.deck as usize + count);
            let keep = self.held_score_award(target).map(|(uid, _)| uid);
            hand.sort_by_key(|p| {
                let value = prize(p, false);
                (
                    Some(p.uid.as_str()) == keep,
                    if hide { usize::MAX - value } else { value },
                )
            });
        }
        archives.truncate(count);
        hand.truncate(slots);
        Recycle {
            from_archives: archives,
            from_hand: hand,
        }
    }
}

impl Seat<'_> {
    /// A start-of-turn payout competes with the mandatory draw and all
    /// earlier payouts. Always check the present piles before accepting.
    pub(super) fn start_resource_choice(&self, a: &Offer) -> Option<i64> {
        let source = rules(self.view.focus.as_ref()?)?;
        let c = &self.view.corp;
        if let Some(yes) = a.answer
            && a.pick_purpose == Some(PickPurpose::Draw)
            && let Some(look) = source.start_filter()
        {
            let keep = trace7_rules::cards::Selection::kept_after_filter(look.into()) as i64;
            let look = i64::from(look);
            let room = c.limit - c.hand_size as i64;
            let accept = c.deck > look + 1 && room > 0 && (c.deck > 3 * look || room > keep);
            return Some(if accept == yes { 120 } else { 0 });
        }
        if !matches!(
            source.order_rule,
            Some(trace7_rules::cards::orders::Rule::TrashOrReveal { .. })
        ) || a.kind != OfferKind::Select
        {
            return None;
        }
        let copy = a.card.as_ref()?;
        if c.discard.iter().any(|p| &p.uid == copy) {
            let advance = self
                .view
                .servers
                .iter()
                .flat_map(|s| s.root_contents())
                .any(|p| agenda(p) && left(p) > 0);
            return Some(if !advance {
                -10
            } else if agenda(a) {
                180
            } else {
                220
            });
        }
        // Only the alternative paid from HQ actually trashes a card.
        if a.pick_purpose != Some(PickPurpose::Trash) {
            return None;
        }
        if c.deck <= 2
            || agenda(a)
            || rules(a).is_some_and(|d| d.tag_cost_damage().is_some() || d.damage_mode().is_some())
                && self.lethal_on_current_tags()
        {
            return Some(-10);
        }
        Some(160 - self.hq_preservation(a.id?))
    }
}
