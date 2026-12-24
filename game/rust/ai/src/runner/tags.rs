//! Price the next Corp turn before choosing whether to pay off a tag.
//! The visible table and the published list bound both immediate
//! punishment and the window in which a known agenda can be scored.
use super::*;

impl Seat<'_> {
    /// A revealed installed card has left the unknown pool but still
    /// threatens its own score. Hidden slots are candidates only when
    /// the Corp could still have that card, with room for an agenda.
    pub(crate) fn can_score_next_turn(&self, id: PrintId, list: &List) -> bool {
        let corp = &self.view.corp;
        let knowledge = &self.memory.knowledge;
        let unknown = knowledge.copies(Some(list), id) > 0;
        let required = self.estimated_requirement(id, 0);
        let ready =
            |advances: i64, clicks: i64| advances + (advances - corp.credits).max(0) <= clicks;
        if unknown
            && (corp.hand_size > 0 || corp.deck > 0)
            && ready(required, 2)
            && !self.blocks_same_turn_score(&id)
        {
            return true;
        }
        self.view
            .servers
            .iter()
            .filter(|s| !matches!(s.id.as_str(), "hq" | "rd" | "archives"))
            .any(|s| {
                let known =
                    |piece: &Seen| piece.print().or_else(|| knowledge.known_root(&piece.uid));
                let occupied = s
                    .root
                    .iter()
                    .filter_map(known)
                    .any(|p| matches!(p.card().kind, Kind::Asset | Kind::Agenda));
                s.root.iter().any(|p| {
                    let plausible = known(p).map_or(unknown && !occupied, |print| print == id);
                    if !plausible {
                        return false;
                    }
                    let need = p.advancement.unwrap_or_else(|| {
                        required
                            - s.root
                                .iter()
                                .filter(|p| p.rezzed)
                                .map(crate::corp::local_discount)
                                .sum::<i64>()
                    }) - p.counters.advancement;
                    ready(need, 3)
                        || s.root
                            .iter()
                            .filter_map(crate::corp::LocalPlacement::next_turn)
                            .any(|q| q.finishes(need, 3, corp.credits + self.start_income()))
                })
            })
    }

    fn tagged_score_damage(&self) -> i64 {
        let Some(list) = self.opponent else { return 0 };
        list.keys()
            .filter_map(|&id| {
                if id.card().kind != Kind::Agenda {
                    return None;
                }
                (definition(id)?.tagged_score() && self.can_score_next_turn(id, list))
                    .then(|| self.printed_hit(id, self.view.combat_facts(1)))
            })
            .max()
            .unwrap_or_default()
    }

    /// A score threat cannot be answered by drawing or preventing damage.
    /// Check both public score areas and copies reachable by the next draw.
    fn swap_threat(&self, tags: i64) -> Option<bool> {
        let v = self.view;
        if tags <= 0 || v.corp.scored.is_empty() || v.runner.scored.is_empty() {
            return None;
        }
        self.memory
            .knowledge
            .tag_finishers(self.opponent)
            .find(|&id| {
                definition(id).is_some_and(|d| d.requires_tagged() && crate::corp::swaps_scores(d))
                    && self.incoming_copies(id) > 0
                    && i64::from(id.card().cost.unwrap_or_default())
                        + i64::from(trace7_rules::printed_play_clicks(id))
                        <= v.corp.credits + self.start_income() + 3
            })?;
        self.score_exchange().map(|pair| pair.wins)
    }

    pub(crate) fn fatal_tag_swap(&self, tags: i64) -> bool {
        self.swap_threat(tags) == Some(true)
    }

    /// Do not pay for a partial clear that leaves resources exposed
    /// unless the payment itself shrinks a credible punishment.
    pub(super) fn open_tag_priority(&self, tags: i64) -> Option<i64> {
        self.opponent?;
        if self.tag_has_reply(tags) {
            return None;
        }
        if tags > 1 && self.clicks_to_clear_tags(tags, self.credits) > self.clicks {
            return Some(20);
        }
        // A resource in the grip cannot be trashed. Keep paying to
        // protect installed capital, but do not sacrifice tempo simply
        // to save a cheap utility card that costs the Corp a click and
        // credits to remove.
        let exposed = self.rig().any(|p| {
            printed(p).is_some_and(|c| {
                c.kind == Kind::Resource
                    && i64::from(c.cost.unwrap_or_default()) + p.counters.credit
                        > self.view.runner.basic_remove_tag_cost() * tags
            })
        });
        let restricted = self
            .hand
            .iter()
            .any(|p| rules(p).is_some_and(|d| d.requires_untagged()));
        (!exposed && !restricted).then_some(10)
    }

    // Some decks attack the size of R&D by spending clicks while
    // tagged. Protection and a dependable tag make the engine repeatable.
    fn tagged_mill(d: &Definition) -> bool {
        use trace7_rules::cards::ability::Requirement;
        d.abilities.iter().any(|a| {
            matches!(a.cost, Cost::Click(1))
                && !a.once
                && a.extra.is_none()
                && a.requirement == Some(Requirement::Tagged)
                && matches!(a.effects(), [Effect::TrashTopRd])
        })
    }

    fn mill_installed(&self) -> bool {
        self.rig()
            .filter(|p| !p.suppressed)
            .filter_map(rules)
            .any(Self::tagged_mill)
    }

    fn end_tag(id: PrintId) -> bool {
        use trace7_rules::cards::{Event, effects};
        id.card().kind == Kind::Resource
            && effects(id, Event::DelayedTurnEnd).any(|e| matches!(e, Effect::Tag(1..)))
    }

    pub(super) fn mill_install(&self, id: PrintId, d: &Definition) -> Option<i64> {
        if self.level != ARCHITECT || id.card().kind != Kind::Resource {
            return None;
        }
        let permanent = d.modifiers.contains(&Modifier::AlwaysTagged);
        let protect = d.modifiers.iter().any(|m| {
            matches!(
                m,
                Modifier::ProtectOtherResources | Modifier::ResourceTrashCredits(1..)
            )
        });
        let source = |p| {
            definition(p).is_some_and(|d| d.modifiers.contains(&Modifier::AlwaysTagged))
                || Self::end_tag(p)
        };
        if Self::tagged_mill(d) {
            return (self.view.runner.tagged()
                || self.rig().chain(self.hand).filter_map(|p| p.id).any(source)
                || self.own.is_some_and(|l| l.keys().copied().any(source)))
            .then_some(150);
        }
        if !permanent && !protect && !Self::end_tag(id) {
            return None;
        }
        let ready =
            self.mill_installed() || self.hand.iter().filter_map(rules).any(Self::tagged_mill);
        if !ready
            && (permanent
                || !self.own.is_some_and(|l| {
                    l.keys()
                        .copied()
                        .filter_map(definition)
                        .any(Self::tagged_mill)
                }))
        {
            return None;
        }
        Some(if protect { 140 } else { 130 })
    }

    pub(super) fn enables_mill(&self, cash: i64) -> bool {
        use trace7_rules::cards::Condition;
        self.level == ARCHITECT
            && self.view.central_runs.is_empty()
            && self.hand.iter().filter_map(|p| p.id).any(|id| {
                id.card().kind == Kind::Resource
                    && cash >= i64::from(id.card().cost.unwrap_or_default())
                    && definition(id).is_some_and(|d| {
                        Self::tagged_mill(d)
                            && self.mill_install(id, d).is_some()
                            && d.first_unmet(false, |c| !matches!(c, Condition::AnyCentral(_)))
                                .is_some()
                    })
            })
            && !self.mill_installed()
    }

    /// Both players draw, even if the Runner's draw is capped. Drawing
    /// past R&D wins now. Emptying it threatens the next mandatory draw.
    pub(crate) fn shared_draw(&self, d: &Definition) -> Option<i64> {
        let [Effect::DrawTogether(n)] = d.play else {
            return None;
        };
        if self.level != ARCHITECT {
            return None;
        }
        let n = i64::from(*n);
        let deck = self.view.corp.deck;
        let r = &self.view.runner;
        let draw = n.min(r.deck).min(r.draw_limit.map_or(n, |cap| cap as i64));
        Some(if deck < n {
            500
        } else if deck == n {
            460
        } else if self.mill_installed() && r.tagged()
            || draw >= 3 && self.hand.len() as i64 <= r.limit
        {
            // The first-action window closes with even a basic draw.
            // Three fresh cards replace the event and two basic clicks.
            153
        } else {
            0
        })
    }

    pub(super) fn mill_action(&self, a: &Offer) -> Option<i64> {
        let ability = a.direct_ability()?;
        if self.level != ARCHITECT
            || !matches!(ability.effects(), [Effect::TrashTopRd])
            || ability.cost.clicks() != Some(1)
        {
            return None;
        }
        let d = rules(a)?;
        let deck = self.view.corp.deck;
        if deck <= 0 {
            return Some(-1);
        }
        if Self::tagged_mill(d) {
            if deck <= self.clicks {
                return Some(460);
            }
            let tags = self.view.runner.tags;
            if !self.fatal_tag_swap(tags)
                && self.tag_damage_at(tags, true) <= self.hand.len() as i64
            {
                return Some(124);
            }
            return Some(0);
        }
        Some(if deck == 1 { 400 } else { 61 })
    }

    fn exposes_point(&self, tags: i64) -> bool {
        self.level == crate::ARCHITECT
            && tags > 0
            && self
                .view
                .runner
                .scored
                .iter()
                .any(|p| crate::prizes::returnable(p).is_some())
    }

    pub(crate) fn keep_tag(&self, tags: i64) -> bool {
        if self.exposes_point(tags) {
            return false;
        }

        if self.view.runner.always_tagged {
            return self.tag_damage_at(tags, true) == self.tag_damage_at(0, true);
        }
        self.mill_installed()
            && self.swap_threat(tags).is_none()
            && self.tag_damage_at(tags, true) == 0
    }

    pub(crate) fn tag_damage(&self, tags: i64) -> i64 {
        self.tag_damage_at(tags, false)
    }

    pub(crate) fn tag_damage_at(&self, tags: i64, last_chance: bool) -> i64 {
        let know = &self.memory.knowledge;
        if !self.view.runner.tagged_with(tags) {
            return 0;
        }
        let mut danger = self.tagged_score_damage();
        if !know.tag_plan(self.opponent) {
            return danger;
        }
        let cash = self.view.corp.credits;
        for id in know.tag_finishers(self.opponent) {
            let Some(d) = definition(id) else {
                continue;
            };
            if id.card().kind != Kind::Operation {
                continue;
            }
            let fee = i64::from(id.card().cost.unwrap_or(0));
            let clicks = i64::from(trace7_rules::printed_play_clicks(id));
            if fee + clicks > cash + 3 {
                continue;
            }
            let hit = self.tag_attack(id, d, tags);
            danger = danger.max(hit);
            // Price a scalable hit before a second operation spends its tags.
            // Away from the last decision require evidence of one location.
            if hit > 0
                && self.opponent.is_some()
                && self.view.corp.hand_size > 0
                && self.view.corp.deck > 0
                && d.damage_mode().is_some()
            {
                let known = |p| know.top() == Some(p) || know.known_hq().any(|id| id == p);
                let budget = cash + self.start_income() + 1 - fee;
                for spend in know.tag_finishers(self.opponent) {
                    if spend.card().kind != Kind::Operation
                        || i64::from(spend.card().cost.unwrap_or(0)) > budget
                        || !(last_chance || known(id) || known(spend))
                    {
                        continue;
                    }
                    if let Some(d) = definition(spend)
                        && d.tag_cost_damage().is_some()
                    {
                        danger = danger.max(hit + self.tag_attack(spend, d, tags));
                    }
                }
            }
        }
        danger
    }

    fn tag_has_reply(&self, tags: i64) -> bool {
        self.memory.knowledge.tag_plan(self.opponent)
            || self.tagged_score_damage() > 0
            || self.swap_threat(tags).is_some()
            || self.exposes_point(tags)
    }

    pub(super) fn event_clears_threat(&self, n: i64) -> bool {
        let tags = self.view.runner.tags;
        tags > 0 && n >= tags && self.tag_has_reply(tags)
    }

    /// If this is the last safe opportunity to clear the tags, do not
    /// spend it on a non-winning run. Price only public threats that can
    /// still be present and include the Corp's ability to bank before them.
    pub(super) fn clear_tags(&self) -> Option<usize> {
        let tags = self.view.runner.tags;
        let know = &self.memory.knowledge;
        if tags <= 0 {
            return None;
        }
        let choices = &self.view.offers;
        // A live refund can clear a tag and still leave an extra action,
        // even on the last click. With two clicks, an affordable install
        // followed by that refund can preserve both clicks.
        let refunds = |ability: &trace7_rules::cards::Ability| {
            matches!(ability.cost, Cost::ClickAndTrash(1))
                && ability.extra.is_none()
                && ability.requirement.is_none()
                && matches!(
                    ability.effects(),
                    [Effect::GainClicks(2..), Effect::RemoveTags(1..)]
                )
        };
        let ready = |a: &Offer| !a.early_answer && !a.secondary && !a.play_warning;
        if let Some(i) = choices.iter().position(|a| {
            ready(a)
                && a.kind == "ability"
                && cost(a) == 0
                && a.direct_ability().is_some_and(refunds)
        }) {
            return Some(i);
        }
        if self.clicks >= 2
            && let Some(i) = choices.iter().position(|a| {
                ready(a)
                    && a.kind == "play"
                    && a.click_cost <= 1
                    && cost(a) <= self.view.runner.basic_remove_tag_cost()
                    && printed(a).is_some_and(|c| c.kind == Kind::Resource)
                    && rules(a).is_some_and(|d| d.abilities.iter().any(refunds))
            })
        {
            return Some(i);
        }
        if self.keep_tag(tags) {
            return None;
        }
        let swap = self.swap_threat(tags);
        if !self.tag_has_reply(tags) {
            return None;
        }
        let remove = choices
            .iter()
            .position(|a| a.kind == "remove-tag" && !a.early_answer);
        let alt = choices.iter().position(|a| {
            a.kind == "ability" && !a.early_answer && a.ability_mode == Some("remove-tag")
        });
        // A modal event can clear the entire stack without first
        // earning money or spending a second click. Keep its grip card
        // if a single basic removal does the same work for no more.
        if let Some(i) = choices.iter().position(|a| {
            ready(a)
                && a.kind == "play"
                && a.click_cost <= 1
                && (tags > 1 || alt.is_none() && remove.is_none_or(|i| cost(a) < cost(&choices[i])))
                && rules(a)
                    .and_then(Definition::clear_or_draw)
                    .is_some_and(|(n, _)| self.event_clears_threat(n))
        }) {
            return Some(i);
        }
        if self.clicks == 1 && tags == 1 && (alt.is_some() || remove.is_some()) {
            return alt.or(remove);
        }
        let price = remove.map_or_else(
            || self.view.runner.basic_remove_tag_cost(),
            |i| cost(&choices[i]),
        );
        let clears = tags + (tags * price - self.credits).max(0);
        if swap == Some(true) {
            if let Some((_, action)) = self.earn(super::planning::Spend {
                credits: tags * price,
                clicks: tags,
                cards: 0,
            }) {
                return Some(action);
            }
            if clears <= self.clicks {
                return alt
                    .or(remove)
                    .or_else(|| choices.iter().position(|a| a.kind == "credit" && ready(a)));
            }
        }
        if clears < self.clicks {
            return None;
        }
        // Weak evidence justifies a last-click draw to survive a
        // possible finisher when a partial clear leaves resources exposed.
        if self.clicks == 1
            && self.hand.len() == 3
            && self.view.runner.deck > 0
            && clears > 1
            && know.tag_plan(self.opponent)
            && know.possible(self.opponent, "end_of_the_line") > 0
            && let Some(draw) = choices
                .iter()
                .position(|a| a.kind == "draw" && !a.early_answer)
        {
            return Some(draw);
        }
        let danger = self.tag_damage_at(tags, true);
        if danger <= self.hand.len() as i64 {
            return None;
        }
        if clears > self.clicks
            && tags > 1
            && let Some((_, action)) = self.earn(super::planning::Spend {
                credits: tags * price,
                clicks: tags,
                cards: 0,
            })
        {
            return Some(action);
        }
        if clears > self.clicks && self.basic_cards(self.clicks) + self.hand.len() as i64 >= danger
        {
            return choices
                .iter()
                .position(|a| a.kind == "draw" && !a.early_answer);
        }
        alt.or(remove)
            .or_else(|| choices.iter().position(|a| self.profitable_ability(a)))
            .or_else(|| {
                choices
                    .iter()
                    .position(|a| a.kind == "credit" && !a.early_answer)
            })
    }
    pub(crate) fn tag_priority(&self) -> i64 {
        let tags = self.view.runner.tags;
        if self.level == ARCHITECT && self.keep_tag(tags) {
            return -1;
        }
        if self.level == ARCHITECT
            && tags > 0
            && let Some(score) = self.open_tag_priority(tags)
        {
            return score;
        }
        if self.reserve_for_steal() {
            return if self.credits >= 7 { 40 } else { 12 };
        }
        if self.level == ARCHITECT && tags > 0 && tags <= self.clicks {
            // Reserve the last window in which every tag can be cleared.
            return if self.clicks == tags { 110 } else { 80 };
        }
        if self.level == APPRENTICE {
            30
        } else if self.level == ARCHITECT && (self.clicks == 1 || self.hand.len() < 4) {
            66
        } else {
            46
        }
    }
}

fn tagged_hit(card: &Seen) -> i64 {
    if card.suppressed || !card.rezzed {
        return 0;
    }
    rules(card)
        .into_iter()
        .flat_map(|d| d.ai)
        .find_map(|hint| match hint {
            Hint::TaggedAfterSuccess(n) => Some(i64::from(*n)),
            _ => None,
        })
        .unwrap_or_default()
}

impl Seat<'_> {
    fn after_success_damage(&self) -> i64 {
        self.after_success_tagged_hit(self.view.runner.tags)
    }

    pub(super) fn after_success_tagged_hit(&self, tags: i64) -> i64 {
        if !self.view.runner.tagged_with(tags) {
            return 0;
        }
        self.view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .map(tagged_hit)
            .sum()
    }

    /// Check the current breach only. A second trip or a draw on a
    /// later click cannot prevent damage at the end of this run.
    pub(crate) fn lethal_success(&self, site: &Server) -> bool {
        if self.projected_success().is_none() {
            return false;
        }
        let hit = self.after_success_damage();
        if hit <= self.hand.len() as i64 {
            return false;
        }
        let (Some(run), Some(budget)) =
            (&self.view.run, self.success_budget(self.hand.len() as i64))
        else {
            return false;
        };
        let mut short = hit - self.meat_shield();
        let mut funds = budget.funds;
        if short <= funds.cards {
            return false;
        }
        if run.no_access {
            return true;
        }
        if !run.no_steal && self.win_on_this_breach(site, funds) {
            return false;
        }
        for source in &site.root {
            let hit = tagged_hit(source);
            if hit > 0
                && let Some(after) = self.purchase(source, true, true, funds)
            {
                short -= hit;
                if short <= after.cards {
                    return false;
                }
                funds = after;
            }
        }
        true
    }

    pub(crate) fn prevents_retaliation(&self, source: &Seen, grip: i64) -> bool {
        self.view.runner.tagged()
            && tagged_hit(source) > 0
            && self.after_success_damage() > grip + self.meat_shield()
    }
}

impl Seat<'_> {
    pub(crate) fn lethal_score_source(&self, p: &Seen, grip: i64) -> bool {
        p.rezzed
            && Self::first_agenda_hit(p).is_some()
            && !self.flatline_blocked()
            && self.score_exposure() > grip
    }

    /// Preserve a winning run above this rule. Otherwise remove a
    /// vulnerable damage source before trying to draw through the hit.
    pub(super) fn protect_against_score(&self) -> Option<usize> {
        let damage = self.score_exposure();
        if damage <= self.hand.len() as i64 || self.flatline_blocked() {
            return None;
        }
        self.view
            .offers
            .iter()
            .position(|a| {
                if a.kind != "run" || a.secondary || a.play_warning || a.early_answer {
                    return false;
                }
                let Some(dest) = a.server.as_deref() else {
                    return false;
                };
                let site = self.server(dest);
                site.ice.is_empty()
                    && site.root.iter().any(|p| {
                        p.rezzed
                            && Self::first_agenda_hit(p).is_some()
                            && self
                                .purchase(
                                    p,
                                    true,
                                    false,
                                    access::Funding {
                                        cash: self.credits - cost(a),
                                        cards: self.hand.len() as i64,
                                        temporary: self.view.corp.bad_pub,
                                        ..Default::default()
                                    },
                                )
                                .is_some()
                    })
            })
            .or_else(|| {
                self.view
                    .offers
                    .iter()
                    .position(|a| a.kind == "draw" && !a.early_answer)
            })
    }
}
