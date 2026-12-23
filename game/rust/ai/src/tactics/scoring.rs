//! Estimate score damage on either seat's observation. Installing an
//! agenda, rezzing a threat and keeping it after paying a trash cost
//! are separate requirements.
use super::*;

impl Seat<'_> {
    pub(crate) fn printed_hit(&self, id: PrintId, facts: Facts) -> i64 {
        let Some(d) = definition(id) else { return 0 };
        let mut hit = Strike::default();
        for effect in effects(id, Event::Scored) {
            if let Effect::Psi(_) = effect
                && let Some(stake) = d.psi
            {
                let amount = |effects: &[Effect]| {
                    effects
                        .iter()
                        .filter_map(|&e| match d.impact(e, facts)? {
                            Impact::Damage(_, n) => Some(n as i64),
                            Impact::Tags(_) | Impact::ScoreTurnTags(_) | Impact::AddToScore(..) => {
                                None
                            }
                        })
                        .sum::<i64>()
                };
                hit.damage += amount(stake.on_same).min(amount(stake.on_different));
            } else {
                hit.effect(d, effect, facts);
            }
        }
        if hit.meat > 0 {
            let bonus = self.meat_bonus();
            hit.damage += bonus - self.meat_shield().min(hit.meat + bonus);
        }
        hit.damage
    }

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
        let facts = self.view.combat_facts(self.view.runner.tags);
        let mut hit = self
            .view
            .corp
            .active_identity
            .map_or(0, |identity| self.printed_hit(identity, facts));
        if !sacrifice || self.opponent.is_some() {
            hit += self.printed_hit(id, facts);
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
    /// Keep the public board adjustments to the base cost. The card's
    /// changing text is a signed contribution, not the whole requirement.
    pub(crate) fn projected_requirement(
        &self,
        p: &Seen,
        after: trace7_rules::cards::behavior::Stats,
    ) -> Option<i64> {
        let Some(rule) = rules(p).and_then(|d| d.requirement) else {
            return p
                .advancement
                .or_else(|| printed(p)?.advancement.map(i64::from));
        };
        // A printed X has no numeric base. The engine already included
        // any external adjustments when it quoted the variable requirement.
        let before = self.agenda_stats(self.view.runner.hand_size);
        let amount = p
            .variable_requirement?
            .after_change(rule(before), rule(after))?;
        Some(i64::from(amount))
    }

    pub(crate) fn stats_after_tags(&self, physical: i64) -> trace7_rules::cards::behavior::Stats {
        let r = &self.view.runner;
        trace7_rules::cards::behavior::Stats {
            effective_tags: card_tags(r.effective_tags_with(physical)),
            removable_tags: card_tags(physical),
            tagged: r.tagged_with(physical),
            ..self.agenda_stats(r.hand_size)
        }
    }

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
            if d.requirement.is_none() {
                continue;
            }
            let stats = trace7_rules::cards::behavior::Stats {
                grip: grip as usize,
                archives: c.discard.len() + 1,
                corp_credits: credits as i16,
                hq: self.hand.len().saturating_sub(1),
                ..self.stats_after_tags(r.tags + tag_delta)
            };
            let Some(total) = self.projected_requirement(p, stats) else {
                continue;
            };
            let need = (total - p.counters.advancement).max(0);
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
            stolen_last_turn: r.stolen_last_turn as i16,
            hq: c.hand_size,
            core: r.core,
        }
    }
}
