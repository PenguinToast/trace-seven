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
                || i64::from(id.card().points.unwrap_or_default()) + r.points >= r.goal
            {
                continue;
            }
            let scored = c.scored.iter().filter(|copy| copy.id == Some(id)).count();
            let damage = identity + crate::tolls::retaliation(Some(id), scored);
            let fee = if include_price {
                i64::from(d.steal_net)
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
        use trace7_rules::cards::{ability::Requirement, behavior::Damage};
        if p.suppressed || self.view.corp.deck == 0 {
            return None;
        }
        let d = definition(id)?;
        d.abilities.iter().find_map(|a| {
            let (
                Cost::ClickAndTrash(clicks),
                Some(Requirement::Advancement(n)),
                [Effect::Damage(Damage::Net, amount)],
            ) = (a.cost, a.requirement, a.effects())
            else {
                return None;
            };
            let advances = (i64::from(n) - p.counters.advancement).max(0);
            let spare = 3 - i64::from(clicks) - advances;
            let rez = if p.rezzed {
                0
            } else {
                i64::from(id.card().cost?)
            };
            let reserve = (advances + rez - self.start_income() - spare).max(0);
            (spare >= 0 && reserve <= bank).then_some((i64::from(*amount), reserve))
        })
    }

    pub(super) fn net_exposed(&self, grip: i64, ran: bool) -> bool {
        if self.flatline_blocked() {
            return false;
        }
        let grip = grip - self.turn_end_hit();
        if grip < 0 {
            return true;
        }
        if self.view.corp.deck == 0 {
            return false;
        }
        self.view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter_map(|p| self.activated_hit(p))
            .any(|n| n - self.net_guard(n) > grip)
            || ran && self.net_reply(grip, false)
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
            || offer.kind != "run"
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
        if !site.ice.is_empty() || !site.root.is_empty() || !self.arrival_succeeds(name) {
            return None;
        }
        let draw = v
            .offers
            .iter()
            .position(|a| a.kind == "draw" && !a.secondary)?;
        let cover = self.access_cover(name, 0);
        for &id in list.keys() {
            if id.card().kind != Kind::Agenda
                || id.card().points.unwrap_or_default() < 2
                || usize::from(known.copies(Some(list), id))
                    <= known
                        .known_hq()
                        .chain(known.depths().iter().flatten().copied())
                        .filter(|&p| p == id)
                        .count()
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

    /// A survivable ambush can leave no time to recover from a known
    /// activated threat. Leave urgent scoring contests to the race policy.
    pub(super) fn ambush_reply(&self, site: &Server, grip: i64, clicks: i64, bank: i64) -> bool {
        let r = &self.view.runner;
        if !site.id.starts_with("remote")
            || near_win(&self.view.corp, 3)
            || near_win(r, 3)
            || self.flatline_blocked()
        {
            return false;
        }
        self.view
            .servers
            .iter()
            .flat_map(|s| &s.root)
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
    fn root_reply_reserve(&self, capacity: i64) -> i64 {
        let start = self.start_damage();
        let mut activated = 0;
        let knowledge = &self.memory.knowledge;
        for site in self
            .view
            .servers
            .iter()
            .filter(|s| s.id.starts_with("remote"))
        {
            for p in &site.root {
                if p.print().or_else(|| knowledge.known_root(&p.uid)).is_some() {
                    activated = activated.max(self.activated_hit(p).unwrap_or_default());
                } else if p.counters.advancement >= 2
                    && let Some(list) = self.opponent
                {
                    for &id in list.keys() {
                        if id.card().kind == Kind::Asset
                            && let Some((hit, _)) =
                                self.activation_on(p, id, self.view.corp.credits)
                            && usize::from(knowledge.copies(Some(list), id))
                                > knowledge
                                    .known_hq()
                                    .chain(knowledge.depths().iter().flatten().copied())
                                    .filter(|&seen| seen == id)
                                    .count()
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
            .position(|o| o.kind == "draw" && !o.early_answer)
    }

    /// A breach can cost grip and authorize operations that deal net damage
    /// next turn. Share the Corp's credits across the access and follow-up.
    /// Use a possible pair to build reserves, never to veto a winning run.
    pub(in crate::runner) fn draw_for_response(&self, grip: i64) -> bool {
        self.net_reply(grip, true)
    }

    /// After a run the access cost is already paid. Require evidence
    /// for a second copy before diverting the last defensive click.
    fn net_reply(&self, grip: i64, before_access: bool) -> bool {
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
                let bank = c.credits - (count * fee - left - self.start_income()).max(0);
                if left < 0 || bank < 0 {
                    return false;
                }
                let net = i64::from(*n) * count;
                let reserve =
                    grip - (net - self.net_guard(i64::from(*n))).max(0) - self.start_damage();
                reserve < 0
                    || before_access
                        && (self.central_loss("rd", reserve, bank, true).is_some()
                            || c.hand_size > 0
                                && self.central_loss("hq", reserve, bank, true).is_some())
            })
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
    }
}
