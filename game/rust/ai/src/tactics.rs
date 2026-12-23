//! Decide only the first action in a damage line. Damage prevention,
//! changed trace funds and tag avoidance may invalidate the next step.
use super::*;
pub(crate) mod dig;
pub(crate) mod discovery;
mod draw;
pub(crate) mod response;
mod scoring;
pub(crate) mod search;
use trace7_rules::cards::{Condition, Event, ability::Cost, behavior::Damage, effects, prevention};

#[derive(Default, Clone, Copy)]
pub(super) struct Strike {
    pub damage: i64,
    pub tags: i64,
    meat: i64,
    bid: i64,
}
impl Strike {
    pub(super) fn matters(self) -> bool {
        self.damage > 0 || self.tags > 0
    }
    fn effect(&mut self, effect: Effect) {
        match effect {
            Effect::Damage(kind, n) | Effect::UnpreventableDamage(kind, n) => {
                self.damage += i64::from(n);
                if matches!(kind, Damage::Meat) {
                    self.meat += i64::from(n)
                }
            }
            Effect::Tag(n) => self.tags += i64::from(n),
            Effect::UnpreventableTag(n) => self.tags += i64::from(n),
            Effect::RemoveTags(n) => self.tags -= i64::from(n),
            _ => (),
        }
    }
}

#[derive(Clone, Copy)]
struct Race {
    /// Only these counters can be spent. Re-evaluate modifiers after each hit.
    physical_tags: i64,
    grip: i64,
    clicks: i64,
    funds: i64,
    shield: i64,
    used: [Option<usize>; 3],
}
impl Race {
    fn apply(&mut self, hit: Strike) {
        let blocked = self.shield.min(hit.meat);
        self.shield -= blocked;
        self.grip -= hit.damage - blocked;
        self.physical_tags += hit.tags;
        self.funds -= hit.bid;
    }
}

impl Seat<'_> {
    // A future operation may gain or lose its tag requirement between steps.
    // Only the live menu can vouch for unrelated play restrictions.
    fn conditions(&self, d: &Definition, physical: i64, offered: bool) -> bool {
        let r = &self.view.runner;
        d.requires.iter().chain(d.pay_requires).all(|c| match *c {
            Condition::MinimumTags(n, _) => r.effective_tags_with(physical) >= i64::from(n),
            Condition::RunnerTagged => r.tagged_with(physical),
            Condition::RunnerUntagged => !r.tagged_with(physical),
            Condition::RemovableTag => physical > 0,
            _ => offered,
        })
    }

    /// Both seats evaluate a possible follow-up on the same projected
    /// counters. Non-tag attacks are irrelevant to spending on tag pressure.
    pub(crate) fn tag_attack(&self, id: PrintId, d: &Definition, physical: i64) -> i64 {
        let depends_on_tags = d.requires.iter().chain(d.pay_requires).any(|r| {
            matches!(
                r,
                Condition::RunnerTagged | Condition::MinimumTags(..) | Condition::RemovableTag
            )
        }) || d.ai.iter().any(|h| {
            matches!(
                h,
                Hint::TaggedDamage { .. } | Hint::DamagePerTag { .. } | Hint::MeatPerTag(_)
            )
        });
        if !depends_on_tags {
            return 0;
        }
        let card = Seen {
            id: Some(id),
            ..Default::default()
        };
        self.strike(&card, d, physical).damage
    }

    pub(super) fn meat_shield(&self) -> i64 {
        self.rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| {
                let rule = rules(p)?.prevention?;
                let offer = rule(prevention::Facts {
                    kind: Damage::Meat,
                    first: !p.used.first().copied().unwrap_or(false),
                    // An automatic prevention can cover a scaled hit well above 255.
                    remaining: u32::MAX as usize,
                    power: p.counters.power as i16,
                    funds: 0,
                    copies: 1,
                    access: false,
                    during_run: false,
                })?;
                use prevention::Cost::*;
                match offer.cost {
                    Free | Trash | Power | PayToKeep(_) => {
                        Some(offer.limit.min(u32::MAX as usize) as i64)
                    }
                    _ => None,
                }
            })
            .sum()
    }

    pub(super) fn flatline_blocked(&self) -> bool {
        self.view.corp.face > 0
            && self
                .view
                .corp
                .active_identity
                .and_then(definition)
                .is_some_and(|d| d.modifiers.contains(&Modifier::PreventFlatlineOnReverse))
    }

    fn shot(&self, card: &impl Visible, d: &Definition, physical: i64) -> Strike {
        let mut hit = Strike::default();
        let Some(id) = card.print() else { return hit };
        let r = &self.view.runner;
        for e in d.play.iter().copied().chain(effects(id, Event::Played)) {
            hit.effect(e)
        }
        if let Some(trace) = d.trace {
            hit.bid = (1 + r.link + r.credits - i64::from(trace.base)).max(0);
            for &e in trace.success {
                hit.effect(e)
            }
        }
        let count = r.effective_tags_with(physical);
        for hint in d.ai {
            match *hint {
                Hint::TaggedDamage { damage, spend }
                    if r.tagged_with(physical) && physical >= i64::from(spend) =>
                {
                    hit.damage += i64::from(damage);
                    hit.meat += i64::from(damage);
                    hit.tags -= i64::from(spend);
                }
                Hint::TagUnlessPay(n) if i64::from(n) > r.credits => hit.tags += 1,
                Hint::MeatPerTag(n) => {
                    hit.damage += count * i64::from(n);
                    hit.meat += count * i64::from(n);
                }
                Hint::DamagePerTag { cap, .. } => hit.damage += count.min(i64::from(cap)),
                Hint::DamagePerPointScored
                    if card.damage_play() || self.view.corp.scored_this_turn > 0 =>
                {
                    hit.damage += self.view.corp.scored_this_turn
                }
                Hint::TraceDamagePerStolenPoint => {
                    hit.damage += r.stolen_last_turn;
                    hit.meat += r.stolen_last_turn;
                }
                _ => (),
            }
        }
        if hit.meat > 0 {
            let extra = self.meat_bonus();
            hit.meat += extra;
            hit.damage += extra;
        }
        hit
    }

    fn meat_bonus(&self) -> i64 {
        self.view
            .corp
            .scored
            .iter()
            .filter(|p| !p.suppressed)
            .filter_map(rules)
            .flat_map(|d| d.modifiers)
            .map(|m| {
                if let Modifier::MeatDamageBonus(n) = m {
                    i64::from(*n)
                } else {
                    0
                }
            })
            .sum()
    }

    pub(super) fn strike(&self, card: &impl Visible, d: &Definition, physical: i64) -> Strike {
        if !self.conditions(d, physical, true) {
            return Strike::default();
        }
        let mut hit = self.shot(card, d, physical);
        if hit.bid > self.credits || self.flatline_blocked() {
            return Strike::default();
        }
        if hit.meat > 0 {
            hit.damage -= self.meat_shield().min(hit.meat)
        }
        hit
    }

    /// A scored agenda may forfeit itself to give a tag. Evaluate
    /// the resulting damage line after the forfeiture, when operations
    /// cannot yet be in the current decision menu.
    pub(super) fn lethal_after_tag(&self) -> bool {
        let mut state = self.race();
        state.physical_tags += 1;
        !self.flatline_blocked() && self.hits(state, 1, false).is_some()
    }

    /// Follow a legal enabling action through the same sequence of
    /// distinct, payable attacks as an already tagged Runner.
    pub(super) fn lethal_after_replay(&self, replay: &Offer, tags: i64) -> bool {
        let mut race = self.race();
        race.physical_tags += tags;
        race.funds -= cost(replay);
        race.clicks -= replay.click_cost.max(1);
        !self.flatline_blocked() && self.hits(race, 1, false).is_some()
    }

    /// During upkeep the action menu does not exist yet. Price the
    /// visible operation sequence with printed costs and the basic
    /// credits the Corp can still click for.
    pub(super) fn funded_from_hand(&self) -> bool {
        let state = self.race();
        self.view.runner.tagged()
            && !self.flatline_blocked()
            && self.hits(state, 1, false).is_some()
    }

    pub(super) fn lethal_on_current_tags(&self) -> bool {
        let state = self.race();
        self.view.runner.tagged()
            && !self.flatline_blocked()
            && (self.hits(state, 1, false).is_some() || self.hits(state, 0, true).is_some())
    }

    pub(super) fn lethal_score(&self, p: &impl Visible) -> bool {
        self.lethal_score_after(p, self.credits)
    }

    /// Untapped, already-legal tag counters. One card can fund repeated
    /// activations only when each copy has the counters it spends.
    pub(super) fn stored_tags(&self) -> impl Iterator<Item = (usize, i64, i64)> + '_ {
        self.view.offers.iter().enumerate().filter_map(|(i, a)| {
            if a.kind != "ability"
                || a.click_cost > 0
                || cost(a) > 0
                || a.play_warning
                || a.secondary
            {
                return None;
            }
            let card = self
                .view
                .servers
                .iter()
                .flat_map(|s| s.ice.iter().chain(&s.root))
                .find(|p| Some(&p.uid) == a.card.as_ref() && p.rezzed && !p.suppressed)?;
            rules(card)?.abilities.iter().find_map(|ability| {
                let Cost::Power(price) = ability.cost else {
                    return None;
                };
                let [Effect::Tag(n)] = ability.effects() else {
                    return None;
                };
                if ability.mode.and_then(|m| m.id) != a.ability_mode {
                    return None;
                }
                let uses = card.counters.power / i64::from(price.max(1));
                (uses > 0).then_some((i, if ability.once { 1 } else { uses }, i64::from(*n)))
            })
        })
    }

    fn race(&self) -> Race {
        Race {
            physical_tags: self.view.runner.tags,
            grip: self.view.runner.hand_size as i64,
            clicks: self.clicks,
            funds: self.credits,
            shield: self.meat_shield(),
            used: [None; 3],
        }
    }

    fn hits(&self, state: Race, depth: usize, fund: bool) -> Option<usize> {
        if state.clicks <= 0 || depth >= if self.level == ARCHITECT { 3 } else { 2 } {
            return None;
        }
        for (i, p) in self.hand.iter().enumerate() {
            let Some(face) = printed(p).filter(|f| f.kind == Kind::Operation) else {
                continue;
            };
            if state.used.contains(&Some(i)) {
                continue;
            }
            let Some(def) = rules(p) else { continue };
            let live = self.view.offers.iter().position(|a| {
                a.kind == "play"
                    && !a.secondary
                    && !a.play_warning
                    && a.card.as_deref() == Some(&p.uid)
            });
            let action = live.map(|index| &self.view.offers[index]);
            if !self.conditions(def, state.physical_tags, action.is_some()) {
                continue;
            }
            let clicks = action.map_or_else(
                || {
                    if face.has_subtype("double") {
                        2
                    } else if face.has_subtype("triple") {
                        3
                    } else {
                        1
                    }
                },
                |a| a.click_cost.max(1),
            );
            let price = action.map_or_else(|| i64::from(face.cost.unwrap_or(0)), cost);
            if state.clicks < clicks || depth == 0 && !fund && live.is_none() {
                continue;
            }
            let hit = self.shot(p, def, state.physical_tags);
            if !hit.matters() {
                continue;
            }
            let mut next = state;
            next.used[depth] = Some(i);
            next.clicks -= clicks;
            next.funds -= price;
            next.apply(hit);
            if next.physical_tags < 0 || next.funds + if fund { next.clicks } else { 0 } < 0 {
                continue;
            }
            let lethal = if next.grip < 0 {
                !fund || next.funds < 0
            } else {
                !face.has_subtype("terminal") && self.hits(next, depth + 1, fund).is_some()
            };
            if lethal {
                return Some(i);
            }
        }
        None
    }

    fn draw_for_known_hit(&self) -> Option<usize> {
        let id = self.memory.knowledge.top()?;
        let face = id.card();
        let d = definition(id)?;
        if face.kind != Kind::Operation || !self.conditions(d, self.view.runner.tags, false) {
            return None;
        }
        let piece = Seen {
            id: Some(id),
            ..Default::default()
        };
        let mut race = self.race();
        let play = if face.has_subtype("triple") {
            3
        } else if face.has_subtype("double") {
            2
        } else {
            1
        };
        let credits = (i64::from(face.cost.unwrap_or_default()) - self.credits).max(0);
        if self.clicks < 1 + play + credits {
            return None;
        }
        race.apply(self.shot(&piece, d, race.physical_tags));
        if race.grip >= 0 {
            return None;
        }
        self.view
            .offers
            .iter()
            .position(|a| a.kind == "draw" && !a.early_answer)
    }

    pub(super) fn damage_plan(&self) -> Option<usize> {
        if self.clicks <= 0 || self.flatline_blocked() {
            return None;
        }
        if let Some(i) = self.lethal_response() {
            return Some(i);
        }
        // If an immediately lethal sequence needs funding, take only
        // its shortfall before paying for the first attack.
        if self.level == ARCHITECT
            && self.clicks >= 2
            && self.hits(self.race(), 0, false).is_none()
            && self.hits(self.race(), 0, true).is_some()
            && self.hand.iter().any(|p| {
                rules(p).is_some_and(|d| {
                    d.ai.iter()
                        .any(|h| matches!(h, Hint::TaggedDamage { .. } | Hint::DamagePerTag { .. }))
                })
            })
            && let Some(i) = self.view.offers.iter().position(|a| a.kind == "credit")
        {
            return Some(i);
        }
        if let Some(win) = self.damage_discovery() {
            return Some(win.first);
        }
        if let Some(draw) = self.damage_draw() {
            return Some(draw);
        }
        if self.level == ARCHITECT
            && self.hits(self.race(), 0, false).is_none()
            && let Some(draw) = self.draw_for_known_hit()
        {
            return Some(draw);
        }
        if !self
            .hand
            .iter()
            .any(|p| printed(p).is_some_and(|f| f.kind == Kind::Operation))
        {
            return None;
        }
        let mut state = self.race();
        if let Some(index) = self.hits(state, 0, false) {
            let uid = &self.hand[index].uid;
            return self.view.offers.iter().position(|a| {
                a.kind == "play" && a.card.as_ref() == Some(uid) && !a.secondary && !a.play_warning
            });
        }
        if self.level != ARCHITECT {
            return None;
        }
        if self.clicks >= 2 && self.hits(state, 0, true).is_some() {
            return self.view.offers.iter().position(|a| a.kind == "credit");
        }
        let mut tags = self.stored_tags();
        let (first, uses, n) = tags.next()?;
        state.physical_tags += uses * n + tags.map(|(_, uses, n)| uses * n).sum::<i64>();
        // The next menu can contain operations requiring the new tags.
        self.hits(state, 1, false).map(|_| first)
    }

    pub(super) fn damage_mode(&self) -> Option<usize> {
        let p = self.view.focus.as_ref()?;
        let d = rules(p)?;
        let mode = d.ai.iter().find_map(|h| match *h {
            Hint::DamagePerTag { mode, .. } => Some(mode),
            _ => None,
        })?;
        if self.flatline_blocked() {
            return None;
        }
        let mut race = self.race();
        race.apply(self.shot(p, d, race.physical_tags));
        if race.grip < 0 || self.hits(race, 1, false).is_some() || self.spends_last_turns(1) {
            self.view
                .offers
                .iter()
                .position(|a| a.mode.as_deref() == Some(mode))
        } else {
            None
        }
    }
}
