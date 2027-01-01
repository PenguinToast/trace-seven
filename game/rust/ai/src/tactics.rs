//! Decide only the first action in a damage line. Damage prevention,
//! changed trace funds and tag avoidance may invalidate the next step.
use super::*;
use trace7_rules::cards::combat::{Facts, Impact};
pub(crate) mod dig;
pub(crate) mod discovery;
mod draw;
pub(crate) mod response;
mod scoring;
pub(crate) mod search;
use trace7_rules::cards::{Event, ability::Cost, behavior::Damage, effects, prevention};

/// One operation or prepared ability. The Corp attaches the actual first
/// click. The Runner only forecasts observable sources and a sampled reply.
#[derive(Clone, Copy)]
pub(crate) struct Attack<T = usize> {
    pub first: T,
    pub clicks: i64,
    pub price: i64,
    pub damage: i64,
}

impl Seat<'_> {
    /// All prices in this line are costs, so any necessary basic wages
    /// can come first. Charge prevention once against the complete line.
    /// Select subsets of distinct sources, bounded by the remaining clicks.
    pub(crate) fn finish_net<T: Copy>(
        &self,
        hits: &[Attack<T>],
        grip: i64,
        clicks: i64,
        bank: i64,
        wage: Option<T>,
        damage: i64,
    ) -> Option<T> {
        if clicks < 0 || bank + if wage.is_some() { clicks } else { 0 } < 0 {
            return None;
        }
        for (i, h) in hits.iter().enumerate() {
            let time = clicks - h.clicks;
            let cash = bank - h.price;
            if time < 0 || cash + if wage.is_some() { time } else { 0 } < 0 {
                continue;
            }
            let total = damage + h.damage;
            if total > grip && total - self.net_guard(total) > grip
                || time > 0
                    && self
                        .finish_net(&hits[i + 1..], grip, time, cash, wage, total)
                        .is_some()
            {
                return if cash < 0 { wage } else { Some(h.first) };
            }
        }
        None
    }
}

/// A single-use net hit. Both sides count the same number
/// of remaining advances and activation clicks before the damage.
pub(crate) struct Charged {
    pub advances: i64,
    pub clicks: i64,
    pub damage: i64,
}

impl Charged {
    pub(crate) fn hit(a: &trace7_rules::cards::Ability, counters: i64) -> Option<Self> {
        use trace7_rules::cards::ability::Requirement;
        let (
            Cost::ClickAndTrash(clicks),
            Some(Requirement::Advancement(n)),
            [Effect::Damage(Damage::Net, amount)],
        ) = (a.cost, a.requirement, a.effects())
        else {
            return None;
        };
        let advances = (i64::from(n) - counters).max(0);
        a.extra.is_none().then_some(Self {
            advances,
            clicks: advances + i64::from(clicks),
            damage: i64::from(*amount),
        })
    }
}

#[derive(Default, Clone, Copy)]
pub(super) struct Strike {
    pub damage: i64,
    pub tags: i64,
    meat: i64,
    net: i64,
    bid: i64,
    recurring: i64,
}
impl Strike {
    pub(super) fn matters(self) -> bool {
        self.damage > 0 || self.tags > 0
    }
    fn effect(&mut self, d: &Definition, effect: Effect, facts: Facts) {
        match d.impact(effect, facts) {
            Some(Impact::Damage(kind, n)) => {
                self.damage += n as i64;
                if matches!(kind, Damage::Meat) {
                    self.meat += n as i64;
                }
                if kind == Damage::Net && !matches!(effect, Effect::UnpreventableDamage(..)) {
                    self.net += n as i64;
                }
            }
            Some(Impact::Tags(n) | Impact::ScoreTurnTags(n)) => self.tags += i64::from(n),
            Some(Impact::AddToScore(..)) => {}
            None => {
                if let Effect::RemoveTags(n) = effect {
                    self.tags -= i64::from(n);
                }
            }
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
    net_spent: i64,
    trace_spent: i64,
    used: [Option<usize>; 3],
}
impl Race {
    /// Charge the same click, credit, prevention and tag balances for
    /// a real HQ attack and for the Runner's possible follow-up.
    fn play(&mut self, seat: &Seat<'_>, hit: Strike, clicks: i64, price: i64, fund: bool) -> bool {
        self.clicks -= clicks;
        self.funds -= price;
        self.apply(seat, hit);
        self.clicks >= 0
            && self.physical_tags >= 0
            && self.funds + if fund { self.clicks } else { 0 } >= 0
    }

    fn apply(&mut self, seat: &Seat<'_>, hit: Strike) {
        let blocked = self.shield.min(hit.meat);
        self.shield -= blocked;
        let net = (seat.net_guard(hit.net) - self.net_spent)
            .max(0)
            .min(hit.net);
        self.net_spent += net;
        self.grip -= hit.damage - blocked - net;
        self.physical_tags += hit.tags;
        self.funds -= hit.bid;
        if hit.recurring > 0 {
            let remaining = (seat.corp_trace_accounts() - self.trace_spent).max(0);
            self.trace_spent += remaining.min(hit.recurring);
            self.funds -= (hit.recurring - remaining).max(0);
        }
    }
}

impl Seat<'_> {
    // Future operations can gain or lose a tag requirement between steps.
    // A public success can also establish play conditions before funding.
    // Only a live offer can vouch for unrelated restrictions.
    pub(super) fn conditions(&self, d: &Definition, physical: i64, offered: bool) -> bool {
        use trace7_rules::play::PlayForecast;
        let v = self.view;
        let forecast = if v.corp.last_successful_run {
            PlayForecast::after_success(v.corp.points.max(v.runner.points))
        } else {
            PlayForecast::default()
        };
        forecast
            .with_tags(&v.runner, physical)
            .requirements(d)
            .met_or_offered(offered)
    }

    /// Both seats evaluate a possible follow-up on the same projected
    /// counters. Non-tag attacks are irrelevant to spending on tag pressure.
    pub(crate) fn tag_attack(&self, id: PrintId, d: &Definition, physical: i64) -> i64 {
        let depends_on_tags = d.requires_tags() || d.tag_scaled_damage();
        if !depends_on_tags {
            return 0;
        }
        let card = Seen {
            id: Some(id),
            ..Default::default()
        };
        self.strike(&card, d, physical).damage
    }

    fn defense_bank(&self) -> i64 {
        if self.corp() {
            self.view.runner.credits
        } else {
            self.credits.max(0)
        }
    }

    fn prevention_offers(
        &self,
        kind: Damage,
        remaining: usize,
        access: bool,
        during_run: bool,
    ) -> impl Iterator<Item = prevention::Offer> {
        // During the Runner turn, an off-run Corp attack belongs to
        // the next turn. Prevention opens again before those attacks.
        let next_turn = !access && !during_run && !self.view.active.is_corp();
        let first = next_turn || !self.view.damage_attempted(kind);
        self.prevention_at(
            kind,
            remaining,
            access,
            during_run,
            first,
            self.defense_bank(),
        )
    }

    fn prevention_at(
        &self,
        kind: Damage,
        remaining: usize,
        access: bool,
        during_run: bool,
        first: bool,
        funds: i64,
    ) -> impl Iterator<Item = prevention::Offer> {
        self.rig().filter(|p| !p.suppressed).filter_map(move |p| {
            rules(p)?.prevention?(prevention::Facts {
                kind,
                first,
                remaining,
                power: p.counters.power as i16,
                funds: funds.clamp(0, i16::MAX.into()) as i16,
                copies: 1,
                access,
                during_run,
            })
        })
    }

    /// Several observers can deal separate hits. Reserve only a repeatable
    /// per-point payment, never a first-hit discount or a finite shield
    /// that another access or the next turn might spend again.
    pub(crate) fn paid_trash_prevention(&self, net: i64, cash: i64) -> (i64, i64) {
        if net <= 0 || cash <= 0 || self.level != ARCHITECT {
            return (0, 0);
        }
        let during_run = self.view.run.is_some() || self.view.phase == "action";
        self.prevention_at(Damage::Net, net as usize, false, during_run, false, cash)
            .filter_map(|offer| {
                let prevention::Cost::Credits(price) = offer.cost else {
                    return None;
                };
                let price = i64::from(price);
                if price <= 0 {
                    return None;
                }
                let covered = net.min(offer.limit as i64).min(cash / price);
                Some((covered, covered * price))
            })
            .max_by_key(|&(n, price)| (n, -price))
            .unwrap_or_default()
    }

    /// Direct damage on passing an active ice is currently net. Reserve
    /// only protection that doesn't require credits, and only once in the
    /// forecast. The same finite counters cannot protect every layer.
    pub(crate) fn pass_loss(&self, hit: i64, prior: &mut bool) -> i64 {
        if hit <= 0 || std::mem::replace(prior, true) {
            return hit;
        }
        let free: i64 = self
            .prevention_offers(Damage::Net, hit as usize, false, true)
            .filter_map(|offer| {
                use prevention::Cost::*;
                matches!(offer.cost, Free | Power | Trash | PayToKeep(_))
                    .then_some(offer.limit.min(hit as usize) as i64)
            })
            .sum();
        (hit - free).max(0)
    }

    /// Off-run net prevention from visible sources. Per-point payments
    /// share one pool. Counts and single-use defenses can cover successive
    /// hits only up to their total capacity.
    pub(crate) fn net_guard(&self, amount: i64) -> i64 {
        self.net_prevention(amount, false)
    }

    pub(crate) fn net_prevention(&self, amount: i64, during_run: bool) -> i64 {
        if amount <= 0 {
            return 0;
        }
        let mut free = 0;
        let mut sacrifices = 0;
        let mut paid = Vec::new();
        for offer in self.prevention_offers(Damage::Net, amount as usize, false, during_run) {
            use prevention::Cost::*;
            let limit = offer.limit.min(u32::MAX as usize) as i64;
            match offer.cost {
                Free | Power => free += limit,
                // Do not also spend a break payment on prevention in
                // a projected run. Allow one use per physical shield
                // when no more attacks can consume the same stock.
                TrashInstalled
                    if !during_run
                        && self.view.run.is_none()
                        && (self.view.active.is_corp() || self.view.runner.clicks == 0)
                        && sacrifices < self.sacrifice_supply() =>
                {
                    free += limit.min(amount);
                    sacrifices += 1;
                }
                Trash => free += limit.min(amount),
                Credits(price) if price > 0 => paid.push((i64::from(price), limit, 1)),
                PayToKeep(price) if price > 0 => {
                    free += limit;
                    // Each further payment retains a whole-hit defense.
                    paid.push((
                        i64::from(price),
                        self.defense_bank() / i64::from(price),
                        limit,
                    ));
                }
                _ => {}
            }
        }
        let mut funds = self.defense_bank();
        paid.sort_unstable_by(|&(a, _, x), &(b, _, y)| (a * y).cmp(&(b * x)));
        for (price, limit, points) in paid {
            let n = limit.min(funds / price);
            funds -= n * price;
            free += n * points;
        }
        free
    }

    /// Free protection remains after a countdown hit. Spending finite
    /// counters or the protective card is itself a cost to the Runner.
    pub(super) fn free_protection(&self, kind: Damage, amount: usize) -> bool {
        self.prevention_offers(kind, amount, false, false)
            .any(|offer| offer.cost == prevention::Cost::Free && offer.limit >= amount)
    }

    pub(super) fn meat_shield(&self) -> i64 {
        // An automatic prevention can cover a scaled hit well above 255.
        self.prevention_offers(Damage::Meat, u32::MAX as usize, false, false)
            .filter_map(|offer| {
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

    /// Only reserve counters already visible on the board. The Runner
    /// need not sacrifice a card or pay credits to use these offers.
    pub(super) fn access_shield(&self, kind: Damage, amount: i64) -> i64 {
        self.prevention_offers(kind, amount as usize, true, self.view.run.is_some())
            .filter(|offer| offer.cost == prevention::Cost::Power)
            .map(|offer| offer.limit as i64)
            .sum::<i64>()
            .min(amount)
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
        if card.print().is_none() {
            return hit;
        }
        let r = &self.view.runner;
        let facts = self.view.combat_facts(physical);
        for e in d.pay_extra.iter().copied().chain(d.attack_effects()) {
            // Plan for the Runner buying off a tag whenever affordable.
            if e == Effect::Resolve(Event::Played)
                && d.play_tag_offer()
                    .is_some_and(|terms| r.credits >= i64::from(terms.credits))
            {
                continue;
            }
            hit.effect(d, e, facts);
        }
        if let Some(terms) = self.unpaid_response(d) {
            hit.effect(d, Effect::Damage(terms.kind, terms.amount.into()), facts);
        }
        if let Some(trace) = d.trace {
            let net = 1 + r.credits - self.trace_floor(i64::from(trace.base));
            hit.bid = net.max(0);
            hit.recurring = (self.corp_trace_accounts() + net.min(0)).max(0);
        }
        self.amplify(hit)
    }

    /// An operation or installed source has already initiated this trace.
    /// Only its success instructions remain, with both seats seeing the
    /// same stolen points, damage modifiers and available protection.
    pub(super) fn lethal_trace_hit(&self, bid: i64) -> bool {
        let Some(d) = self.view.focus.as_ref().and_then(rules) else {
            return false;
        };
        let Some(t) = d.trace else {
            return false;
        };
        let mut hit = Strike::default();
        for &effect in t.success {
            hit.effect(d, effect, self.view.combat_facts(self.view.runner.tags));
        }
        if !hit.matters() || self.flatline_blocked() {
            return false;
        }
        let mut race = self.race();
        hit.recurring = bid.min(self.corp_trace_accounts());
        hit.bid = bid - hit.recurring;
        race.apply(self, self.amplify(hit));
        // Only the Corp can plan with the remaining operations in HQ.
        // The initiating card is already out of hand and its click
        // and play cost have been paid.
        race.grip < 0
            || self.corp()
                && self.view.active.is_corp()
                && self
                    .view
                    .focus
                    .as_ref()
                    .and_then(printed)
                    .is_some_and(|f| !f.has_subtype("terminal"))
                && self.hits(race, 1, false).is_some()
    }

    fn amplify(&self, mut hit: Strike) -> Strike {
        if hit.meat > 0 {
            let extra = self.meat_bonus();
            hit.meat += extra;
            hit.damage += extra;
        }
        hit
    }

    fn fixed_hit(&self, kind: Damage, n: u16) -> Strike {
        let amount = i64::from(n);
        let meat = if kind == Damage::Meat && n > 0 {
            amount + self.meat_bonus()
        } else {
            0
        };
        Strike {
            damage: amount.max(meat),
            meat,
            net: if kind == Damage::Net { amount } else { 0 },
            ..Default::default()
        }
    }

    fn meat_bonus(&self) -> i64 {
        trace7_rules::cards::combat::damage_bonus(
            Damage::Meat,
            self.view.corp.scored.iter().filter_map(Visible::print),
        ) as i64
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
        hit.damage -= self.net_guard(hit.net).min(hit.net);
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
        self.live_damage_window()
            && !self.flatline_blocked()
            && self.hits(state, 1, false).is_some()
    }

    /// An optional attack before the action phase spends no click.
    /// Include other start effects already active or offered now. Spend
    /// their legal rez prices before trying a funded line from hand.
    pub(super) fn release_start_hit(
        &self,
        source: &Seen,
        kind: Damage,
        amount: u16,
        rez: i64,
    ) -> bool {
        if amount == 0 || self.flatline_blocked() || rez > self.credits {
            return false;
        }
        let fire = |s: &mut Race, kind: Damage, n: u16, cost: i64| {
            s.funds -= cost;
            s.apply(self, self.fixed_hit(kind, n));
        };
        let lethal = |s: Race| {
            s.grip < 0 || self.hits(s, 1, false).is_some() || self.hits(s, 0, true).is_some()
        };
        let mut state = self.race();
        fire(&mut state, kind, amount, rez);
        if self.view.runner.hand_size as i64 - state.grip >= 4 || lethal(state) {
            return true;
        }
        let mut extra: Vec<_> = self
            .view
            .servers
            .iter()
            .flat_map(|s| s.root_contents())
            .filter(|p| p.uid != source.uid && !p.suppressed)
            .filter_map(|p| {
                let (kind, n) = rules(p)?.start_hit(p.counters.advancement)?;
                if n == 0 {
                    return None;
                }
                let fee = if p.rezzed {
                    0
                } else {
                    self.view
                        .offers
                        .iter()
                        .find(|a| {
                            a.kind == OfferKind::Rez
                                && !a.secondary
                                && !a.early_answer
                                && a.card.as_ref() == Some(&p.uid)
                        })?
                        .rez_pool_cost()
                };
                Some((fee, kind, n))
            })
            .collect();
        extra.sort_by_key(|&(fee, _, n)| (fee, std::cmp::Reverse(n)));
        for (fee, kind, n) in extra {
            if fee > state.funds {
                break;
            }
            fire(&mut state, kind, n, fee);
            if lethal(state) {
                return true;
            }
        }
        false
    }

    pub(super) fn lethal_on_current_tags(&self) -> bool {
        self.view.runner.tagged() && self.lethal_from_hq()
    }

    fn lethal_from_hq(&self) -> bool {
        let state = self.race();
        !self.flatline_blocked()
            && (self.hits(state, 1, false).is_some() || self.hits(state, 0, true).is_some())
    }
    fn live_damage_window(&self) -> bool {
        self.view.runner.tagged()
            || self.level == ARCHITECT && self.practice && self.view.corp.last_successful_run
    }

    pub(super) fn lethal_score(&self, p: &impl Visible) -> bool {
        self.lethal_score_after(p, self.credits)
    }

    pub(super) fn scored_trace(&self, a: &Offer) -> bool {
        a.kind == OfferKind::Ability
            && !a.early_answer
            && !a.play_warning
            && !a.secondary
            && self
                .view
                .corp
                .scored
                .iter()
                .any(|p| a.card.as_ref() == Some(&p.uid))
            && a.direct_ability()
                .is_some_and(|ability| matches!(ability.effects(), [Effect::Trace(_)]))
    }

    /// Untapped, already-legal tag counters. One card can fund repeated
    /// activations only when each copy has the counters it spends.
    pub(super) fn stored_tags(&self) -> impl Iterator<Item = (usize, i64, i64)> + '_ {
        self.view.offers.iter().enumerate().filter_map(|(i, a)| {
            if a.kind != OfferKind::Ability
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
                .flat_map(|s| s.corp_installations())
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
            net_spent: 0,
            trace_spent: 0,
            used: [None; 3],
        }
    }

    /// The Runner supplies a pair consistent with public sightings.
    /// Recheck each play with the counters remaining after the last.
    pub(crate) fn projected_attacks(
        &self,
        tags: i64,
        funds: i64,
        line: [PrintId; 2],
    ) -> Option<i64> {
        if self.flatline_blocked() {
            return None;
        }
        let mut state = Race {
            physical_tags: tags,
            grip: 0,
            funds,
            clicks: 3,
            ..self.race()
        };
        for (i, id) in line.into_iter().enumerate() {
            let face = id.card();
            let d = definition(id)?;
            if face.kind != Kind::Operation
                || i == 0 && face.has_subtype("terminal")
                || !self.conditions(d, state.physical_tags, false)
            {
                return None;
            }
            let p = Seen {
                id: Some(id),
                ..Default::default()
            };
            let hit = self.shot(&p, d, state.physical_tags);
            if !state.play(
                self,
                hit,
                play_clicks(id),
                i64::from(face.cost.unwrap_or(0)),
                true,
            ) {
                return None;
            }
        }
        Some(-state.grip)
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
                a.kind == OfferKind::Play
                    && !a.secondary
                    && !a.play_warning
                    && a.card.as_deref() == Some(&p.uid)
            });
            let action = live.map(|index| &self.view.offers[index]);
            if !self.conditions(def, state.physical_tags, action.is_some()) {
                continue;
            }
            let clicks =
                action.map_or_else(|| p.print().map_or(1, play_clicks), |a| a.click_cost.max(1));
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
            if !next.play(self, hit, clicks, price, fund) {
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
        let play = play_clicks(id);
        let credits = (i64::from(face.cost.unwrap_or_default()) - self.credits).max(0);
        if self.clicks < 1 + play + credits {
            return None;
        }
        race.apply(self, self.shot(&piece, d, race.physical_tags));
        if race.grip >= 0 {
            return None;
        }
        self.view
            .offers
            .iter()
            .position(|a| a.kind == OfferKind::Draw && !a.early_answer)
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
                rules(p).is_some_and(|d| d.tag_cost_damage().is_some() || d.damage_mode().is_some())
            })
            && let Some(i) = self
                .view
                .offers
                .iter()
                .position(|a| a.kind == OfferKind::Credit)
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
        let state = self.race();
        if let Some(index) = self.hits(state, 0, false) {
            let uid = &self.hand[index].uid;
            return self.view.offers.iter().position(|a| {
                a.kind == OfferKind::Play
                    && a.card.as_ref() == Some(uid)
                    && !a.secondary
                    && !a.play_warning
            });
        }
        if self.level != ARCHITECT {
            return None;
        }
        if self.clicks >= 2 && self.hits(state, 0, true).is_some() {
            return self
                .view
                .offers
                .iter()
                .position(|a| a.kind == OfferKind::Credit);
        }
        let mut tags = self.stored_tags();
        if let Some((first, uses, n)) = tags.next() {
            let mut tagged = state;
            tagged.physical_tags += uses * n + tags.map(|(_, uses, n)| uses * n).sum::<i64>();
            if self.hits(tagged, 1, false).is_some() {
                return Some(first);
            }
        }
        // A scored agenda can supply the same trace without an
        // operation in HQ. Use the actual ability price and clicks.
        self.view.offers.iter().enumerate().find_map(|(i, a)| {
            if !self.scored_trace(a) {
                return None;
            }
            let d = rules(a)?;
            if !d.trace?.single_tag() {
                return None;
            }
            let mut tagged = state;
            tagged.funds -= cost(a);
            tagged.clicks -= a.click_cost;
            let quote = self.shot(a, d, state.physical_tags);
            let hit = Strike {
                tags: 1,
                bid: quote.bid,
                recurring: quote.recurring,
                ..Default::default()
            };
            tagged.apply(self, hit);
            (tagged.funds >= 0 && self.hits(tagged, 1, false).is_some()).then_some(i)
        })
    }

    pub(super) fn damage_mode(&self) -> Option<usize> {
        let p = self.view.focus.as_ref()?;
        let d = rules(p)?;
        let mode = d.damage_mode()?;
        if self.flatline_blocked() {
            return None;
        }
        let mut race = self.race();
        race.apply(self, self.shot(p, d, race.physical_tags));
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
