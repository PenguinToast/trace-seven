//! Estimate score damage on either seat's observation. Installing an
//! agenda, rezzing a threat and keeping it after paying a trash cost
//! are separate requirements.
use super::*;

/// The newly scored copy joins existing observers before the score
/// triggers resolve. Only promise the free, fixed Corp damage option.
fn score_observer(id: PrintId) -> Option<(Damage, u16)> {
    if id.card().kind != Kind::Agenda {
        return None;
    }
    let choice = definition(id)?.optional_choice(Event::AgendaScored, Default::default())?;
    let [Effect::Damage(kind, amount)] = choice.yes.instructions()? else {
        return None;
    };
    (choice.side.is_corp()
        && matches!(
            choice.yes.payment,
            trace7_rules::cards::behavior::Payment::Ordinary
        )
        && choice.yes.price.affordable(0, 0))
    .then_some((*kind, *amount))
}

impl Seat<'_> {
    fn scored_hits(&self) -> impl Iterator<Item = (Damage, u16)> + '_ {
        self.view
            .corp
            .scored
            .iter()
            .filter(|p| !p.suppressed)
            .filter_map(Visible::print)
            .filter_map(score_observer)
    }

    /// Resolve each score trigger against the same remaining protection.
    /// A psi result can promise only the lesser of its two attacks.
    fn score_triggers(&self, state: &mut Option<Race>, id: PrintId, facts: Facts) {
        let Some(d) = definition(id) else { return };
        let apply = |state: &mut Option<Race>, effect: Effect| {
            let mut hit = Strike::default();
            hit.effect(d, effect, facts);
            if hit.damage == 0 {
                return;
            }
            if hit.meat > 0 {
                let bonus = self.meat_bonus();
                hit.meat += bonus;
                hit.damage += bonus;
            }
            state.get_or_insert_with(|| self.race()).apply(self, hit);
        };
        for effect in effects(id, Event::Scored) {
            if let Effect::Psi(_) = effect
                && let Some(stake) = d.psi
            {
                let branch = |effects: &[Effect]| {
                    let mut next = *state;
                    for &effect in effects {
                        apply(&mut next, effect);
                    }
                    next
                };
                let same = branch(stake.on_same);
                let different = branch(stake.on_different);
                *state = same
                    .zip(different)
                    .map(|(a, b)| if a.grip > b.grip { a } else { b });
            } else {
                apply(state, effect);
            }
        }
    }

    pub(crate) fn printed_hit(&self, id: PrintId, facts: Facts) -> i64 {
        let mut state = None;
        self.score_triggers(&mut state, id, facts);
        state.map_or(0, |s| self.view.runner.hand_size as i64 - s.grip)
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
        let mut state = None;
        if let Some(identity) = self.view.corp.active_identity {
            self.score_triggers(&mut state, identity, facts);
        }
        if !sacrifice || self.opponent.is_some() {
            self.score_triggers(&mut state, id, facts);
        }
        for (kind, n) in self.scored_hits().chain(score_observer(id)) {
            let hit = self.fixed_hit(kind, n);
            state.get_or_insert_with(|| self.race()).apply(self, hit);
        }
        let mut least: Option<Strike> = None;
        for p in self.view.servers.iter().flat_map(|s| &s.root) {
            let Some((kind, amount)) = Self::first_agenda_hit(p) else {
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
            spare = spare.saturating_sub(1);
            let mut hit = self.fixed_hit(kind, amount);
            // Hold back the weakest source until we know another
            // installation can pay the sacrifice without losing its hit.
            if sacrifice && least.is_none_or(|s| hit.damage < s.damage) {
                let Some(previous) = least.replace(hit) else {
                    continue;
                };
                hit = previous;
            }
            state.get_or_insert_with(|| self.race()).apply(self, hit);
        }
        if spare > 0
            && let Some(hit) = least
        {
            state.get_or_insert_with(|| self.race()).apply(self, hit);
        }
        state.map_or(0, |s| self.view.runner.hand_size as i64 - s.grip)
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
    /// Compare persistent score effects at the same point yield.
    /// Count the first hit and the best reduction on a known follow-up,
    /// in the same credit and click units as a scoring line. Existing
    /// observers apply to either choice, so only price the new copy.
    pub(crate) fn score_setup(&self, id: PrintId) -> i64 {
        let Some((Damage::Core, amount)) = score_observer(id) else {
            return 0;
        };
        let current = self.agenda_stats(self.view.runner.hand_size);
        let mut before = current;
        for (_, n) in self.scored_hits().filter(|(kind, _)| *kind == Damage::Core) {
            before.core = before.core.saturating_add(n.min(u8::MAX.into()) as u8);
        }
        let mut after = before;
        after.core = before.core.saturating_add(amount.min(u8::MAX.into()) as u8);
        let savings = self
            .hand
            .iter()
            .chain(self.view.servers.iter().flat_map(|s| &s.root))
            .filter(|p| !p.cannot_score && p.id != Some(id))
            .filter_map(|p| {
                let rule = rules(p)?.requirement?;
                let reduction = i64::from(rule(before)) - i64::from(rule(after));
                let print = p.id?;
                let need = p
                    .advancement
                    .unwrap_or_else(|| self.estimated_requirement(print, 0));
                let needed = need - p.counters.advancement + i64::from(rule(before))
                    - i64::from(rule(current));
                Some(reduction.min(needed).max(0))
            })
            .max()
            .unwrap_or_default();
        2 * i64::from(amount) + 3 * savings
    }

    /// A possible install can be priced by print without identifying a
    /// hidden copy. Prefer the engine's effective requirement when known.
    pub(crate) fn estimated_requirement(&self, id: PrintId, discount: i64) -> i64 {
        let card = id.card();
        let text = definition(id)
            .and_then(|d| d.requirement)
            .map_or(0, |rule| {
                rule(self.agenda_stats(self.view.runner.hand_size))
            });
        let identity = self
            .view
            .corp
            .active_identity
            .and_then(definition)
            .and_then(|d| d.agenda_requirement)
            .map_or(0, |rule| rule(card));
        (i64::from(card.advancement.unwrap_or_default()) + i64::from(text) + i64::from(identity)
            - discount)
            .max(0)
    }

    /// The same printed and public restrictions apply to a held agenda
    /// and to a hypothetical fresh install from the registered list.
    pub(crate) fn blocks_same_turn_score(&self, p: &impl Visible) -> bool {
        self.view
            .corp
            .active_identity
            .and_then(definition)
            .and_then(|d| d.block_fast_score)
            .zip(printed(p))
            .is_some_and(|(block, card)| block(card))
            || rules(p).is_some_and(|d| d.modifiers.contains(&Modifier::CannotScoreOnInstallTurn))
            || self.rig().any(|c| {
                !c.suppressed
                    && rules(c).is_some_and(|r| r.modifiers.contains(&Modifier::BlockFastScore))
            })
    }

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
