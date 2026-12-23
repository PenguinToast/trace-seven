//! Estimate score damage on either seat's observation. Installing an
//! agenda, rezzing a threat and keeping it after paying a trash cost
//! are separate requirements.
use super::*;

fn printed_hit(id: PrintId) -> i64 {
    effects(id, Event::Scored)
        .filter_map(|e| match e {
            Effect::Damage(_, n) => Some(i64::from(n)),
            Effect::Psi(_) => {
                let stake = definition(id)?.psi?;
                let amount = |effects: &[Effect]| {
                    effects
                        .iter()
                        .map(|e| match e {
                            Effect::Damage(_, n) => i64::from(*n),
                            _ => 0,
                        })
                        .sum::<i64>()
                };
                Some(amount(stake.on_same).min(amount(stake.on_different)))
            }
            _ => None,
        })
        .sum()
}

impl Seat<'_> {
    pub(super) fn score_damage(&self, id: PrintId, installed: bool, mut budget: i64) -> i64 {
        let Some(d) = definition(id) else {
            return 0;
        };
        let sacrifice = d.scoring.is_some_and(|s| s.cost_restriction.is_some());
        let mut spare = self
            .view
            .servers
            .iter()
            .map(|s| s.root.len() + s.ice.len())
            .sum::<usize>()
            .saturating_sub(usize::from(installed));
        if sacrifice && spare == 0 {
            return 0;
        }
        let mut hit = self.view.corp.active_identity.map_or(0, printed_hit);
        if !sacrifice || self.opponent.is_some() {
            hit += printed_hit(id);
            for effect in effects(id, Event::Scored) {
                if let Effect::Damage(Damage::Meat, n) = effect {
                    let bonus = self.meat_bonus();
                    hit += bonus - self.meat_shield().min(i64::from(n) + bonus);
                }
            }
        }
        if self.view.runner.tagged() {
            hit +=
                d.ai.iter()
                    .find_map(|h| match h {
                        Hint::ScoreDamageIfTagged(n) => Some(i64::from(*n)),
                        _ => None,
                    })
                    .unwrap_or_default();
        }
        let mut least = None;
        for p in self.view.servers.iter().flat_map(|s| &s.root) {
            let Some(amount) = Self::first_agenda_hit(p) else {
                continue;
            };
            if !p.rezzed {
                if !self.corp() {
                    continue;
                }
                let cost = p.rez_cost.unwrap_or_else(|| {
                    i64::from(printed(p).and_then(|f| f.cost).unwrap_or_default())
                });
                if cost > budget {
                    continue;
                }
                budget -= cost;
            }
            hit += amount;
            spare = spare.saturating_sub(1);
            least = Some(least.map_or(amount, |previous: i64| previous.min(amount)));
        }
        if sacrifice && spare == 0 {
            hit -= least.unwrap_or_default();
        }
        hit
    }

    pub(crate) fn lethal_score_after(&self, p: &impl Visible, budget: i64) -> bool {
        !self.flatline_blocked()
            && p.print().is_some_and(|id| {
                let installed = self
                    .view
                    .servers
                    .iter()
                    .any(|s| s.root.iter().any(|p| p.print() == Some(id)));
                self.score_damage(id, installed, budget) > self.view.runner.hand_size as i64
            })
    }

    pub(crate) fn score_exposure(&self) -> i64 {
        let Some(list) = self.opponent else {
            return 0;
        };
        list.keys()
            .copied()
            .filter(|id| id.card().kind == Kind::Agenda && self.can_score_next_turn(*id, list))
            .map(|id| {
                let installed = self.view.servers.iter().any(|s| {
                    s.root.iter().any(|p| {
                        p.print()
                            .or_else(|| self.memory.knowledge.known_root(&p.uid))
                            == Some(id)
                    })
                });
                self.score_damage(id, installed, 0)
            })
            .max()
            .unwrap_or_default()
    }
}

impl Seat<'_> {
    /// A nonlethal hit can be the opening of a scoring line. Recalculate
    /// the requirement with the public grip and tag totals after payment.
    pub(crate) fn score_after_hit(&self, played: &Offer, hit: i64, tag_delta: i64) -> bool {
        let credits = self.credits - cost(played);
        let clicks = self.clicks - played.click_cost.max(1);
        let c = &self.view.corp;
        let r = &self.view.runner;
        let grip = r.hand_size as i64 - hit;
        if grip < 0 || credits < 0 || clicks < 0 {
            return false;
        }
        let installed = self
            .view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .find(|p| agenda(*p));
        let available = installed.into_iter().chain(
            self.hand
                .iter()
                .filter(|p| installed.is_none() && agenda(*p)),
        );
        for p in available {
            let Some(id) = p.id else { continue };
            let Some(d) = definition(id) else { continue };
            if p.cannot_score || installed.is_none() && self.blocks_same_turn_score(p) {
                continue;
            }
            let Some(requirement) = d.requirement else {
                continue;
            };
            let stats = trace7_rules::cards::behavior::Stats {
                effective_tags: card_tags(r.effective_tags_with(r.tags + tag_delta)),
                removable_tags: card_tags(r.tags + tag_delta),
                tagged: r.tagged_with(r.tags + tag_delta),
                archives: c.discard.len() + 1,
                corp_credits: credits as i16,
                hq: self.hand.len().saturating_sub(1),
                ..self.agenda_stats(grip as usize)
            };
            let need = (i64::from(requirement(stats)) - p.counters.advancement).max(0);
            if need > credits || need + i64::from(installed.is_none()) > clicks {
                continue;
            }
            if self.score_damage(id, installed.is_some(), credits - need) > grip
                || near_win(c, i64::from(id.card().points.unwrap_or_default()))
            {
                return true;
            }
        }
        false
    }
}

impl Seat<'_> {
    /// Shared forecast for an action-phase score on visible resources.
    pub(crate) fn agenda_stats(&self, grip: usize) -> trace7_rules::cards::behavior::Stats {
        let c = &self.view.corp;
        let r = &self.view.runner;
        trace7_rules::cards::behavior::Stats {
            grip,
            effective_tags: card_tags(r.effective_tags()),
            removable_tags: card_tags(r.tags),
            tagged: r.tagged(),
            archives: c.discard.len(),
            corp_action_phase: true,
            corp_turn: true,
            corp_income: false,
            unbroken_rows: 0,
            bad_pub: c.bad_pub as u8,
            corp_credits: c.credits as i16,
            runner_credits: r.credits as i16,
            runner_scored: r.scored.len(),
            runner_installed: self.view.rig.len(),
            runner_clicks: r.clicks as u8,
            successful_run: false,
            threat: c.points.max(r.points) as i16,
            scored_this_turn: c.scored_this_turn as i16,
            hq: c.hand_size,
            core: r.core,
        }
    }
}
