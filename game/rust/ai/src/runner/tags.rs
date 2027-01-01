//! Price the next Corp turn before choosing whether to pay off a tag.
//! The visible table and the published list bound both immediate
//! punishment and the window in which a known agenda can be scored.
use super::*;

/// Only direct payments with unconditional effects. Use the menu's
/// quoted price and preserve which physical source is spent.
pub(super) struct Relief {
    pub tags: i64,
    pub cards: i64,
    pub cash: i64,
    pub spent: bool,
    pub power: i64,
}

pub(super) fn relief(a: &Offer) -> Option<Relief> {
    change(a).filter(|q| q.tags > 0)
}

/// Signed tag removal. The larger payment can take a tag instead.
pub(super) fn change(a: &Offer) -> Option<Relief> {
    use trace7_rules::cards::Response;
    if a.kind != OfferKind::Ability || a.early_answer || a.secondary || a.play_warning {
        return None;
    }
    let b = a.direct_ability()?;
    if b.extra.is_some() {
        return None;
    }
    let (spent, power) = match b.cost {
        Cost::ClickAndPay(_) => (false, 0),
        Cost::ClickAndTrash(1) => (true, 0),
        Cost::Power(n) => (true, i64::from(n)),
        _ => return None,
    };
    let mut quote = Relief {
        tags: 0,
        cards: 0,
        cash: -cost(a),
        spent,
        power,
    };
    for effect in b.effects() {
        match *effect {
            Effect::RemoveTags(n) => quote.tags += i64::from(n),
            Effect::Tag(n) => quote.tags -= i64::from(n),
            Effect::UnpreventableTag(n) => quote.tags -= i64::from(n),
            Effect::Runner(RunnerEffect::Response(Response::RemoveTags(n))) => {
                quote.tags += i64::from(n);
            }
            Effect::Gain(n) => quote.cash += i64::from(n),
            Effect::Draw(n) => quote.cards += i64::from(n),
            _ => return None,
        }
    }
    (quote.tags != 0).then_some(quote)
}

/// One unconditional expendable click source. The printed gain still
/// requires a live click to activate and can include a tag removal.
pub(super) fn click_refund(a: &trace7_rules::cards::Ability) -> Option<(i64, i64)> {
    if a.cost != Cost::ClickAndTrash(1) || a.extra.is_some() || a.requirement.is_some() {
        return None;
    }
    let (gain, clear) = match a.effects() {
        [Effect::GainClicks(n)] => (*n, 0),
        [Effect::GainClicks(n), Effect::RemoveTags(m)] => (*n, *m),
        _ => return None,
    };
    (gain >= 2).then_some((i64::from(gain), i64::from(clear)))
}

impl Seat<'_> {
    /// Spend a compound clear exactly once, then pay the ordinary
    /// price. A limited ability on today's menu need not recur.
    fn compound_clear(&self, tags: i64) -> Option<(usize, i64)> {
        let price = self.view.runner.basic_remove_tag_cost();
        self.view
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                let q = relief(a)?;
                if q.cash < -price || cost(a) > self.credits {
                    return None;
                }
                let need = action_clicks(a)
                    + self.clicks_before_tag_reply((tags - q.tags).max(0), self.credits + q.cash);
                Some((i, need, q.cash, q.cards))
            })
            .min_by_key(|&(_, clicks, cash, cards)| (clicks, -cash, -cards))
            .map(|(i, clicks, _, _)| (i, clicks))
    }

    pub(super) fn refunded_clear(&self) -> Option<usize> {
        self.view
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| self.refunds_clear(a))
            .min_by_key(|(_, a)| a.kind != OfferKind::Ability)
            .map(|(i, _)| i)
    }

    fn refunds_clear(&self, a: &Offer) -> bool {
        if self.view.runner.tags == 0 || a.early_answer || a.secondary || a.play_warning {
            return false;
        }
        let refunds =
            |b: &trace7_rules::cards::Ability| click_refund(b).is_some_and(|(_, clear)| clear > 0);
        match a.kind {
            OfferKind::Ability => cost(a) == 0 && a.direct_ability().is_some_and(refunds),
            OfferKind::Play => {
                self.clicks >= 2
                    && a.click_cost <= 1
                    && cost(a) <= self.view.runner.basic_remove_tag_cost()
                    && printed(a).is_some_and(|c| c.kind == Kind::Resource)
                    && rules(a).is_some_and(|d| d.abilities.iter().any(refunds))
            }
            _ => false,
        }
    }

    /// A revealed installed card has left the unknown pool but still
    /// threatens its own score. Hidden slots are candidates only when
    /// the Corp could still have that card, with room for an agenda.
    pub(crate) fn can_score_next_turn(&self, id: PrintId, list: &List) -> bool {
        let corp = &self.view.corp;
        let knowledge = &self.memory.knowledge;
        let unknown = knowledge.copies(Some(list), id) > 0;
        let required = self.estimated_requirement(id, 0);
        let ready = |from: i64, need: i64, clicks: i64| {
            let spare = clicks - need;
            spare >= 0
                && crate::corp::advances_fit(
                    id,
                    self.first_advance_income(),
                    corp.credits + spare,
                    from,
                    need,
                )
        };
        if unknown
            && (corp.hand_size > 0 || corp.deck > 0)
            && ready(0, required, 2)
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
                    .root_slots()
                    .iter()
                    .filter_map(known)
                    .any(|p| matches!(p.card().kind, Kind::Asset | Kind::Agenda));
                s.root_contents().any(|p| {
                    let plausible = known(p).map_or_else(
                        || {
                            unknown
                                && self
                                    .view
                                    .hosted_installation(p)
                                    .map_or(!occupied, |slot| slot.permits(id))
                        },
                        |print| print == id,
                    );
                    if !plausible {
                        return false;
                    }
                    let need = p.advancement.unwrap_or_else(|| {
                        required
                            - s.root_contents()
                                .filter(|p| p.rezzed)
                                .map(crate::corp::local_discount)
                                .sum::<i64>()
                    }) - p.counters.advancement;
                    ready(p.counters.advancement, need, 3)
                        || s.root_contents()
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
        if self.tags_at_corp_action(tags) == 0
            || v.corp.scored.is_empty()
            || v.runner.scored.is_empty()
        {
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

    /// Quoted even while untagged, using the same identity face and
    /// hardware modifiers as the Corp's basic action.
    pub(super) fn forecast_trash_fee(&self) -> i64 {
        self.view.runner.trash_resource_price.unwrap_or(2)
    }

    /// Do not pay for a partial clear that leaves resources exposed
    /// unless the payment itself shrinks a credible punishment.
    pub(super) fn open_tag_priority(&self, tags: i64) -> Option<i64> {
        self.opponent?;
        if tags > 0 && self.tags_at_corp_action(tags) == 0 {
            return Some(10);
        }
        if tags > 1
            && self.clicks_before_tag_reply(tags, self.credits) > self.clicks
            && self
                .compound_clear(tags)
                .is_none_or(|(_, need)| need > self.clicks)
            && !self.partial_clear_helps(tags)
        {
            return Some(20);
        }
        if self.tag_has_reply(tags) {
            return None;
        }
        (!self.tags_cost_capital(tags)).then_some(10)
    }

    /// The last basic clear is a deadline only if it changes a payable
    /// reply. Include clicks needed to bank the fee, and look past the
    /// first payment when several removals cross a damage threshold.
    fn partial_clear_helps(&self, tags: i64) -> bool {
        let price = self.view.runner.basic_remove_tag_cost();
        let affordable = self.clicks.min((self.clicks + self.credits) / (price + 1));
        let left = tags - affordable;
        let cash = self.view.corp.credits;
        if left <= 0
            || self.tag_reply(left, true, Some(cash)) < self.tag_reply(tags, true, Some(cash))
        {
            return true;
        }
        // An opponent short of the fee this turn can bank for the next.
        // Begin working down to a nonzero safe threshold if neglecting
        // it would leave more than a turn of removals to fund.
        let next = self.clicks + 4;
        let later = (tags - next.min((next + self.credits) / (price + 1))).max(1);
        if later < tags
            && self.clicks_to_clear_tags(tags - later, self.credits) > 4
            && self.tag_reply(later, true, Some(cash + 3))
                < self.tag_reply(tags, true, Some(cash + 3))
        {
            return true;
        }
        // Preserve the bidding window for tag-funded scoring. A binary
        // resource trash or exchange remains available at any positive count.
        self.memory
            .knowledge
            .tag_finishers(self.opponent)
            .any(|id| {
                definition(id).is_some_and(|d| {
                    d.tag_placement().is_some()
                        || (!self.view.runner.scored.is_empty() && d.agenda_recovery().is_some())
                }) && self.incoming_copies(id) > 0
            })
    }

    pub(crate) fn tags_cost_capital(&self, tags: i64) -> bool {
        // A resource in the grip cannot be trashed. Keep paying to
        // protect installed capital, but do not sacrifice tempo simply
        // to save a cheap utility card that costs the Corp a click and
        // credits to remove.
        let fee = self.forecast_trash_fee();
        let exposed = self.rig().any(|p| {
            if let Some(net) = self.resource_denial(p, fee) {
                return net > 0;
            }
            if !p.suppressed
                && printed(p).is_some_and(|c| c.kind == Kind::Resource)
                && rules(p).is_some_and(|d| {
                    matches!(
                        d.alternative_breach,
                        Some(trace7_rules::cards::AlternativeBreach::GainFirstChosen(1..))
                    )
                })
            {
                // A cheap installation can fund a run every turn.
                // Losing it also forfeits the subsequent assignments.
                return true;
            }
            printed(p).is_some_and(|c| {
                c.kind == Kind::Resource
                    && i64::from(c.cost.unwrap_or_default()) + p.counters.credit
                        > self.view.runner.basic_remove_tag_cost() * tags
            })
        });
        let restricted = !self.corp()
            && self
                .hand
                .iter()
                .any(|p| rules(p).is_some_and(|d| d.requires_untagged()));
        exposed || restricted
    }

    fn exposes_point(&self, tags: i64) -> bool {
        self.level == crate::ARCHITECT
            && tags > 0
            && self.view.runner.scored.iter().any(|p| {
                matches!(
                    crate::prizes::returnable(p),
                    Some((_, trace7_rules::cards::Cost::ClickRemoveTag))
                )
            })
    }

    pub(crate) fn keep_tag(&self, tags: i64) -> bool {
        if self.exposes_point(tags) {
            return false;
        }

        if self.view.runner.always_tagged {
            return self.tag_damage_at(tags, true) == self.tag_damage_at(0, true);
        }
        (self.mill_installed() || self.view.runner.tagged() && self.mill_this_turn())
            && self.swap_threat(tags).is_none()
            && self.tag_damage_at(tags, true) == 0
    }

    pub(crate) fn tag_damage(&self, tags: i64) -> i64 {
        self.tag_damage_at(tags, false)
    }

    pub(crate) fn tag_damage_at(&self, tags: i64, last_chance: bool) -> i64 {
        self.tag_reply(tags, last_chance, None)
    }

    /// For a committed line use the remaining Corp wallet and only
    /// operations that can reach HQ on the mandatory draw. General
    /// threat estimates can look further ahead.
    pub(super) fn tag_reply(&self, tags: i64, last_chance: bool, after: Option<i64>) -> i64 {
        self.project_tag_damage(tags, last_chance, after, false)
    }

    fn project_tag_damage(
        &self,
        tags: i64,
        last_chance: bool,
        after: Option<i64>,
        precaution: bool,
    ) -> i64 {
        let tags = self.tags_at_corp_action(tags);
        let know = &self.memory.knowledge;
        if !self.view.runner.tagged_with(tags) {
            return 0;
        }
        let mut danger = self.tagged_score_damage();
        if !know.tag_plan(self.opponent) {
            return danger;
        }
        let cash = after.unwrap_or(self.view.corp.credits);
        for id in know.tag_candidates(self.opponent, precaution) {
            let Some(d) = definition(id) else {
                continue;
            };
            if id.card().kind != Kind::Operation || after.is_some() && self.incoming_copies(id) == 0
            {
                continue;
            }
            let fee = i64::from(id.card().cost.unwrap_or(0));
            let clicks = i64::from(trace7_rules::printed_play_clicks(id));
            if fee + clicks > cash + 3 + after.map_or(0, |_| self.start_income()) {
                continue;
            }
            let hit = self.tag_attack(id, d, tags);
            danger = danger.max(hit);
            // A second operation can consume another physical tag.
            // Price it at a deadline or with evidence of one location.
            // A hidden hand slot, payment or shield cannot be used twice.
            if (d.damage_mode().is_some() || d.tag_cost_damage().is_some())
                && self.opponent.is_some()
                && self.view.corp.hand_size > 0
                && self.view.corp.deck > 0
                && self.incoming_copies(id) > 0
            {
                let known = |p| know.top() == Some(p) || know.known_hq().any(|id| id == p);
                for spend in know.tag_finishers(self.opponent) {
                    if !(last_chance || known(id) || known(spend))
                        || !definition(spend).is_some_and(|op| op.tag_cost_damage().is_some())
                        || self.incoming_copies(spend) <= i64::from(spend == id)
                    {
                        continue;
                    }
                    let other = know
                        .known_hq()
                        .chain(know.top())
                        .filter(|&p| p != id && p != spend)
                        .count();
                    if other < self.view.corp.hand_size
                        && let Some(hit) =
                            self.projected_attacks(tags, cash + self.start_income(), [id, spend])
                    {
                        danger = danger.max(hit);
                    }
                }
            }
        }
        danger
    }

    pub(super) fn tag_has_reply(&self, tags: i64) -> bool {
        self.memory.knowledge.tag_plan(self.opponent)
            || self.tagged_score_damage() > 0
            || self.swap_threat(tags).is_some()
            || self.exposes_point(tags)
    }

    pub(super) fn event_clears_threat(&self, n: i64) -> bool {
        let tags = self.view.runner.tags;
        let need = self.tags_at_corp_action(tags);
        need > 0 && n >= need && self.tag_has_reply(tags)
    }

    /// If this is the last safe opportunity to clear the tags, do not
    /// spend it on a non-winning run. Price only public threats that can
    /// still be present and include the Corp's ability to bank before them.
    pub(super) fn clear_tags(&self) -> Option<usize> {
        let tags = self.view.runner.tags;
        let need = self.tags_at_corp_action(tags);
        if need == 0 {
            return None;
        }
        let choices = &self.view.offers;
        // A live refund can clear a tag and still leave an extra action,
        // even on the last click. With two clicks, an affordable install
        // followed by that refund can preserve both clicks.
        let ready = |a: &Offer| !a.early_answer && !a.secondary && !a.play_warning;
        if let Some(i) = self.refunded_clear() {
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
            .position(|a| a.kind == OfferKind::RemoveTag && !a.early_answer);
        let compound = self.compound_clear(tags);
        let alt = compound.map(|(i, _)| i).or_else(|| {
            choices.iter().position(|a| {
                a.kind == OfferKind::Ability && ready(a) && a.ability_mode == Some("remove-tag")
            })
        });
        // A modal event can clear the entire stack without first
        // earning money or spending a second click. Keep its grip card
        // if a single basic removal does the same work for no more.
        if let Some(i) = choices.iter().position(|a| {
            ready(a)
                && a.kind == OfferKind::Play
                && a.click_cost <= 1
                && (need > 1 || alt.is_none() && remove.is_none_or(|i| cost(a) < cost(&choices[i])))
                && rules(a)
                    .and_then(Definition::clear_or_draw)
                    .is_some_and(|(n, _)| self.event_clears_threat(n))
        }) {
            return Some(i);
        }
        if self.clicks == 1 && need == 1 && (alt.is_some() || remove.is_some()) {
            return alt.or(remove);
        }
        let price = remove.map_or_else(
            || self.view.runner.basic_remove_tag_cost(),
            |i| cost(&choices[i]),
        );
        let clears = compound.map_or(need + (need * price - self.credits).max(0), |(_, need)| {
            need
        });
        if swap == Some(true) {
            if let Some((_, action)) = self.earn(super::planning::Spend {
                credits: need * price,
                clicks: need,
                cards: 0,
            }) {
                return Some(action);
            }
            if clears <= self.clicks {
                return alt.or(remove).or_else(|| {
                    choices
                        .iter()
                        .position(|a| a.kind == OfferKind::Credit && ready(a))
                });
            }
        }
        if clears < self.clicks {
            return None;
        }
        // On a demonstrated tag plan with an unknown list, one draw
        // against a possible splash can be worthwhile. Keep that weaker
        // evidence out of committed route and economy forecasts.
        let grip = self.hand.len() as i64;
        if self.clicks == 1
            && clears > 1
            && (grip + 1..=self.grip_after_draws(grip, 1))
                .contains(&self.project_tag_damage(tags, true, None, true))
            && !self.partial_clear_helps(tags)
            && let Some(draw) = choices
                .iter()
                .position(|a| a.kind == OfferKind::Draw && !a.early_answer)
        {
            return Some(draw);
        }
        let danger = self.tag_damage_at(tags, true);
        if danger <= self.hand.len() as i64 {
            return None;
        }
        // A partial clear can deny an entire hit, even with no time
        // to remove the rest. Compare the surviving grip after discard.
        if self.clicks == 1
            && need > 1
            && remove.is_some()
            && self.tag_damage_at(tags - 1, true) <= grip.min(self.view.runner.limit)
        {
            return remove;
        }
        if clears > self.clicks
            && tags > 1
            && let Some((_, action)) = self.earn(super::planning::Spend {
                credits: need * price,
                clicks: need,
                cards: 0,
            })
        {
            return Some(action);
        }
        if clears > self.clicks && self.basic_cards(self.clicks) + self.hand.len() as i64 >= danger
        {
            return choices
                .iter()
                .position(|a| a.kind == OfferKind::Draw && !a.early_answer);
        }
        if self.opponent.is_some() && clears > self.clicks && !self.partial_clear_helps(tags) {
            return None;
        }
        alt.or(remove)
            .or_else(|| choices.iter().position(|a| self.profitable_ability(a)))
            .or_else(|| {
                choices
                    .iter()
                    .position(|a| a.kind == OfferKind::Credit && !a.early_answer)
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
        let tags = self.tags_at_corp_action(tags);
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
            .flat_map(Server::root_contents)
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
        for source in site.root_contents() {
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
                if a.kind != OfferKind::Run || a.secondary || a.play_warning || a.early_answer {
                    return false;
                }
                let Some(dest) = a.server.as_deref() else {
                    return false;
                };
                let site = self.server(dest);
                let Some(funds) = self.open_arrival(site, a) else {
                    return false;
                };
                site.root_contents().any(|p| {
                    p.rezzed
                        && Self::first_agenda_hit(p).is_some()
                        && self
                            .purchase(p, true, false, funds)
                            .is_some_and(|after| self.safe_removal(site, a, p, funds, after))
                })
            })
            .or_else(|| {
                self.view
                    .offers
                    .iter()
                    .position(|a| a.kind == OfferKind::Draw && !a.early_answer)
            })
    }
}
