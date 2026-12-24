//! Threats before a steal, after the last ice, and between turns.
use super::*;
use crate::prizes::SiteTax;

impl Seat<'_> {
    /// The active face supplies the same instruction that will fire at
    /// turn end. A spare grip card can cover that hit or the subsequent
    /// Corp reply, never both.
    pub(in crate::runner) fn turn_end_hit(&self) -> i64 {
        let c = &self.view.corp;
        let Some(identity) = c.active_identity.and_then(definition) else {
            return 0;
        };
        identity
            .face_effects(trace7_rules::Event::RunnerTurnEnded, c.face, 0)
            .into_iter()
            .filter_map(|e| match e {
                Effect::UnpreventableDamage(_, n) => Some(i64::from(n)),
                _ => None,
            })
            .sum()
    }

    /// Reserve the grip for forced damage at turn end, before spending
    /// another card on setup. Include one spare card if an install or
    /// payment could otherwise drop us below the survival threshold.
    pub(in crate::runner) fn refill_for_turn_end(&self) -> Option<usize> {
        let v = self.view;
        if v.phase != "action" || v.active.is_corp() || v.run.is_some() || self.flatline_blocked() {
            return None;
        }
        let hit = self.turn_end_hit() as usize;
        if hit == 0 || self.hand.len() > hit || v.runner.deck == 0 || v.runner.draw_limit == Some(0)
        {
            return None;
        }
        v.offers.iter().position(|a| a.kind == "draw")
    }

    /// Don't spend a run click to return to the same unpaid danger. A
    /// Corp draw and return can move an unseen hit between HQ and R&D.
    pub(in crate::runner) fn refill_for_retry(&self) -> Option<usize> {
        let r = &self.view.runner;
        let grip = self.hand.len() as i64;
        if self.level != ARCHITECT
            || self.opponent.is_none()
            || self.view.phase != "action"
            || self.flatline_blocked()
        {
            return None;
        }
        use trace7_rules::observation::RunEvent;
        let (server, aborted) = self.view.run_events.iter().rev().find_map(|ev| match ev {
            RunEvent::Outcome {
                server,
                success,
                stopped_by_ice,
            } => Some((server, !success && !stopped_by_ice)),
            _ => None,
        })?;
        if !aborted {
            return None;
        }
        let site = self.server(server);
        let danger = if matches!(server.as_str(), "hq" | "rd") {
            // Don't lose the newly acquired grip to the same ice. Prefer
            // the unguarded central if it can supply the winning agenda.
            let alternate = if server == "hq" { "rd" } else { "hq" };
            let present = if alternate == "rd" {
                self.view.corp.deck > 0
            } else {
                self.view.corp.hand_size > 0
            };
            if present
                && !site.ice.is_empty()
                && self.server(alternate).ice.is_empty()
                && r.goal - r.points <= 3
                && self.central_danger(alternate, grip).is_none()
                && self.central_danger(alternate, 0).is_some()
            {
                return self
                    .view
                    .offers
                    .iter()
                    .position(|a| a.kind == "run" && a.server.as_deref() == Some(alternate));
            }
            self.central_danger("hq", grip).is_some() || self.central_danger("rd", grip).is_some()
        } else {
            let mut bank = self.view.corp.credits;
            let hit = self.root_hits(site, &mut bank, true).total();
            let need = hit + SiteTax::active(site).grip;
            hit > 0 && grip < need && need < grip + self.clicks
        };
        (danger && self.clicks >= 2 && r.deck > 0 && grip < r.limit)
            .then(|| self.view.offers.iter().position(|a| a.kind == "draw"))
            .flatten()
    }

    pub(crate) fn last_access_risk(&self, site: &Server, grip: i64) -> bool {
        let Some(run) = &self.view.run else {
            return false;
        };
        let r = &self.view.runner;
        if self.level != ARCHITECT
            || self.opponent.is_none()
            || self.flatline_blocked()
            || run.no_access
            || r.deck == 0
        {
            return false;
        }
        let Some(budget) = self.success_budget(grip) else {
            return false;
        };
        let funds = budget.funds;
        let grip = funds.cards;
        let trap = self.central_danger(&site.id, grip);
        let mut bank = self.view.corp.credits;
        let installed = self.root_hits(site, &mut bank, true).total();
        let reserve = SiteTax::active(site).grip;
        if trap.is_none() && (installed == 0 || installed + reserve <= grip) {
            return false;
        }
        if !run.no_steal && self.visible_win(site) && self.win_on_this_breach(site, funds) {
            return false;
        }
        if self.clicks > 1 && (grip < r.limit || grip < installed + reserve) {
            return true;
        }
        if trap.is_none() && installed <= grip {
            return false;
        }
        run.no_steal || !self.win_on_this_breach(site, funds)
    }

    pub(crate) fn exposure_after_install(&self, cost: i64) -> bool {
        if self.opponent.is_none() || self.clicks > 0 || !self.exposed_to_response() {
            return false;
        }
        // A searched card remains set aside until this decision. Declining
        // puts it in the grip, accepting pays without first adding it.
        let retained = self.hand.len() as i64;
        let threat = self.steal_threat();
        !self.success_damage(retained + 1, self.credits, threat, false)
            && self.success_damage(retained, self.credits - cost, threat, false)
    }

    pub(crate) fn protect_next_attack(&self, a: &Offer) -> Option<i64> {
        if self.corp() || self.view.active != trace7_rules::Side::Corp {
            return None;
        }
        let answer = a.answer?;
        let d = rules(self.view.focus.as_ref()?)?;
        let terms = d.timing.preventable_damage?;
        let grip = self.hand.len() as i64;
        let (hit, armor) = self.damage_offer_hit(terms);
        // An immediate flatline is public even with no registered
        // deck and before the Corp's last click. A printed yes/no
        // can lack the generic prevention purpose.
        if grip + armor < hit && !self.flatline_blocked() {
            return Some(if answer { 135 } else { 5 });
        }
        if self.opponent.is_none() || self.view.corp.clicks != 0 {
            return None;
        }
        let wins = |cash: i64, cards: i64, clicks: i64| {
            self.view.servers.iter().any(|site| {
                if site.ice.iter().any(|ice| !ice.rezzed) || !self.visible_win(site) {
                    return false;
                }
                let Some(fee) = self.known_steal_cost(site) else {
                    return false;
                };
                let Some(left) =
                    self.approach_cost(&site.id, site.ice.iter(), cash, cards, 0, None)
                else {
                    return false;
                };
                left.credits >= fee.credits
                    && left.grip >= fee.cards
                    && 1 + left.clicks + fee.clicks <= clicks
            })
        };
        // The Corp's damage increase applies before interrupts on its turn.
        // First-hit armor may already be spent by the final click. Only
        // decline a guaranteed buyout if the full hit leaves a winning line.
        let pay = grip < hit
            || !wins(self.credits, grip - hit, 4)
            || (0..=3).any(|bank| {
                wins(
                    self.credits - i64::from(terms.credits) + bank,
                    grip,
                    4 - bank,
                )
            });
        Some(if answer == pay { 135 } else { 5 })
    }
}
