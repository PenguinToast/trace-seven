//! Differentiate damage taken during access from retaliation after a steal.
//! Victory prevents retaliation. It cannot undo a hit taken before the steal.
use super::*;
use trace7_rules::cards::preventable_damage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Danger {
    Access,
    Steal,
}

impl Seat<'_> {
    pub(crate) fn central_danger(&self, server: &str, grip: i64) -> Option<Danger> {
        self.central_loss(server, grip, self.view.corp.credits, false)
    }

    pub(super) fn central_loss(
        &self,
        server: &str,
        grip: i64,
        bank: i64,
        include_price: bool,
    ) -> Option<Danger> {
        if !matches!(server, "rd" | "hq") || self.view.runner.deck == 0 {
            return None;
        }
        let list = self.opponent?;
        let c = &self.view.corp;
        let r = &self.view.runner;
        let mut risk = None;
        let identity = crate::tolls::retaliation(c.active_identity, 0);
        let taxes = self.taxes_with_local(Default::default());
        for &id in list.keys() {
            if self.memory.knowledge.copies(Some(list), id) == 0 {
                continue;
            }
            let Some(d) = definition(id) else { continue };
            if let Some(hit) = d.ambush(AccessSite::pile(server))
                && let Some(raw) = hit.affordable_damage(bank, 0)
                && raw > grip
                && raw - self.access_shield(hit.kind(), raw) > grip
                && self.reachable_on_breach(server, id) != Some(false)
            {
                return Some(Danger::Access);
            }
            if id.card().kind != Kind::Agenda
                || near_win(r, taxes.steal_points(id, AccessSite::pile(server), false))
            {
                continue;
            }
            let scored = c.scored.iter().filter(|copy| copy.id == Some(id)).count();
            let damage = identity + crate::tolls::retaliation(Some(id), scored);
            let fee = if include_price {
                crate::prizes::steal_cards(d)
            } else {
                0
            };
            if damage as i64 + fee > grip && self.reachable_on_breach(server, id) != Some(false) {
                risk = Some(Danger::Steal);
            }
        }
        risk
    }

    /// The public counters and the same three clicks must fund the
    /// missing advances, rez and activation. Never guess a hidden print.
    fn activated_hit(&self, p: &Seen) -> Option<i64> {
        self.activated_cost(p, self.view.corp.credits)
            .map(|(hit, _)| hit)
    }

    pub(crate) fn activated_cost(&self, p: &Seen, bank: i64) -> Option<(i64, i64)> {
        let id = p
            .print()
            .or_else(|| self.memory.knowledge.known_root(&p.uid))?;
        self.activation_on(p, id, bank)
    }

    fn activation_on(&self, p: &Seen, id: PrintId, bank: i64) -> Option<(i64, i64)> {
        let hit = self.root_attack(p, id)?;
        let spare = 3 - hit.clicks;
        let reserve = (hit.price - self.start_income() - spare).max(0);
        (spare >= 0 && reserve <= bank).then_some((hit.damage, reserve))
    }

    fn root_attack(&self, p: &Seen, id: PrintId) -> Option<crate::tactics::Attack<()>> {
        if p.suppressed || self.view.corp.deck == 0 {
            return None;
        }
        let d = definition(id)?;
        d.abilities.iter().find_map(|a| {
            let hit = crate::tactics::Charged::hit(a, p.counters.advancement)?;
            let rez = if p.rezzed {
                0
            } else {
                i64::from(id.card().cost?)
            };
            Some(crate::tactics::Attack {
                first: (),
                clicks: hit.clicks,
                price: hit.advances + rez,
                damage: hit.damage,
            })
        })
    }

    /// An operation and a charged root can share a turn only if their
    /// costs jointly fit. Income and the Runner's shield each apply once.
    fn lethal_with_roots(&self, grip: i64, cash: i64, clicks: i64, net: i64) -> bool {
        let raw = self.start_damage() + net;
        if raw > grip && raw - self.net_guard(raw) > grip {
            return true;
        }
        if clicks == 0 {
            return false;
        }
        let hits: Vec<_> = self
            .view
            .servers
            .iter()
            .flat_map(Server::root_contents)
            .filter_map(|p| {
                let id = p
                    .print()
                    .or_else(|| self.memory.knowledge.known_root(&p.uid))?;
                self.root_attack(p, id)
            })
            .filter(|hit| hit.clicks <= clicks)
            .collect();
        !hits.is_empty()
            && self
                .finish_net(
                    &hits,
                    grip,
                    clicks,
                    cash + self.start_income(),
                    Some(()),
                    raw,
                )
                .is_some()
    }

    /// Keep the same public position but never lend the Runner pool
    /// credits already spent on entry, a steal, or tag removal.
    pub(super) fn with_defense_bank<T>(&self, cash: i64, quote: impl FnOnce(&Seat<'_>) -> T) -> T {
        if self.credits == cash
            || !self
                .rig()
                .any(|p| rules(p).is_some_and(|d| d.prevention.is_some()))
        {
            return quote(self);
        }
        quote(&Seat {
            credits: cash,
            estimates: Default::default(),
            new_server: Default::default(),
            ..*self
        })
    }

    /// The last actions after a payment can refill grip or buy
    /// prevention, never both with the same click. Try the all-draw
    /// line first. Only price wage alternatives if a defense is live.
    pub(super) fn recovery_risk(
        &self,
        grip: i64,
        cash: i64,
        clicks: i64,
        drawn: i64,
        quote: impl Fn(&Seat<'_>, i64) -> f64,
    ) -> f64 {
        let clicks = clicks.clamp(0, 16);
        let check = |draw, cash| {
            let hand = (grip + self.draws_after(draw, drawn)).min(self.view.runner.limit);
            self.with_defense_bank(cash, |s| quote(s, hand))
        };
        let mut risk = check(clicks, cash);
        if risk > 0.
            && clicks > 0
            && self
                .rig()
                .any(|p| rules(p).is_some_and(|d| d.prevention.is_some()))
        {
            for draw in (0..clicks).rev() {
                risk = risk.min(check(draw, self.rebuild_cash(cash, clicks - draw, 0)));
                if risk == 0. {
                    break;
                }
            }
        }
        risk
    }

    pub(super) fn net_exposed(&self, grip: i64, ran: bool) -> bool {
        self.net_exposed_at(grip, ran, self.view.corp.credits)
    }

    pub(super) fn net_exposed_at(&self, grip: i64, ran: bool, bank: i64) -> bool {
        if self.flatline_blocked() {
            return false;
        }
        let grip = grip - self.turn_end_hit();
        if grip < 0 {
            return true;
        }
        self.lethal_with_roots(grip, bank, 3, 0)
            || ran && self.possible_net_reply(grip, bank, false, |_| true)
    }

    /// Chance of a next-turn net hit lethal after a blind breach.
    /// Public clocks and known paid hits are executable. A run-only
    /// operation also has to be in HQ or the mandatory draw.
    pub(super) fn reply_chance(&self, grip: i64, bank: i64) -> f64 {
        let left = grip - self.turn_end_hit();
        if left < 0 {
            return 1.;
        }
        let c = &self.view.corp;
        if self.lethal_with_roots(left, bank, 3, 0) {
            return 1.;
        }
        if c.deck == 0 {
            return 0.;
        }
        let Some(list) = self.opponent else {
            return 0.;
        };
        let k = &self.memory.knowledge;
        let draws =
            c.hand_size.saturating_sub(k.known_hq().count()) + usize::from(k.top().is_none());
        let mut copies = 0;
        if self.possible_net_reply(left, bank, false, |id| {
            let known = k.known_after_draw().any(|p| p == id);
            if !known {
                copies += k.unlocated(list, id).unwrap_or_default();
            }
            known
        }) {
            return 1.;
        }
        if draws == 0 || copies == 0 {
            return 0.;
        }
        let size = list
            .keys()
            .map(|&id| k.unlocated(list, id).unwrap_or_default())
            .sum();
        let mut pool = crate::plans::window::Chances::new(size);
        pool.add(copies, draws);
        pool.hit()
    }

    /// One more card can fund the complete steal of a damaging agenda
    /// and leave cover for a reply. Only defer a blind, repeatable
    /// multiaccess. Evaluate a single face, not the sum of worst cases.
    pub(crate) fn prepare_blind_steal(&self, index: usize) -> Option<usize> {
        use super::access::{Breach, Funding, Outcome};
        let v = self.view;
        let offer = &v.offers[index];
        if self.corp()
            || self.clicks != 1
            || offer.kind != OfferKind::Run
            || near_win(&v.runner, 3)
            || near_win(&v.corp, 3)
        {
            return None;
        }
        let list = self.opponent?;
        let name = offer.server.as_deref()?;
        let known = &self.memory.knowledge;
        let blind = match name {
            "rd" => v.corp.deck > 1 && known.depths().iter().all(Option::is_none),
            "hq" => v.corp.hand_size > 1 && known.known_hq().next().is_none(),
            _ => false,
        };
        let grip = self.hand.len() as i64;
        let refill = self.grip_after_draws(grip, 1);
        if !blind
            || grip >= refill
            || self.breach_bonus(name, true) == 0
            || self.breach_reward(name).is_some()
            || !self.net_exposed(0, true)
        {
            return None;
        }
        let site = self.server(name);
        if !site.ice.is_empty() || !site.root_slots().is_empty() || !self.arrival_succeeds(name) {
            return None;
        }
        let draw = v
            .offers
            .iter()
            .position(|a| a.kind == OfferKind::Draw && !a.secondary)?;
        let cover = self.access_cover(name, 0);
        for &id in list.keys() {
            if id.card().kind != Kind::Agenda
                || id.card().points.unwrap_or_default() < 2
                || known.unlocated(list, id).unwrap_or_default() == 0
            {
                continue;
            }
            let card = Seen {
                id: Some(id),
                ..Default::default()
            };
            let safe = |cards| {
                let funds = Funding {
                    cards: cards + cover,
                    cash: self.credits - cost(offer),
                    temporary: v.corp.bad_pub,
                    ..Default::default()
                };
                let mut b = Breach::start(self, funds, 0);
                b.visit(self, site, &card, false) == Some(Outcome::Steal)
                    && !self.net_exposed(b.funds.cards, true)
            };
            if !safe(grip) && safe(refill) {
                return Some(draw);
            }
        }
        None
    }

    /// Maximum end-of-turn grip from remaining basic draws. All voluntary
    /// costs use the same draw limits both before and after payment.
    pub(super) fn grip_after_draws(&self, grip: i64, clicks: i64) -> i64 {
        (grip + self.available_draws(clicks)).min(self.view.runner.limit)
    }

    /// Before discard, even an over-limit grip can absorb damage.
    pub(super) fn available_draws(&self, clicks: i64) -> i64 {
        let r = &self.view.runner;
        self.basic_cards(clicks)
            .min(r.draw_limit.map_or(r.deck, |n| n as i64))
    }

    /// The approach may have spent both stack cards and part of this
    /// turn's draw allowance. Never take them again to fund recovery.
    pub(super) fn draws_after(&self, clicks: i64, drawn: i64) -> i64 {
        let r = &self.view.runner;
        self.available_draws(clicks)
            .min(r.deck.saturating_sub(drawn).max(0))
            .min(r.draw_limit.map_or(i64::MAX, |n| (n as i64 - drawn).max(0)))
    }

    /// A survivable ambush can leave no time to recover from a known
    /// activated threat. Leave urgent scoring contests to the race policy.
    pub(super) fn ambush_reply(&self, site: &Server, grip: i64, clicks: i64, bank: i64) -> bool {
        let r = &self.view.runner;
        if !site.id.starts_with("remote") || self.flatline_blocked() {
            return false;
        }
        if clicks == 0 && !self.corp_match_point() && self.trap_tag_reply(site, grip, bank) {
            return true;
        }
        if near_win(r, 3) || near_win(&self.view.corp, 3) {
            return false;
        }
        self.view
            .servers
            .iter()
            .flat_map(Server::root_contents)
            .filter_map(|p| self.activated_cost(p, bank))
            .any(|(hit, reserve)| {
                let need = self.ambush_buffer_at(site, bank - reserve);
                need > 0
                    && need <= grip
                    && hit - self.net_guard(hit) > self.grip_after_draws(grip - need, clicks)
            })
    }

    /// A start-of-turn hit can precede either a score or an activation.
    /// For the final draw clicks only, an advanced unknown may carry a
    /// still-unaccounted paid ability. Never add a score and activation
    /// on the same card or treat a speculative print as an access target.
    pub(super) fn root_reply_reserve(&self, capacity: i64) -> i64 {
        let start = self.start_damage();
        let mut activated = 0;
        let knowledge = &self.memory.knowledge;
        for site in self
            .view
            .servers
            .iter()
            .filter(|s| s.id.starts_with("remote"))
        {
            for p in site.root_contents() {
                if p.print().or_else(|| knowledge.known_root(&p.uid)).is_some() {
                    activated = activated.max(self.activated_hit(p).unwrap_or_default());
                } else if p.counters.advancement >= 2
                    && self.unknown_prize(p)
                    && let Some(list) = self.opponent
                {
                    for &id in list.keys() {
                        if id.card().kind == Kind::Asset
                            && let Some((hit, _)) =
                                self.activation_on(p, id, self.view.corp.credits)
                            && knowledge.unlocated(list, id).unwrap_or_default() > 0
                        {
                            activated = activated.max(hit);
                        }
                    }
                }
            }
        }
        let raw = start + activated;
        let score = if start > 0 && self.view.corp.deck > 0 {
            start - self.net_guard(start) + self.score_exposure()
        } else {
            0
        };
        let end = self.turn_end_hit();
        [end + score, end + raw - self.net_guard(raw)]
            .into_iter()
            .filter(|&hit| hit <= capacity)
            .max()
            .unwrap_or_default()
    }

    /// Do not spend the remaining draw capacity after a nonwinning
    /// attack. A stopped run still enables a previous-run operation.
    pub(super) fn defend_net_reply(&self) -> Option<usize> {
        if let Some(i) = self.pressure(true) {
            return Some(i);
        }
        let r = &self.view.runner;
        let hand = self.hand.len() as i64;
        if hand >= r.limit || r.deck == 0 || r.draw_limit == Some(0) {
            return None;
        }
        let ran = self.memory.runs.attempts() > 0 || r.successful_run;
        let reach = |clicks| self.grip_after_draws(hand, clicks);
        let now = reach(self.clicks);
        let later = reach(self.clicks - 1);
        if later >= now || self.flatline_blocked() {
            return None;
        }
        if later >= self.root_reply_reserve(now)
            && (!self.net_exposed(later, ran) || self.net_exposed(now, ran))
        {
            return None;
        }
        self.view
            .offers
            .iter()
            .position(|o| o.kind == OfferKind::Draw && !o.early_answer)
    }

    /// A breach can cost grip and authorize operations that deal net damage
    /// next turn. Share the Corp's credits across the access and follow-up.
    /// Use a possible pair to build reserves, never to veto a winning run.
    pub(in crate::runner) fn draw_for_response(&self, grip: i64) -> bool {
        self.net_reply(grip, true)
    }

    /// After a run the access cost is already paid. Require evidence
    /// for a second copy before diverting the last defensive click.
    pub(super) fn net_reply(&self, grip: i64, before_access: bool) -> bool {
        self.possible_net_reply(grip, self.view.corp.credits, before_access, |_| true)
    }

    fn possible_net_reply(
        &self,
        grip: i64,
        cash: i64,
        before_access: bool,
        mut accept: impl FnMut(PrintId) -> bool,
    ) -> bool {
        use trace7_rules::cards::behavior::Damage;
        use trace7_rules::play::{PlayForecast, Requirements};
        let Some(list) = self.opponent else {
            return false;
        };
        let c = &self.view.corp;
        let r = &self.view.runner;
        if c.deck == 0 || self.flatline_blocked() {
            return false;
        }
        let play = PlayForecast::after_success(c.points.max(r.points)).with_tags(r, r.tags);
        list.keys().any(|&id| {
            if id.card().kind != Kind::Operation {
                return false;
            }
            let Some(d) = definition(id) else {
                return false;
            };
            let [Effect::Damage(Damage::Net, n)] = d.play else {
                return false;
            };
            if !d.requires_previous_run() || play.requirements(d) != Requirements::Met {
                return false;
            }
            let fee = i64::from(id.card().cost.unwrap_or_default());
            let actions = i64::from(trace7_rules::printed_play_clicks(id));
            let known = &self.memory.knowledge;
            let pair = before_access
                || known
                    .known_hq()
                    .chain(known.top())
                    .filter(|&other| other == id)
                    .take(2)
                    .count()
                    >= 2;
            let copies = self.incoming_copies(id).min(if pair { 2 } else { 1 });
            (1..=copies).rev().any(|count| {
                let left = 3 - count * actions;
                let bank = cash - (count * fee - left - self.start_income()).max(0);
                if left < 0 || bank < 0 {
                    return false;
                }
                let net = i64::from(*n) * count;
                let reserve =
                    grip - (net - self.net_guard(i64::from(*n))).max(0) - self.start_damage();
                self.lethal_with_roots(grip, cash - count * fee, left, net)
                    || before_access
                        && (self.central_loss("rd", reserve, bank, true).is_some()
                            || c.hand_size > 0
                                && self.central_loss("hq", reserve, bank, true).is_some())
            }) && accept(id)
        })
    }
}

mod grinder;
mod response;
mod survival;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::position;
    use trace7_rules::{Side::Runner, id};

    #[test]
    fn the_same_trap_threatens_a_root_and_rd_but_not_its_other_piles() {
        let mut v = position(Runner, "action");
        v.runner.deck = 8;
        v.corp.deck = 8;
        v.corp.hand_size = 1;
        let trap = id("reboot_kaede_ueno").unwrap();
        let list = List::from([(trap, 1)]);
        let mut m = Memory::default();
        m.knowledge.observe(&v, ARCHITECT, true);
        let seat = Seat::new(
            &v,
            &m,
            Context {
                level: ARCHITECT,
                practice: true,
                opponent: Some(&list),
                ..Default::default()
            },
        );
        assert_eq!(seat.central_danger("hq", 0), None);
        assert_eq!(seat.central_danger("rd", 0), Some(Danger::Access));
        assert_eq!(seat.central_danger("rd", 1), None);
        assert_eq!(seat.single_access_damage(trap, AccessSite::Installed, 0), 1);
        assert_eq!(seat.single_access_damage(trap, AccessSite::Archives, 0), 0);
    }

    #[test]
    fn access_damage_precedes_a_win_and_steal_damage_only_follows_a_nonwinning_steal() {
        let mut v = position(Runner, "action");
        v.corp.identity = Some(id("jinteki_restoring_humanity").unwrap());
        v.corp.active_identity = v.corp.identity;
        v.corp.deck = 8;
        v.runner.deck = 8;
        let risk = |v: &Observation, name: &str, n, grip| {
            let list = List::from([(id(name).unwrap(), n)]);
            let mut m = Memory::default();
            m.knowledge.observe(v, ARCHITECT, true);
            Seat::new(
                v,
                &m,
                Context {
                    level: ARCHITECT,
                    practice: true,
                    opponent: Some(&list),
                    ..Default::default()
                },
            )
            .central_danger("rd", grip)
        };
        v.corp.credits = 30;
        assert_eq!(risk(&v, "hedge_fund", 3, 0), None);
        v.corp.credits = 3;
        assert_eq!(risk(&v, "byte", 1, 2), None);
        v.corp.credits = 4;
        assert_eq!(risk(&v, "byte", 1, 2), Some(Danger::Access));
        assert_eq!(risk(&v, "fujii_asset_retrieval", 1, 1), Some(Danger::Steal));
        v.runner.points = v.runner.goal - 1;
        assert_eq!(risk(&v, "fujii_asset_retrieval", 1, 1), None);
        assert_eq!(risk(&v, "byte", 1, 2), Some(Danger::Access));

        v.corp.active_identity = Some(id("jinteki_personal_evolution").unwrap());
        v.runner.points = v.runner.goal - 3;
        assert_eq!(risk(&v, "project_vacheron", 1, 0), Some(Danger::Steal));
        assert_eq!(
            risk(&v, "global_food_initiative", 1, 0),
            Some(Danger::Steal)
        );
        assert_eq!(risk(&v, "send_a_message", 1, 0), None);
    }
}
