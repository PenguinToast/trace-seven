//! Score windows, central pressure and damage races from the Corp's seat.
use super::*;
use std::cell::{OnceCell, RefCell};
use trace7_rules::cards::combat::AccessSite;
mod agenda_filter;
mod agenda_rewards;
mod exchange;
pub(crate) use exchange::swaps_scores;
mod ambush;
mod assets;
pub(crate) use assets::{public_transfer, recycler};
mod attrition;
mod bluff;
pub(crate) use bluff::Bluff;
mod breach;
mod choices;
mod combo;
pub(crate) use combo::free_placement;
mod contest;
mod decoy;
mod defense;
mod development;
mod draw_count;
mod exhaustion;
mod follow_up;
mod forfeit;
mod glacier;
mod horizon;
mod install;
mod lockdown;
mod loss;
mod mission;
mod optional;
mod payments;
mod plans;
mod purge;
mod race;
mod recycle;
pub(crate) use recycle::capacity as recycling_capacity;
mod remotes;
pub(crate) use remotes::{first_double_discount, grants_install, placement as protected_placement};
mod rescue;
mod research;
mod retrieval;
mod schedule;
pub(crate) use schedule::advances_fit;
mod score;
pub(super) use score::{
    LocalPlacement, discount as local_discount, placement_count, placement_payment, transfer_all,
};
mod resources;
mod roots;
mod support;
pub(crate) use support::{placement_play, replenishes_at_start};
pub(crate) use supporting_assets::end_with_tag;
mod supporting_assets;
#[cfg(test)]
pub(crate) mod tests;
mod turn;
mod upgrade;
mod windows;

/// Estimates live only for one immutable seat observation. A projected
/// hand or credit balance starts fresh, even if it borrows the same board.
/// None of these estimates are persisted in the player's memory.
#[derive(Default)]
pub(crate) struct Estimates {
    pub(crate) opening_bank: OnceCell<i64>,
    pub(crate) stakes: OnceCell<Option<crate::plans::goal::Stakes>>,
    pub(crate) runner_options: OnceCell<crate::runner::tradeoffs::Options>,
    pub(crate) rig: OnceCell<crate::Rig>,
    /// One immutable seat. Only the current rig and a grip install that
    /// has left the grip but has yet to become active can share these.
    pub(crate) memory: [OnceCell<trace7_rules::runner::memory::Allocation>; 2],
    pub(crate) runner_prices: crate::runner::Prices,
    pub(crate) runner_pressure: OnceCell<Option<crate::runner::tradeoffs::Pressure>>,

    pub(crate) live_guard: OnceCell<Option<Box<Seen>>>,
    break_locks: OnceCell<Vec<(String, i64)>>,
    ice_profile: OnceCell<defense::IceProfile>,
    opening_tools: OnceCell<Vec<Seen>>,
    central_risk: OnceCell<f64>,
    pub(crate) income: OnceCell<crate::plans::window::Income>,
    pub(crate) later_income: OnceCell<Box<[OnceCell<crate::plans::window::Income>; 4]>>,
    pub(crate) transactions: OnceCell<Vec<crate::plans::window::Transaction>>,
    pub(crate) corp_receipts: OnceCell<[i64; 4]>,
    pub(crate) withdrawals: OnceCell<crate::plans::window::Income>,
    guards: Quotes<defense::Position, defense::Guard>,
    ice: Quotes<usize, f64>,
}

// Only a handful of distinct routes and offers recur within an action
// window. Keep their evaluation order and allocate only on first use.
#[derive(Default)]
pub(crate) struct Quotes<K, V>(RefCell<Vec<(K, V)>>);

impl<K: Eq, V: Clone> Quotes<K, V> {
    pub(crate) fn get_or_price(&self, key: K, price: impl FnOnce() -> V) -> V {
        if let Some((_, value)) = self.0.borrow().iter().find(|(k, _)| *k == key) {
            return value.clone();
        }
        let value = price();
        self.0.borrow_mut().push((key, value.clone()));
        value
    }
}

fn campaign(p: &impl Visible) -> bool {
    p.print().is_some_and(|id| {
        trace7_rules::cards::effects(id, trace7_rules::cards::Event::TurnStarted)
            .any(|e| matches!(e, Effect::Take(_)))
    })
}

fn single_net_hit(d: &Definition) -> bool {
    use trace7_rules::cards::behavior::Damage;
    matches!(d.play, [Effect::Damage(Damage::Net, 1)])
}

fn tag_offer(d: &Definition) -> Option<i64> {
    d.play_tag_offer().map(|t| i64::from(t.credits))
}

/// A grip rebuilt between hits defeats even a pair of strong attacks.
fn fixed_tag_hit(d: &Definition) -> bool {
    use trace7_rules::cards::behavior::Damage;
    d.requires_tags() && matches!(d.play, [Effect::Damage(Damage::Meat, 2..)])
}

/// Either a tag or a large, fixed hit on access can set up a
/// damage operation. Do not count counters the trap lacks.
fn trap_fee(d: &Definition) -> Option<i64> {
    d.access_tags().map(|t| i64::from(t.credits)).or_else(|| {
        d.ambush(AccessSite::Installed)
            .filter(|hit| !hit.grows() && hit.amount(0) >= 3)
            .map(|hit| i64::from(hit.cost))
    })
}

fn tag_score(card: &Seen) -> bool {
    rules(card).is_some_and(|d| {
        d.tagged_score() || d.triggers_if_tagged(trace7_rules::cards::Event::Scored)
    })
}

pub(super) fn remote(s: &Server) -> bool {
    !matches!(s.id.as_str(), "hq" | "rd" | "archives")
}

fn discounts_ice(d: &Definition) -> bool {
    d.modifiers
        .iter()
        .any(|m| matches!(m, Modifier::IceDiscountPerClick(_)))
}

fn legal(action: &Offer) -> bool {
    !action.secondary && !action.play_warning && !action.early_answer
}
fn left(p: &Seen) -> i64 {
    (p.advancement
        .or_else(|| printed(p)?.advancement.map(i64::from))
        .unwrap_or(0)
        - p.counters.advancement)
        .max(0)
}

/// Use the same supply in the forecast and in a confirmed scoring line.
/// A ready agenda should keep its counters. Preserve those on unfinished
/// agendas too when an ice or asset can cover the recipient just as well.
pub(super) fn transfer_donor<'a>(
    v: &'a Observation,
    target: &Seen,
    limit: i64,
) -> Option<(&'a Seen, i64)> {
    let need = left(target);
    v.installed_cards()
        .filter(|p| {
            p.uid != target.uid && p.counters.advancement > 0 && (!agenda(*p) || left(p) > 0)
        })
        .map(|p| (p, p.counters.advancement.min(limit)))
        // Keep the first equally useful donor. Preserve an unrezzed
        // advanceable layer when its counters may reduce the rez cost.
        .rev()
        .max_by_key(|&(p, n)| donor_priority(p, n, need))
}

fn donor_priority(p: &Seen, n: i64, need: i64) -> (i64, bool, bool, i64) {
    let discount = !p.rezzed
        && rules(p).is_some_and(|d| {
            d.advanceable && d.ice.is_some_and(|ice| ice.rez_adjustment.is_some())
        });
    (n.min(need), !agenda(p), !discount, n)
}

impl Seat<'_> {
    pub(super) fn corp_plan(&self, menu: &crate::Menu) -> Option<usize> {
        if (self.level == ARCHITECT || crate::runner::repeatable_swap(self.view).is_some())
            && let Some(i) = self.exchange_ice()
        {
            return Some(i);
        }

        if self.level > APPRENTICE
            && self.view.phase == "choice"
            && let Some(action) = self.retrieval_pick().or_else(|| self.agenda_resolution())
        {
            return Some(action);
        }
        if self.view.phase == "choice"
            && let Some(i) = self.exchange_pick()
        {
            return Some(i);
        }
        if self.compare_corp_plans() {
            return self.compare_turn(menu);
        }
        if let Some(action) = self.scoring_window() {
            return Some(action);
        }
        if let Some((action, _)) = self.attrition_plan() {
            return Some(action);
        }
        if let Some(action) = self.identity_plan() {
            return Some(action);
        }
        let action = self.plan_corp_turn(menu)?;
        Some(self.clear_recycler(action).unwrap_or(action))
    }

    fn plan_corp_turn(&self, menu: &crate::Menu) -> Option<usize> {
        if self.view.phase == "choice"
            && let Some(i) = self.optional_defense()
        {
            return Some(i);
        }
        if self.level > APPRENTICE
            && self.view.phase == "choice"
            && let Some(i) = self.paid_pressure()
        {
            return Some(i);
        }
        // A triggered search can grant an install during a run. Use the
        // ordinary private card picker when the engine quotes legal sites.
        if self.view.run.is_some()
            && self.view.phase == "choice"
            && self.view.offers.iter().any(|a| {
                matches!(
                    a.interaction,
                    Some(trace7_rules::observation::Interaction::InstallSites(_))
                )
            })
        {
            return self.installation_pick();
        }
        if self.view.run.is_some()
            || self
                .view
                .heist
                .as_ref()
                .is_some_and(|raid| raid.job == trace7_rules::observation::HeistJob::Relay)
            || self.view.mission.is_some()
        {
            return None;
        }
        if let Some(action) = self.prepare_purge() {
            return Some(action);
        }
        if self.view.phase == "choice" {
            return (self.level > APPRENTICE)
                .then(|| {
                    self.lethal_response()
                        .or_else(|| self.installation_pick())
                        .or_else(|| self.damage_mode())
                        .or_else(|| self.scoring_choice())
                })
                .flatten();
        }
        if !self.view.active.is_corp() || self.view.phase != "action" {
            return None;
        }
        if self.level == APPRENTICE {
            if (self.view.corp.deck <= 1
                || self.hand.iter().any(|p| {
                    rules(p).is_some_and(|d| {
                        d.ai.iter()
                            .any(|h| matches!(h, Hint::ProtectedRemoteAdvancement))
                    })
                }))
                && let Some(line) = self.fast_score()
            {
                return Some(line.action);
            }
            return self.development(menu);
        }
        let score = self.fast_score();
        if let Some(choice) = &score
            && choice.wins
        {
            return Some(choice.action);
        }
        // Simpler difficulties choose a single feasible objective.
        self.protect_discard(score.as_ref())
            .or_else(|| self.damage_plan())
            .or_else(|| {
                self.view
                    .offers
                    .iter()
                    .position(|a| self.play_points(a).is_some())
            })
            .or_else(|| self.exchange_play())
            .or_else(|| self.use_tags_before_expiry().map(|(i, _)| i))
            .or_else(|| score.as_ref().and_then(|s| self.income_before_score(s)))
            .or_else(|| score.map(|s| self.tag_before_scoring(&s).unwrap_or(s.action)))
            .or_else(|| self.operation_search().map(|(i, _)| i))
            .or_else(|| self.repeated_advance())
            .or_else(|| self.advanced_install())
            .or_else(|| self.glacier())
            .or_else(|| self.scoring_setup())
            .or_else(|| self.prepare_protected_placement())
            .or_else(|| self.protect_fast_score())
            .or_else(|| self.limited_install())
            .or_else(|| self.stage_grid())
            .or_else(|| self.scoring_schedule().map(|(i, _, _)| i))
            .or_else(|| self.psi_cover().map(|(i, _)| i))
            .or_else(|| self.development(menu))
    }

    pub(super) fn corp_target(&self, action: &Offer) -> Option<String> {
        if !self.corp()
            || !matches!(
                action.kind,
                OfferKind::Play | OfferKind::Ability | OfferKind::Expend
            )
            || self.level == APPRENTICE
            || !score::placement(action)
        {
            return None;
        }
        let choice = if self.compare_corp_plans() {
            self.competing_scores()
                .into_iter()
                .map(|(l, _)| l)
                .find(|l| &self.view.offers[l.action] == action)?
        } else {
            self.fast_score()?
        };
        if self.view.offers[choice.action].card != action.card {
            return None;
        }
        if let Some(uid) = choice.donor_target {
            return Some(uid);
        }
        (!choice.installing).then(|| choice.target.to_owned())
    }

    /// An ordinary play leaves HQ before its trigger. A grant from
    /// another pile does not spend a card in hand.
    fn operation_income(&self, a: &Offer, d: &'static Definition) -> Economy {
        let mut terms = self.quote_income(d.play_economy(), cost(a));
        if let Some(debit) = crate::income::debit(d) {
            let r = &self.view.runner;
            terms.credits += debit.quote(r.credits, r.effective_tags()).1;
        }
        if let Some(quote) = resources::dividend(d) {
            let from_hq = self.hand.iter().any(|p| Some(&p.uid) == a.card.as_ref());
            let hq = self.hand.len() as i64 - i64::from(from_hq);
            terms.credits += self.dividend_value(quote, hq);
        }
        terms
    }

    /// Deny the opposing clicks unless the larger payout alone funds a
    /// strong stop on a live agenda. At the answer, the price is spent.
    fn credit_click_trade(&self, d: &Definition, bank: i64) -> Option<(bool, i64)> {
        let [yes, no] = d.corp_credit_clicks()?;
        let funds_stop = self.view.servers.iter().any(|s| {
            s.root_contents().any(agenda)
                && !s.ice.iter().any(|p| p.rezzed && self.strong_stop(p))
                && self.loses_stop(
                    s.ice.iter(),
                    bank + i64::from(yes.0.max(no.0)),
                    bank + i64::from(yes.0.min(no.0)),
                )
        });
        let take = if funds_stop || yes.1 == no.1 {
            yes.0 >= no.0
        } else {
            yes.1 < no.1
        };
        Some((take, i64::from(if take { yes.0 } else { no.0 })))
    }

    fn cash_gain(&self, a: &Offer) -> i64 {
        if !legal(a) {
            return 0;
        }
        if a.kind == OfferKind::Credit {
            return 1;
        }
        if a.click_cost > 1 {
            return 0;
        }
        let Some(d) = rules(a) else { return 0 };
        if a.kind == OfferKind::Ability {
            let counter = self
                .view
                .servers
                .iter()
                .flat_map(Server::root_contents)
                .find(|p| Some(&p.uid) == a.card.as_ref())
                .map_or(0, |p| p.counters.credit);
            return a
                .direct_ability()
                .and_then(|a| a.payout)
                .map_or(0, |payout| payout.amount(counter))
                - cost(a);
        }
        if a.kind != OfferKind::Play
            || a.server.is_some()
            || !printed(a).is_some_and(|p| p.kind == Kind::Operation && !p.has_subtype("terminal"))
        {
            return 0;
        }
        let price = cost(a);
        let terms = self.operation_income(a, d);
        if terms.draw > 0 || terms.lose_click {
            return 0;
        }
        (terms.credits - price).max(0)
    }
}

impl Seat<'_> {
    fn delayed_advances(&self) -> i64 {
        if self.level == APPRENTICE {
            0
        } else {
            self.hand
                .iter()
                .filter_map(rules)
                .filter(|d| {
                    d.play
                        .iter()
                        .any(|e| matches!(e, Effect::AdvancePrevious(_)))
                })
                .count() as i64
        }
    }

    pub(super) fn advance(&self, action: &Offer) -> i64 {
        let target = self
            .view
            .servers
            .iter()
            .flat_map(Server::root_contents)
            .find(|p| action.card.as_deref() == Some(&p.uid));
        let Some(p) = target else {
            return 155;
        };
        let left = left(p);
        let points = printed(p).and_then(|c| c.points).unwrap_or(0) as i64;
        let score_blocked =
            p.cannot_score || p.installed_this_turn && self.blocks_same_turn_score(p);
        let closes = !score_blocked && left <= self.clicks.min(self.credits);
        let wins = near_win(&self.view.corp, points);
        // Keep the identity of an unrevealed agenda concealed when next
        // turn already supplies enough advances. Never assume an unseen draw.
        let hidden = self.opponent.is_some()
            && self.view.corp.deck > 0
            && !p.rezzed
            && p.counters.advancement == 0
            && left <= 3
            && self.bank().refund == 0;
        if left <= 0 {
            return 0;
        }
        if !closes && (p.installed_this_turn || hidden) && left <= 3 + self.delayed_advances() {
            return self.advance_for_followup(p).unwrap_or(0);
        }
        // Keep a scoring opportunity concealed if an advance would
        // consume the credits needed to defend that server.
        if !closes
            && self.opponent.is_some()
            && self
                .view
                .servers
                .iter()
                .find(|s| s.root_contents().any(|q| q.uid == p.uid))
                .is_some_and(|s| {
                    let budget = self.credits - 1
                        + if p.counters.advancement == 0 {
                            self.bank().refund
                        } else {
                            0
                        };
                    self.guard(s, budget).tax == 0.
                        && !rules(p).is_some_and(|d| self.exceeds_runner_supply(d))
                })
        {
            return 0;
        }
        // Concentrate advances instead of splitting them across remotes.
        if p.cannot_score {
            return 34;
        }
        if closes && self.lethal_score(p) {
            308
        } else if closes && wins {
            300
        } else if closes {
            195 + points - left
        } else {
            152 + (points - left).clamp(-12, 10)
        }
    }

    /// Even one lost earning click leaves the scoring turn short after
    /// defending the agenda at its full projected rez cost.
    fn needs_score_credit(&self, s: &Server, p: &Seen) -> bool {
        if self.opponent.is_none() || self.view.corp.deck == 0 || self.clicks <= 0 || p.cannot_score
        {
            return false;
        }
        let remaining = left(p);
        let actions = schedule::Advances::finishing(remaining, self.delayed_advances()).actions;
        let bank = self.credits + self.clicks - self.guard(s, i64::MAX / 2).paid;
        let earning = self.start_income();
        let need = (actions - (3 - actions) - earning).max(0);
        remaining > 0 && actions <= 3 && bank == need
    }

    fn credit_priority(&self) -> i64 {
        let hard = self.level == ARCHITECT;
        let ceiling = if hard { 14 } else { 9 };
        let mut spending = 5;
        let mut defense = 0;
        let mut deployed = false;
        for s in &self.view.servers {
            let local = s.ice.iter().map(defense::fee).sum::<i64>();
            if let Some(p) = s.root_contents().find(|p| agenda(*p)) {
                if self.needs_score_credit(s, p) {
                    return 81;
                }
                if self.credits < local {
                    return 72;
                }
                deployed = true;
            }
            defense += local;
            for p in s.root_contents() {
                if agenda(p) {
                    spending = spending.max(left(p))
                }
                if printed(p).is_some_and(|c| c.kind == Kind::Upgrade) {
                    defense += defense::fee(p)
                }
            }
        }
        for p in self.hand {
            if agenda(p) {
                spending = spending.max(left(p))
            }
            let Some(c) = printed(p) else { continue };
            if c.kind != Kind::Operation
                || !rules(p)
                    .and_then(Definition::refill)
                    .is_some_and(Economy::cash_only)
            {
                continue;
            }
            let cost = i64::from(c.cost.unwrap_or(0));
            if hard && self.clicks >= 2 && !deployed && self.credits + 1 == cost {
                return 82;
            }
            spending = spending.max(cost);
        }
        let target = if self.practice && self.level > APPRENTICE {
            ceiling.min(spending + defense)
        } else {
            ceiling
        };
        if self.credits < 3 {
            68
        } else if self.credits < 5 {
            50
        } else if self.credits < target {
            if self.fortress() { 30 } else { 33 }
        } else {
            8
        }
    }

    /// Extra HQ capacity bought by credits disappears when we rez ice
    /// or pay for a score. Above a normal hand, save the click unless
    /// the draw serves a concrete purpose such as diluting a winning steal.
    fn fragile_hq_space(&self, hand_size: i64) -> bool {
        hand_size >= 5 && self.view.corp.limit - hand_size <= 3 && self.bank_hq()
    }

    fn bank_hq(&self) -> bool {
        self.level == ARCHITECT
            && self
                .view
                .corp
                .active_identity
                .and_then(definition)
                .is_some_and(|d| d.modifiers.contains(&Modifier::BaseHandFromCredits))
    }

    fn draw_priority(&self, hand_size: i64) -> i64 {
        let corp = &self.view.corp;
        if corp.deck <= 1 {
            return 0;
        }
        let count = self.hand.iter().filter(agenda).count();
        let space = hand_size < corp.limit;
        if let Some(value) = self.move_top_agenda(space) {
            return value;
        }
        let deployed = self
            .view
            .servers
            .iter()
            .any(|s| s.root_contents().any(agenda));
        if space
            && corp.deck > 3
            && self.level == ARCHITECT
            && self.view.servers.iter().any(|s| {
                s.root_contents().any(agenda)
                    && s.root_contents().filter(|p| !p.suppressed).any(|p| {
                        defense::stop_price(p).is_some_and(|(fee, need)| {
                            hand_size - (count as i64) < need
                                && self.credits
                                    >= fee
                                        + defense::fee(p)
                                        + s.ice.iter().map(defense::fee).sum::<i64>()
                        })
                    })
            })
        {
            return 110;
        }
        // A board of paid-for remotes needs an agenda and its
        // advancement operation more than another basic credit.
        let develop = !deployed
            && corp.deck >= 4
            && hand_size <= corp.limit
            && self.credits >= 4
            && self.expand_remotes();
        if develop
            && space
            && count == 0
            && self.credits >= 10
            && corp.deck > 5
            && self.shared_policy()
            && self.protected_rooms() >= 3
        {
            return 94;
        }
        if !deployed && space {
            if self.level == ARCHITECT
                && corp.deck > 3
                && count == 0
                && self.credits >= 6
                && self
                    .view
                    .servers
                    .iter()
                    .flat_map(Server::root_contents)
                    .filter(|p| rules(*p).is_some_and(income))
                    .count()
                    >= 3
            {
                return 85;
            }
            if self.level == ARCHITECT
                && self.credits >= 5
                && corp.deck > 6
                && count > 0
                && let Some(hq) = self.view.servers.iter().find(|s| s.id == "hq")
            {
                let draws = self.installed_accesses("hq") as usize;
                let (hit, win) = self.hq_risk(None, draws);
                if hit >= 0.75 || win >= 0.5 {
                    let cover = self.guard(hq, self.credits);
                    if !cover.stop
                        && cover.tax <= self.view.runner.credits as f64
                        && (cover.tax < 4. || draws > 1)
                    {
                        return 74;
                    }
                }
            }
            if self.bank_hq() && corp.limit > hand_size + 3 && corp.deck > 5 {
                // Find the operations that turn a funded hand into a score.
                return if count < 3 { 67 } else { 50 };
            }
            if !develop && count == 0 && !self.fragile_hq_space(hand_size) {
                // A fortress has enough defensive layers in its list to
                // prioritize using one over digging for a different card.
                return if self.fortress() { 26 } else { 47 };
            }
        }
        if develop {
            return 60;
        }
        // A final draw cannot dilute HQ when those cards must be discarded
        // before the Runner's first action. Keep time to play what we find.
        if self.opponent.is_some()
            && !space
            && 2 * count as i64 >= corp.limit
            && (self.clicks <= hand_size - corp.limit + 1
                || !self.dig_through_flood(count as i64, deployed))
        {
            return 0;
        }
        if self.fragile_hq_space(hand_size) {
            0
        } else if hand_size < 3 {
            38
        } else if self.credits >= if self.level == ARCHITECT { 14 } else { 9 }
            && corp.deck > 6
            && !self
                .memory
                .knowledge
                .top()
                .is_some_and(|id| id.card().kind == Kind::Agenda)
        {
            14
        } else {
            0
        }
    }

    fn income_priority(&self, a: &Offer, d: &Definition) -> i64 {
        use trace7_rules::cards::Cost;
        if self.clicks == 0 {
            return 0;
        }
        let Some((source, payout)) = d.income_abilities().next() else {
            return 0;
        };
        // A cash estimate is for one repeatable mode. When the actual menu
        // offers a larger payout for more power, price that activation too.
        if a.kind == OfferKind::Ability
            && let Some(ability) = a.direct_ability()
            && matches!(ability.cost, Cost::ClickPower(_))
            && let Payout::Fixed(ordinary) = payout
            && let Some(n) = ability.effects().first().and_then(Effect::credit_gain)
        {
            if self.credits >= 12 {
                return 10;
            }
            return if n > ordinary { 140 } else { 130 };
        }
        if a.kind == OfferKind::Ability && a.ability_id != Some(source.id) {
            return 0;
        }
        // Keep a counter that gives the Runner money on every future run
        // when we already hold a full payout. The scoring and defense
        // planners can still spend it for a specific shortfall.
        if matches!(source.cost, Cost::ClickAgenda(_))
            && matches!(
                source.effects(),
                [Effect::GainTogether { publicity: 1.., .. }]
            )
            && self.credits >= payout.amount(0)
        {
            return 0;
        }
        if self.credits < if self.level == ARCHITECT { 14 } else { 9 } {
            84
        } else if self.credits < 16 {
            36
        } else {
            9
        }
    }

    pub(crate) fn tag_payoffs(&self) -> bool {
        // Conditional bonuses belong here even when the operation
        // can be played untagged. Use the card rules across printings.
        use trace7_rules::cards::orders::{Benefit, Installed};
        let rewards = self
            .own
            .into_iter()
            .flat_map(|list| list.iter())
            .filter(|(id, _)| {
                id.card().kind == Kind::Operation
                    && definition(**id).is_some_and(|d| {
                        d.requires_tags()
                            || d.tag_scaled_damage()
                            || d.tag_placement().is_some()
                            || d.agenda_recovery().is_some()
                            || d.play.iter().any(|e| {
                                matches!(
                                    e,
                                    Effect::GainOrDraw {
                                        both_if_tagged: true,
                                        ..
                                    }
                                )
                            })
                            || d.install_order(false)
                                .and_then(|i| i.after)
                                .is_some_and(|after| {
                                    matches!(
                                        after(Installed {
                                            tagged: true,
                                            removable_tags: 1,
                                            source_advancement: 0
                                        }),
                                        Some(Benefit::OfferTagForAdvancement)
                                    )
                                })
                    })
            })
            .map(|(_, count)| usize::from(*count))
            .sum::<usize>();
        rewards >= 2
    }

    fn tag_setup_priority(&self) -> i64 {
        if self.tag_payoffs() { 100 } else { 20 }
    }

    fn tag_before_scoring(&self, line: &score::Line<'_>) -> Option<usize> {
        if self.level != ARCHITECT || line.installing || line.wins || self.view.runner.tagged() {
            return None;
        }
        let target = self
            .view
            .servers
            .iter()
            .flat_map(Server::root_contents)
            .find(|p| p.uid == line.target && tag_score(p))?;
        let remaining = left(target);
        self.view.offers.iter().position(|a| {
            if !legal(a) || remaining + a.click_cost.max(1) > self.clicks {
                return false;
            }
            let bid = match a.kind {
                OfferKind::Play if rules(a).and_then(tag_offer).is_some() => 0,
                OfferKind::Ability
                    if self
                        .view
                        .corp
                        .scored
                        .iter()
                        .any(|c| a.card.as_ref() == Some(&c.uid)) =>
                {
                    let Some(trace) = rules(a).and_then(|d| d.trace) else {
                        return false;
                    };
                    if !trace.success.iter().any(|e| matches!(e, Effect::Tag(1..))) {
                        return false;
                    }
                    let bid = self.trace_boost_needed(i64::from(trace.base));
                    if bid > self.trace_limit() {
                        return false;
                    }
                    bid
                }
                _ => return false,
            };
            remaining + cost(a) + bid <= self.credits
        })
    }

    // A tag that can be bought off only pays for itself with a follow-up.
    // The lethal search already evaluated forced tags and damage together.
    fn tag_offer_priority(&self, a: &Offer, avoid: i64) -> i64 {
        if let Some(hit) = self
            .hand
            .iter()
            .find(|p| rules(p).is_some_and(|d| d.tag_cost_damage().is_some()))
            && self.tag_payoffs()
        {
            let combo = cost(a) + printed(hit).and_then(|c| c.cost).map_or(0, i64::from);
            return if self.credits >= combo { 180 } else { 30 };
        }
        if self.view.runner.tagged() {
            return 0;
        }
        let trash = self
            .hand
            .iter()
            .filter_map(rules)
            .any(|d| matches!(d.play, [Effect::TrashProgramOrHardware]));
        if self.level == ARCHITECT
            && self.view.corp.identity.is_some_and(|id| {
                trace7_rules::cards::effects(id, trace7_rules::cards::Event::FirstTag)
                    .any(|e| matches!(e, Effect::GainOrDraw { credits: 1.., .. }))
            })
        {
            let follow = trash
                && self.clicks >= 2
                && self.view.rig.iter().any(|p| {
                    printed(p).is_some_and(|f| matches!(f.kind, Kind::Hardware | Kind::Program))
                });
            return if self.credits >= avoid || follow {
                100
            } else {
                0
            };
        }
        let setup = trash
            || self
                .view
                .servers
                .iter()
                .flat_map(Server::root_contents)
                .find(agenda)
                .is_some_and(tag_score);
        if self.credits > cost(a) && setup {
            100
        } else {
            0
        }
    }

    /// With a credit-based limit, a transaction builds both the next
    /// scoring budget and room for cards. Check any simultaneous draw.
    fn fund_hq(&self, a: &Offer) -> Option<i64> {
        if a.kind != OfferKind::Play || a.server.is_some() || !self.bank_hq() {
            return None;
        }
        let d = rules(a)?;
        let terms = self.operation_income(a, d);
        let net = terms.credits - cost(a);
        if net <= a.click_cost.max(1)
            || !terms.direct()
            || terms.draw > 0 && self.view.corp.deck as i64 <= terms.draw + 2
            || terms.draw > net + 1
        {
            return None;
        }
        let room = self.view.corp.limit - self.hand.len() as i64;
        (room < 7).then_some(110 + (net + terms.draw) / a.click_cost.max(1))
    }

    fn development_rank(&self, a: &Offer) -> i64 {
        if !legal(a) {
            0
        } else if let Some(rank) = self.joint_income_rank(a) {
            rank
        } else if a.kind == OfferKind::Rez {
            // A combined action menu must preserve the same timing,
            // funding and duplicate checks as a standalone paid window.
            self.rez(a)
        } else if a.kind == OfferKind::Play
            && rules(a).and_then(|d| d.archive_play).is_some_and(|p| {
                i64::from(p.refund) >= a.click_cost.max(1) && i64::from(p.gain) > cost(a)
            })
        {
            // The copy in Archives generates cash and refunds its click.
            // Spend it before a first-action restriction closes that line.
            if self.opponent.is_some()
                && self
                    .view
                    .corp
                    .discard
                    .iter()
                    .any(|p| a.card.as_ref() == Some(&p.uid))
            {
                150
            } else {
                90
            }
        } else if let Some(rank) = self
            .fund_hq(a)
            .or_else(|| self.horizontal_offer(a))
            .or_else(|| self.draw_reserve(a))
            .or_else(|| self.break_stalemate(a))
            .or_else(|| self.refill_bank(a))
            .or_else(|| self.support_action(a))
        {
            rank
        } else {
            match a.kind {
                OfferKind::Advance if !agenda(a) => self
                    .invest_in_ice(a)
                    .unwrap_or_else(|| self.advance_decoy(a)),
                OfferKind::Play if a.id.is_some_and(|id| id.name() == "hansei_review") => {
                    // The operation itself leaves HQ before the trash. An empty
                    // hand is safe, but a hand of agendas needs a spare first.
                    if self.level == ARCHITECT
                        && self.hand.len() > 1
                        && self
                            .hand
                            .iter()
                            .all(|p| Some(&p.uid) == a.card.as_ref() || agenda(p))
                    {
                        0
                    } else if self.credits < 12 {
                        90
                    } else {
                        45
                    }
                }
                OfferKind::EndTurn => 0,
                OfferKind::Credit => self.credit_priority(),
                OfferKind::TrashResource
                    if self.level == ARCHITECT
                        && self.hand.iter().filter(|p| !agenda(*p)).count() >= a.trash_from_hq
                        && self.rd_redirect(a) =>
                {
                    115
                }
                OfferKind::TrashResource => {
                    if self.level == ARCHITECT
                        && self.hand.iter().filter(|p| !agenda(*p)).count() >= a.trash_from_hq
                    {
                        if let Some(net) = self
                            .view
                            .rig
                            .iter()
                            .find(|p| Some(&p.uid) == a.card.as_ref())
                            .and_then(|p| {
                                self.resource_denial(p, a.credit_cost + a.trash_from_hq as i64)
                            })
                        {
                            return if net > 0 { (50 + 10 * net).min(105) } else { 0 };
                        }
                        if self.credits <= 5 {
                            return 0;
                        }
                        if a.trash_from_hq > 0 { 110 } else { 52 }
                    } else {
                        0
                    }
                }
                OfferKind::Draw => self.draw_priority(self.hand.len() as i64),
                OfferKind::Play
                    if printed(a).is_some_and(|f| f.kind == Kind::Operation)
                        && rules(a).is_some_and(|d| {
                            d.ai.iter().any(|h| matches!(h, Hint::FlexibleIncome))
                                || d.refill().is_some_and(Economy::cash_only)
                        }) =>
                {
                    if self.credits < 12 {
                        90
                    } else {
                        45
                    }
                }
                OfferKind::Ability => rules(a)
                    .filter(|d| income(d))
                    .map_or_else(|| self.rank(a), |d| self.income_priority(a, d)),
                _ => self.rank(a),
            }
        }
    }

    /// Keep comparable scores for operations, protection, and asset
    /// development. Apply the caller's variation only after the complete
    /// menu is evaluated. Urgent tactical decisions precede this pass.
    pub(super) fn development_scores(&self) -> Vec<f64> {
        let actions = &self.view.offers;
        let funded = (self.level > APPRENTICE)
            .then(|| self.funded_defense())
            .flatten();
        let conceal = self.can_conceal();
        let mut ranks = Vec::with_capacity(actions.len());
        for (i, a) in actions.iter().enumerate() {
            if conceal && let Some(score) = self.disguise_value(a) {
                ranks.push(score);
                continue;
            }
            if legal(a)
                && a.kind == OfferKind::Play
                && let Some(face) = printed(a).filter(|f| f.kind == Kind::Ice)
            {
                ranks.push(self.quoted_ice(i, face));
                continue;
            }
            let rank = self.development_rank(a);
            let value = if let Some((index, priority)) = funded
                && i == index
            {
                priority.max(rank)
            } else {
                rank
            };
            ranks.push(value as f64 / 10.);
        }
        self.protect_assets(&mut ranks, conceal);
        ranks
    }

    fn development(&self, menu: &crate::Menu) -> Option<usize> {
        let ranks = menu.corp.get_or_init(|| self.development_scores());
        let best = (0..ranks.len())
            .rev()
            .max_by(|&i, &j| ranks[i].total_cmp(&ranks[j]))?;
        if ranks[best] <= 0. {
            return None;
        }
        self.development_setup(best, ranks)
            .or_else(|| Some(self.vary_scored(best, |i| ranks[i])))
    }

    fn development_setup(&self, best: usize, ranks: &[f64]) -> Option<usize> {
        let actions = &self.view.offers;
        if let Some(free) = self.refunded_income(&actions[best]) {
            return Some(free);
        }
        if actions[best].kind == OfferKind::Purge
            && let Some(ice) = self.cover_instead_of_purge(ranks)
        {
            return Some(ice);
        }
        if let Some(draw) = self
            .keep_cover(&actions[best], ranks[best])
            .or_else(|| self.draw_before_plan(best, ranks))
        {
            return Some(draw);
        }
        self.next_window(best)
    }

    /// When one spare click will become a draw, draw before committing
    /// to a destination. Price only plays known now. Duplicate destinations
    /// and copies of the same ice do not represent independent commitments.
    fn draw_before_plan(&self, best: usize, scores: &[f64]) -> Option<usize> {
        let offers = &self.view.offers;
        let plan = &offers[best];
        if self.opponent.is_none()
            || self.clicks < 2
            || self.view.corp.deck <= 6
            || self.spends_last_turns(1)
            || self.exposes_top(1)
            || scores[best] >= 12.
            || !matches!(plan.kind, OfferKind::Play | OfferKind::Credit)
            || plan.click_cost >= self.clicks
            || self.fragile_hq_space(self.hand.len() as i64)
            || agenda(plan)
            || self
                .view
                .servers
                .iter()
                .any(|s| s.root_contents().any(agenda))
            || self
                .memory
                .knowledge
                .top()
                .is_some_and(|p| p.card().kind == Kind::Agenda)
            || self.clicks == 2 && self.view.runner.tagged()
        {
            return None;
        }
        let draw = offers
            .iter()
            .position(|a| a.kind == OfferKind::Draw && legal(a))?;
        let room = self.view.corp.limit - self.hand.len() as i64;
        let agendas = self.hand.iter().filter(agenda).count();
        if room < -1 || (agendas >= 2 && (room <= 0 || plan.kind != OfferKind::Play)) {
            return None;
        }
        let installed = printed(plan);
        // An install can create this turn's next income actions.
        // Keep time to take them before the account can be trashed.
        if self.shared_hard_policy()
            && plan.kind == OfferKind::Play
            && let Some(id) = plan.id
            && let Some(crate::income::AssetBank::Withdrawal { per_click, .. }) =
                crate::income::AssetBank::read(id)
            && let Some(d) = definition(id)
            && per_click > 1
            && (self.clicks - 2) * per_click + 1 < d.credits_loaded_on_rez()
            && self.credits >= cost(plan) + i64::from(id.card().cost.unwrap_or_default())
            && self.income_priority(plan, d) > self.draw_priority(self.hand.len() as i64 - 1)
        {
            return None;
        }
        let income = |a: &Offer| {
            let terms = self.quote_income(rules(a)?.refill()?, cost(a));
            (terms.draw <= 1 && terms.credits > 0).then_some(terms.credits)
        };
        // First-action operations disappear from the menu after a draw.
        // Only schedule a transaction whose credit gain we can account for.
        let first_only = |a: &Offer| rules(a).is_some_and(|d| d.requires_first_action());
        if first_only(plan)
            || plan.kind == OfferKind::Credit && self.funds_locked_install()
            || (installed.is_some_and(|p| p.kind == Kind::Operation) && income(plan).is_none())
        {
            return None;
        }
        let dest = plan.server.as_deref().unwrap_or_default();
        let ice = installed.filter(|p| p.kind == Kind::Ice);
        let fee = i64::from(ice.and_then(|p| p.cost).unwrap_or_default());
        if agendas > 0 && remote(self.server(dest)) {
            if self.clicks == 2 && ice.is_some() {
                return None;
            }
            // Drawing first can strand a funded sequence. Ask the
            // upgrade planner again with one fewer action to spend.
            if installed.is_some_and(|c| c.kind == Kind::Upgrade) {
                let later = Seat {
                    clicks: self.clicks - 1,
                    estimates: Default::default(),
                    new_server: Server::default(),
                    ..*self
                };
                if later.development_rank(plan) < self.development_rank(plan) {
                    return None;
                }
            }
        }
        // Protect against an immediate win before looking for a better
        // layer. A bonus access on its own does not make a draw unsafe.
        if self.urgent_central(dest) {
            return None;
        }

        let mut seen = Vec::new();
        let (mut played, mut spent, mut cash) = (0, 0, self.credits);
        for i in std::iter::once(best).chain(0..offers.len()) {
            let a = &offers[i];
            if i != best && (scores[i] < 4.7 || first_only(a))
                || !(a.kind == OfferKind::Play || a.kind == OfferKind::Ability && a.click_cost > 0)
                || cost(a) > cash
                || seen.contains(&a.id)
            {
                continue;
            }
            seen.push(a.id);
            spent += a.click_cost.max(1);
            cash -= cost(a);
            if a.kind == OfferKind::Play {
                played += 1;
                cash += income(a).unwrap_or(0);
            }
            if spent >= self.clicks {
                break;
            }
        }
        if plan.kind == OfferKind::Credit && spent < self.clicks {
            // A transaction absent from the current menu may become playable
            // after taking one or more credits. Reserve both the fee and play.
            for card in self.hand {
                let Some(gain) = race::transaction(card) else {
                    continue;
                };
                let fee = i64::from(printed(card)?.cost.unwrap_or_default());
                let gap = fee - self.credits;
                if gain > fee && gap > 0 && gap < self.clicks {
                    spent += gap + 1;
                    played += 1;
                    cash += gap + gain - fee;
                    break;
                }
            }
        }
        if room + played <= 0 {
            return None;
        }
        let mut reserve = fee;
        for server in &self.view.servers {
            if server.id == "archives" && !self.view.corp.discard.iter().any(agenda) {
                continue;
            }
            let cost = server.ice.iter().map(defense::fee).sum::<i64>();
            reserve = reserve.max(cost + if server.id == dest { fee } else { 0 });
        }
        let target = if agendas > 0 && self.hand.len() as i64 - played >= 3 {
            (reserve + 3).max(14)
        } else {
            reserve
        };
        spent += (target - cash).max(0);
        let refill = plan.kind == OfferKind::Play && agendas > 0 && self.hand.len() <= 3;
        let fund = self.credits < 4 && income(plan).is_none() && self.hand.len() >= 3;
        if !fund && (refill || spent < self.clicks) {
            return Some(draw);
        }

        // A cash play can make space in HQ and leave a draw as the best
        // remaining action, even below the usual savings target. With a
        // prize in HQ, only reorder paid income and keep the full rez bank.
        let reorder_income = self.shared_hard_policy()
            && agendas == 1
            && (plan.kind == OfferKind::Credit
                || rules(plan).is_some_and(|d| matches!(d.play, [Effect::Gain(_)])));
        if self.clicks <= 3
            && (agendas == 0 && (ice.is_some() || plan.kind == OfferKind::Credit) || reorder_income)
            && self.expects_draw(best, scores, reorder_income.then_some(reserve))
        {
            return Some(draw);
        }

        // A transaction can leave a previously useful action outclassed
        // by a draw. Reprice the remaining known plays after the payout.
        // An installed income ability doesn't occupy a slot in this pass.
        if agendas != 0
            || self.clicks > 3
            || room < 0
            || !offers.iter().any(|a| a.kind == OfferKind::Credit)
            || !matches!(rules(plan)?.play, [Effect::Gain(_)])
        {
            return None;
        }
        let gain = self.cash_gain(plan);
        if gain <= 0 {
            return None;
        }
        let next = Seat {
            clicks: self.clicks - 1,
            credits: self.credits + gain,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let priority = next.draw_priority(self.hand.len() as i64 - 1);
        let better = offers
            .iter()
            .filter(|a| {
                a.kind == OfferKind::Play
                    && a.card != plan.card
                    && !first_only(a)
                    && cost(a) <= next.credits
                    && a.click_cost <= next.clicks
            })
            .any(|a| next.development_rank(a) >= priority);
        (priority > next.credit_priority() && !better).then_some(draw)
    }

    /// Use the same public requirement for installation and its follow-up
    /// advances. Only discounts already active in this room are free.
    fn staging_need(&self, id: Option<PrintId>, face: &Card, site: &Server) -> i64 {
        let Some(id) = id.filter(|_| self.level == ARCHITECT) else {
            return i64::from(face.advancement.unwrap_or(5));
        };
        let discount: i64 = site
            .root_contents()
            .filter(|p| p.rezzed)
            .map(score::discount)
            .sum();
        let quoted = self
            .hand
            .iter()
            .find(|p| p.id == Some(id))
            .and_then(|p| p.advancement);
        match quoted {
            Some(need) => (need - discount).max(0),
            None if face.advancement.is_none() => 5,
            None => self.estimated_requirement(id, discount),
        }
    }

    fn agenda_install(&self, action: &Offer, face: &Card, site: &Server) -> i64 {
        let points = i64::from(face.points.unwrap_or(0));
        let needed = self.staging_need(action.id, face, site);
        if needed < self.clicks
            && needed + cost(action) <= self.credits
            && !self.blocks_same_turn_score(action)
        {
            return if near_win(&self.view.corp, points) {
                290
            } else {
                168 + points
            };
        }
        if self.opponent.is_some()
            && self.view.corp.deck > 0
            && let Some(target) = self
                .hand
                .iter()
                .find(|p| action.card.as_ref() == Some(&p.uid))
            && self.fast_from_hand(target, self.credits + self.clicks + self.start_income())
            && self.guard(self.server("hq"), self.credits).stop
        {
            return 0;
        }
        let mut rank = self
            .quiet_install(action, site)
            .unwrap_or_else(|| self.stage_agenda(action.id, face, site));
        if rank > 0
            && self.level == ARCHITECT
            && self.opponent.is_some()
            && self.view.phase == "action"
            && self.view.corp.deck > 2
            && let Some(card) = self
                .hand
                .iter()
                .find(|p| Some(&p.uid) == action.card.as_ref())
        {
            let now = schedule::Advances::early(needed, self.delayed_advances());
            let extra = rules(card).and_then(Definition::advancement_income);
            let funds = schedule::paid_advances(
                extra,
                self.bank().refund,
                self.credits - cost(action),
                0,
                now,
            )
            .unwrap_or(0);
            let relief = self.staging_relief(site, card, now, funds);
            if relief <= -0.2 && !action.id.is_some_and(|id| self.last_window(id)) {
                return 0;
            }
            if rank >= 100 {
                rank += (10. * relief).round() as i64;
            }
        }
        if (100..200).contains(&rank)
            && self.opponent.is_some()
            && let Some(first) = self
                .hand
                .iter()
                .find(|p| action.card.as_ref() == Some(&p.uid))
            && let Some(next) = self.next_score(site, first, true)
        {
            // A follow-up should only outweigh an extra point up front when
            // the pair wins. Re-evaluate the plan after the actual install.
            return rank + if next.wins { 9 } else { 3 };
        }
        rank
    }

    fn stage_agenda(&self, id: Option<PrintId>, face: &Card, site: &Server) -> i64 {
        self.stage_behind(id, face, site, defense::Layer::Current)
    }

    fn stage_behind(
        &self,
        id: Option<PrintId>,
        face: &Card,
        site: &Server,
        change: defense::Layer<'_>,
    ) -> i64 {
        let points = i64::from(face.points.unwrap_or(0));
        let needed = self.staging_need(id, face, site);
        let bare = site.ice.is_empty() && !matches!(change, defense::Layer::Outside(_));
        if bare
            && (!self.shared_hard_policy()
                || site.root_slots().is_empty()
                    && !id
                        .and_then(definition)
                        .is_some_and(|d| self.exceeds_runner_supply(d)))
        {
            return 0;
        }
        // Keep only one exposed scoring attempt. An immediate score
        // has already been considered before reaching this staging pass.
        if self
            .view
            .servers
            .iter()
            .any(|s| s.root_contents().any(agenda))
        {
            return 0;
        }
        let acceleration = self.delayed_advances();
        let now = schedule::Advances::early(needed, acceleration);
        if self.clicks <= now {
            // A fixed six-counter agenda takes two complete advancement
            // turns. Install on the last click only when the whole reserve
            // is protected. Shorter agendas can wait until their counters
            // fit in the current turn plus one scoring turn.
            if needed == 6
                && id
                    .and_then(definition)
                    .is_some_and(|d| d.requirement.is_none())
                && self.clicks == 1
                && self.credits >= 6
                && self.view.corp.deck >= 2
                && self.view.phase == "action"
            {
                let wall = self.coverage_with(site, self.credits - 6, change);
                if wall.stop {
                    return 80 + wall.tax.min(10.).round() as i64;
                }
            }
            return 0;
        }
        if self.level == ARCHITECT && self.credits == 0 && now > 0 {
            return 0;
        }
        // A fresh agenda can earn its first-advance payout this turn or
        // next, never both. The first credit must already be available.
        let refund = self.bank().refund;
        let extra = id
            .filter(|_| self.shared_hard_policy())
            .and_then(definition)
            .and_then(Definition::advancement_income);
        let funds = schedule::paid_advances(extra, refund, self.credits, 0, now).unwrap_or(0);

        let route = self.coverage_with(site, funds, change);
        let mut guard = if route.stop {
            route
        } else {
            self.scoring_guard(site, route, funds)
        };
        if bare {
            // Never expose an open root on the strength of a tax alone
            // if three setup clicks and a normal run already pay it.
            let Some(target) = self.hand.iter().find(|p| p.id == id) else {
                return 0;
            };
            let mut staged = target.clone();
            staged.counters.advancement += now;
            let Some(print) = id else {
                return 0;
            };
            let denied = rules(target).is_some_and(|d| self.exceeds_runner_supply(d));
            if let Some(mut due) = self.contest_quote(
                site,
                guard,
                print,
                (funds - guard.paid).max(0),
                staged.counters.advancement,
            ) {
                let income = self.successful_run_income(&site.id).min(due.credits);
                due.credits -= income;
                if (!denied && self.funds_contest(site, guard, 3, print, due))
                    || self.funded_reveal_risk(
                        site,
                        change,
                        funds,
                        0,
                        &staged,
                        horizon::Grant::OnSuccess(income),
                    ) >= 1. / 3.
                {
                    return 0;
                }
            }
            guard.stop |= denied;
        }
        let hard = self.level == ARCHITECT;
        // Mandatory encounter clicks can make even a cheap route
        // impossible. Keep this separate from the cost of the first pass.
        if !guard.stop
            && guard.tax >= 1.3
            && let Some(id) = id
            && self.stops_by_clicks(site, change, id, funds)
        {
            guard.stop = true;
        }
        if hard
            && self.opponent.is_some()
            && self.view.phase == "action"
            && let Some(id) = id
            && self.exposes_score_behind(id, site, change, guard, funds)
        {
            let later = needed - now;
            let payments = schedule::Advances::finishing(later, acceleration).actions;
            if self.clicks == now + 1
                && funds - guard.paid + refund >= payments
                && self.last_window(id)
            {
                return 50 + 6 * points + (1.3 * guard.tax.min(12.)).round() as i64;
            }
            return 0;
        }
        let tax = if hard && guard.stop { 9. } else { guard.tax };
        if tax < 1.3 {
            return 0;
        }
        let minimum = if hard {
            13.min(self.view.runner.credits + 4) as f64
        } else if self.level == APPRENTICE {
            1.3
        } else {
            5.
        };
        let finale = self
            .view
            .heist
            .as_ref()
            .is_some_and(|raid| raid.job == trace7_rules::observation::HeistJob::Hq);
        let corp = &self.view.corp;
        // A finale begins with a rig. NBN needs enough R&D for several
        // attempts if its taxing ice cannot stop a funded Runner outright.
        let reserve = if finale && corp.identity.is_some_and(|id| id.card().faction == "nbn") {
            6 + 3 * (corp.goal - corp.points)
        } else {
            6
        };
        let split = finale
            && self.hand.iter().filter(agenda).count() >= 2
            && self.hand.len()
                <= if self.installed_accesses("hq") > 1. {
                    5
                } else {
                    3
                }
            && tax >= 2.
            && self.guard(self.server("hq"), funds).tax < self.view.runner.credits as f64;
        let narrow = !guard.stop && tax < minimum && corp.deck >= reserve && !split;
        if narrow && !self.relieves_hq(id, tax, funds, now) {
            return id
                .filter(|_| hard && matches!(change, defense::Layer::Current))
                .and_then(|id| self.pressure_install(id, site, guard, funds, now))
                .unwrap_or_default();
        }
        let later = needed - now;
        let next_actions = schedule::Advances::finishing(later, acceleration).actions;
        // A spare click on either side of the intervening Runner turn
        // can fund the first advance. Rezzing ice must be funded earlier.
        let spare = (self.clicks - 1 - now) + (3 - next_actions);
        let bank = funds - guard.paid + spare;
        let deferred = if now == 0 && bank > 0 { refund } else { 0 };
        let short = hard
            && if extra.is_some() && next_actions == later {
                schedule::paid_advances(extra, refund, bank, now, needed).is_none()
            } else {
                bank + deferred < next_actions
            };
        if short {
            if narrow {
                return 0;
            }
            // When HQ is about to concede the game, forcing another run
            // can be preferable even if a complete score needs more cash.
            if self.opponent.is_none() {
                return 0;
            }
            if self.view.corp.deck >= 6 && self.hand.iter().filter(agenda).count() < 3 {
                let (hit, win) = self.hq_risk(None, self.installed_accesses("hq") as usize);
                if win == 0. && hit < 0.5
                    || self
                        .coverage_after(self.server("hq"), self.credits, None)
                        .stop
                {
                    return 0;
                }
            }
        }
        // A payout only influences staging on Hard, where it replaces
        // the points bonus while short of funds. Otherwise ties respect
        // hand order, irrespective of the agenda's scoring payout.
        let reward = if !hard {
            0
        } else {
            let income = self.credits < 10
                && id.is_some_and(|id| {
                    trace7_rules::cards::effects(id, trace7_rules::cards::Event::Scored)
                        .any(|e| e.credit_gain().is_some_and(|n| n > 0))
                });
            let points_bonus = if income { 10 } else { (points * 9 + 1) / 2 };
            if near_win(&self.view.corp, points) {
                points_bonus + 14
            } else {
                points_bonus + id.map_or(0, |id| self.score_setup(id))
            }
        };
        let base = if hard {
            100
        } else if self.level == APPRENTICE {
            57
        } else {
            77
        };
        let remove_winner = hard
            && self.opponent.is_some()
            && guard.stop
            && id
                .and_then(|p| prizes::prize(p, false))
                .is_some_and(|value| near_win(&self.view.runner, value as i64));
        base + (tax.min(12.) * 1.3).round() as i64 + reward + i64::from(remove_winner)
            - if short { 32 } else { 0 }
    }

    pub(super) fn corp_play(&self, action: &Offer, face: &Card, d: &Definition) -> i64 {
        if let Some(rank) = self.joint_income_rank(action) {
            return rank;
        }
        if let Some(value) = self.tagged_board_value(d, cost(action), action.click_cost.max(1)) {
            return value;
        }
        if let Some((publicity, removal)) = self.publicity_or_displacement(d) {
            return publicity.min(removal).min(85);
        }
        if let Some((_, gain)) = self.credit_click_trade(d, self.credits - cost(action)) {
            return 65 + 5 * (gain - cost(action));
        }
        let name = action.server.as_deref().unwrap_or_default();
        let target = self.server(name);
        let root = target.root_slots();
        let runner = &self.view.runner;
        let grip = runner.hand_size as i64;
        if matches!(face.kind, Kind::Asset | Kind::Upgrade)
            && let Some(rank) = self.pair_local_discount(action, d, target)
        {
            return rank;
        }
        if face.kind == Kind::Upgrade
            && let Some(rank) = self.local_defense(action, d, target)
        {
            return rank;
        }
        if face.kind == Kind::Asset
            && self.level == ARCHITECT
            && self.opponent.is_some()
            && let Some(bonus) = crate::income::start_bonus(d)
        {
            let copies = self
                .view
                .servers
                .iter()
                .flat_map(Server::root_contents)
                .any(|p| p.id == action.id);
            return if !root.is_empty()
                || !target.ice.is_empty()
                || copies && face.unique
                || !bonus.available(true, self.view.corp.deck)
            {
                0
            } else if bonus.returns {
                if self.credits <= 8 { 67 } else { 43 }
            } else if bonus.credits > 0 && self.credits < 12 && !copies {
                100
            } else if bonus.draw > 0 {
                80
            } else {
                50
            };
        }
        if let Some(rank) = self.buy_bank(action, target, d) {
            return rank;
        }
        match face.kind {
            Kind::Asset if name.starts_with("host/") && campaign(action) => {
                let host = name.trim_start_matches("host/");
                if self
                    .view
                    .servers
                    .iter()
                    .flat_map(Server::root_contents)
                    .any(|p| {
                        p.uid == host
                            && rules(p).is_some_and(|d| {
                                d.modifiers.iter().any(
                                |m| matches!(m,Modifier::HostAssets{discount,..} if *discount>0),
                            )
                            })
                    })
                {
                    94
                } else {
                    51
                }
            }
            Kind::Operation
                if self.level == ARCHITECT
                    && self.opponent.is_some()
                    && crate::income::tag_transfer(d, runner.tags, runner.credits)
                        .is_some_and(|(_, take)| take >= 4 && take > cost(action)) =>
            {
                80
            }
            Kind::Operation if remotes::remote_income(d) => self.collect_remote_income(),
            Kind::Operation => {
                if self.level == ARCHITECT
                    && let Some(n) = action.denied_runner_clicks
                {
                    return self.click_denial(action, n);
                }
                if let Some(debit) = crate::income::debit(d) {
                    let (loss, gain) = debit.quote(runner.credits, runner.effective_tags());
                    return self.debit_value(loss, gain, cost(action));
                }
                if let Some(rank) = self
                    .retrieval_rank(action, d)
                    .or_else(|| self.batch_install_rank(action, d))
                    .or_else(|| self.ice_grant(d, None, cost(action)))
                {
                    return rank;
                }
                if let Some(clicks) = d.ai.iter().find_map(|hint| match hint {
                    Hint::ClicksUnlessGripTrash(n) => Some(i64::from(*n)),
                    _ => None,
                }) {
                    return if grip == 0 { 60 * clicks } else { 50 };
                }
                if let Some(rank) = self.terminal_trace_priority(action) {
                    return rank;
                }
                if face.has_subtype("terminal")
                    && d.play.iter().any(|e| matches!(e, Effect::Tag(_)))
                {
                    // The terminal operation ends this turn. Use earlier
                    // clicks to fund it, then force a response before the
                    // Runner can spend their next turn on other plans.
                    return if self.clicks == action.click_cost.max(1) {
                        190
                    } else {
                        0
                    };
                }
                if swaps_scores(d) {
                    return if self.score_exchange().is_some() {
                        340
                    } else {
                        0
                    };
                }
                // A routine tag trace needs both the play cost and
                // a bid we will actually make. Tactical wins precede
                // ordinary ranks and may override the bid ceiling.
                if let Some(trace) = d.trace.filter(|t| t.single_tag()) {
                    let bid = self.trace_boost_needed(i64::from(trace.base));
                    if bid > self.trace_limit() || bid > self.credits - cost(action) {
                        return 0;
                    }
                }
                let hit = self.strike(action, d, runner.tags);
                // The damage planner gets first choice of a funded
                // lethal pair. Keep a single hit for that window if
                // the Runner has time and room to refill.
                if self.level == ARCHITECT
                    && fixed_tag_hit(d)
                    && hit.damage <= grip
                    && runner.deck > 0
                    && runner.limit >= hit.damage
                    && self.view.corp.deck > 3
                    && !self.score_after_hit(action, hit.damage, hit.tags)
                {
                    return 10;
                }
                if self.level == ARCHITECT
                    && self.opponent.is_some()
                    && hit.tags < 0
                    && hit.damage <= grip
                    && (runner.tags == 1
                        || self.practice
                            && runner.tags > 1
                            && d.tag_cost_damage().is_some_and(|n| n >= 3)
                            && self.available_tag_hit(runner.tags, action.id))
                    && !self.forced_rebuild(action, hit.damage)
                    && !self.score_after_hit(action, hit.damage, hit.tags)
                {
                    return 0;
                }
                // An unaffordable trace is not a live tag source. Its
                // value comes from the follow-up, not the trace alone.
                if d.trace.is_some()
                    && hit.tags > 0
                    && !self.tag_payoffs()
                    && runner.tags == 0
                    && self.own.is_none()
                    && self
                        .hand
                        .iter()
                        .filter_map(rules)
                        .any(|d| d.play.iter().any(|e| matches!(e, Effect::Damage(..))))
                {
                    return 0;
                }
                if hit.damage > grip {
                    return 345;
                }
                if let Some(amount) = d.play.iter().find_map(|e| match e {
                    Effect::AdvancePrevious(n) => Some(i64::from(*n)),
                    _ => None,
                }) {
                    // A placement still saves a click and a credit when it
                    // cannot complete the score in the current action phase.
                    return if self
                        .view
                        .servers
                        .iter()
                        .flat_map(Server::root_contents)
                        .any(|p| agenda(p) && !p.installed_this_turn && left(p) >= amount)
                    {
                        220
                    } else {
                        0
                    };
                }
                if d.play.contains(&Effect::TrashProgramOrHardware) {
                    return if self.view.rig.is_empty() { 0 } else { 100 };
                }
                // The Runner can replace one lost card in one click.
                // Keep a small hit for the lethal planner unless an earlier
                // tactical line could choose which card to remove.
                if self.practice && self.level == ARCHITECT {
                    if single_net_hit(d) {
                        return self.net_pressure(action);
                    }
                    if let Some(terms) = d.timing.preventable_damage {
                        // A legal response that would flatline the Runner
                        // forces the buyout. Value the drain even when
                        // the lethal planner correctly finds no forced win.
                        let (amount, shield) = self.damage_offer_hit(terms);
                        return if !self.flatline_blocked()
                            && grip + shield < amount
                            && i64::from(terms.credits) > cost(action)
                        {
                            // Prefer income when the buyout leaves us unable to defend.
                            if self.credits - cost(action) + self.clicks - action.click_cost.max(1)
                                < 2
                            {
                                80
                            } else {
                                120
                            }
                        } else {
                            0
                        };
                    }
                }
                if action.id.is_some_and(|id| self.bank_trace(id)) {
                    return 0;
                }
                if hit.damage > 0 && (hit.damage >= 3 || grip - hit.damage < 2) {
                    return 143;
                }
                if let Some(avoid) = tag_offer(d) {
                    return self.tag_offer_priority(action, avoid);
                }
                if action.click_cost > 1 && matches!(d.play, [Effect::Tag(_)]) {
                    return self.tag_setup_priority();
                }
                if hit.tags > 0 && (self.clicks > 1 || hit.tags > 1) {
                    return 111;
                }
                if hit.damage > 0 {
                    return 83;
                }
                if let Some(trace) = d.trace
                    && self.credits - cost(action) >= self.trace_boost_needed(i64::from(trace.base))
                {
                    return 99;
                }
                if let Some(value) = self.current_denial(action, cost(action)) {
                    return value;
                }
                // A Current can take a click from the first basic run
                // each turn. Event runs still get through, so keep the
                // money for ice and don't replace our own active Current.
                if self.level == ARCHITECT
                    && face.has_subtype("current")
                    && self.view.corp.active_current.is_none()
                    && d.modifiers
                        .iter()
                        .any(|m| matches!(m, Modifier::FirstBasicRunClicks(1..)))
                {
                    let left = self.credits - cost(action);
                    if left >= 3 && !self.breaks_reserve(left, None) {
                        return if runner.active_current.is_some() {
                            95
                        } else {
                            72
                        };
                    }
                }
                if income(d) && self.credits < 5 { 93 } else { 0 }
            }
            Kind::Agenda
                if root.iter().all(|q| {
                    printed(q).is_some_and(|c| c.kind == Kind::Upgrade || c.has_subtype("ambush"))
                }) =>
            {
                self.agenda_install(action, face, target)
            }
            Kind::Agenda
                if self.level == ARCHITECT
                    && !target.ice.is_empty()
                    && (self.credits >= 10 || self.can_retire_bank(action, target))
                    && root.iter().all(|p| {
                        printed(p).is_some_and(|c| c.kind == Kind::Upgrade)
                            || !p.rezzed && printed(p).is_some_and(|c| c.kind == Kind::Asset)
                            || rules(p).is_some_and(income)
                            || self.redundant_income(p)
                    }) =>
            {
                // Prefer a vacant scoring remote but retire a replaceable
                // income asset when otherwise wasting a funded guard.
                self.agenda_install(action, face, target).saturating_sub(10)
            }
            Kind::Ice => {
                // Horizon searches also score synthetic offers. Only
                // reuse a menu price for that exact observed action.
                let score = match self
                    .view
                    .offers
                    .iter()
                    .position(|a| std::ptr::eq(a, action))
                {
                    Some(i) => self.quoted_ice(i, face),
                    None => self.ice_install(action, face, target),
                };
                (10. * score).round() as i64
            }
            Kind::Asset
                if self.level == ARCHITECT
                    && self.opponent.is_some()
                    && name == "new"
                    && action
                        .id
                        .is_some_and(|id| Self::observer_trash_hit(id, true) > 0) =>
            {
                if face.unique
                    && self
                        .view
                        .servers
                        .iter()
                        .flat_map(Server::root_contents)
                        .any(|p| p.id == action.id)
                {
                    0
                } else if self.credits >= i64::from(face.cost.unwrap_or_default()) + 4 {
                    110
                } else {
                    50
                }
            }
            Kind::Asset if root.is_empty() && !target.ice.is_empty() && self.expand_remotes() => {
                let duplicate = self
                    .view
                    .servers
                    .iter()
                    .flat_map(Server::root_contents)
                    .any(|p| p.id == action.id);
                (if self.cash_out_after_install() {
                    97
                } else {
                    91
                }) - i64::from(duplicate && self.opponent.is_some())
            }
            Kind::Asset
                if self.level == ARCHITECT
                    && self.opponent.is_some()
                    && target.ice.is_empty()
                    && target.root_slots().is_empty()
                    && !self
                        .view
                        .servers
                        .iter()
                        .flat_map(Server::root_contents)
                        .any(|p| p.id == action.id)
                    && (self.tempo_asset(d)
                        || self.scoring_asset(action.id, d)
                        || end_with_tag(d)
                        || trap_fee(d).is_some()) =>
            {
                if end_with_tag(d) {
                    if self.view.runner.tags > 0 || self.tag_payoffs() {
                        80
                    } else {
                        0
                    }
                } else if let Some(fee) = trap_fee(d) {
                    if self.credits - cost(action) >= fee && self.tag_payoffs() {
                        34
                    } else {
                        0
                    }
                } else if self.swarm_asset(action, target, d) {
                    80
                } else if self.credits <= 8 {
                    67
                } else {
                    43
                }
            }
            Kind::Asset if self.swarm_asset(action, target, d) => 80,
            Kind::Asset if self.exposed_income(target, d) => 0,
            // Unlike click abilities, start-of-turn income from a second
            // non-unique copy adds to the first without competing for clicks.
            Kind::Asset
                if self.level == ARCHITECT
                    && self.practice
                    && self.view.phase == "action"
                    && name == "new"
                    && (self.optional_refill(d).unwrap_or_default() > 0
                        || d.start_income(trace7_rules::cards::economy::start::Counts {
                            hq: self.view.corp.hand_size.saturating_sub(1),
                            grip: runner.hand_size,
                            hosted: d.credits_loaded_on_rez(),
                        }) > 0)
                    && (!face.unique
                        || !self
                            .view
                            .servers
                            .iter()
                            .flat_map(Server::root_contents)
                            .any(|p| p.id == action.id)) =>
            {
                71
            }
            Kind::Asset
                if root.is_empty()
                    && (income(d)
                        || discounts_ice(d)
                        || recycle::capacity(d).is_some()
                        || action.id.is_some_and(|id| {
                            trace7_rules::cards::effects(id, trace7_rules::cards::Event::TurnEnded)
                                .any(|e| matches!(e, Effect::Tag(1..)))
                        })) =>
            {
                if !target.ice.is_empty()
                    || self
                        .view
                        .servers
                        .iter()
                        .flat_map(Server::root_contents)
                        .any(|p| p.id == action.id)
                {
                    return 0;
                }
                if campaign(action) {
                    71
                } else if self.credits <= 8 {
                    67
                } else {
                    43
                }
            }
            Kind::Asset
                if root
                    .iter()
                    .all(|p| printed(p).is_some_and(|c| c.kind == Kind::Upgrade)) =>
            {
                self.install_decoy(action, target)
            }
            Kind::Upgrade => {
                if target.root_contents().any(|p| p.id == action.id)
                    || face.unique
                        && self
                            .view
                            .servers
                            .iter()
                            .flat_map(Server::root_contents)
                            .any(|p| p.id == action.id)
                {
                    return 0;
                }
                if let Some(rank) = self.contested_upgrade(action, d, target) {
                    return rank;
                }
                if purge::purge_upgrade(d) {
                    let central = name == "rd" || name == "hq" && self.hand.iter().any(agenda);
                    let scoring = remote(target)
                        && (!target.ice.is_empty() || target.root_contents().any(agenda));
                    return if scoring || central { 50 } else { 20 };
                }
                match face.id.as_str() {
                    "flagship" | "the_red_room" => {
                        if name == "rd" {
                            78
                        } else {
                            50
                        }
                    }
                    _ if !remote(target) || target.ice.is_empty() => 0,
                    "manegarm_skunkworks" => 67,
                    "anoetic_void" => 81,
                    _ => 35,
                }
            }
            _ => 0,
        }
    }

    pub(super) fn rez(&self, action: &Offer) -> i64 {
        if printed(action).is_none_or(|p| p.kind != Kind::Ice) {
            return self.root_rez(action);
        }
        self.ice_rez(action)
    }
}
