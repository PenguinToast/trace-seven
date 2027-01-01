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

    /// Keeping a point can cost both a grip card now and room for a
    /// refill. Test legal basic recovery before the Corp's next turn,
    /// including the permanent hand limit and the registered punishments.
    pub(crate) fn preserve_point_after_core(&self, damage: i64) -> bool {
        let r = &self.view.runner;
        let grip = self.hand.len() as i64 - damage;
        let limit = r.limit - damage;
        if grip < 0 || limit < 2 {
            return false;
        }
        if self.level != ARCHITECT || self.finale() {
            return true;
        }
        let threat = r.points.max(self.view.corp.points);
        let tagged_hit = self.tag_damage_at(r.tags, true);
        (0..=self.clicks).any(|draws| {
            let end = (grip + self.available_draws(draws)).min(limit);
            let cash = self.credits + self.clicks - draws;
            !self.net_exposed(end, true)
                && end >= self.turn_end_hit() + tagged_hit
                && !self.response_risk(end - self.turn_end_hit(), cash, threat)
        })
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
        v.offers.iter().position(|a| a.kind == OfferKind::Draw)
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
        // The log spans turns. An old exit remains evidence about the
        // lane, but is no longer an intention to retry it. In particular
        // it must not consume clicks reserved for a newly staged remote.
        if !aborted || !r.ran_this_turn {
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
                return self.view.offers.iter().position(|a| {
                    a.kind == OfferKind::Run && a.server.as_deref() == Some(alternate)
                });
            }
            self.central_danger("hq", grip).is_some() || self.central_danger("rd", grip).is_some()
        } else {
            let (hit, need) = self.minimum_access_cover(site, self.view.corp.credits);
            hit > 0 && grip < need && need < grip + self.clicks
        };
        (danger && self.clicks >= 2 && r.deck > 0 && grip < r.limit)
            .then(|| {
                self.view
                    .offers
                    .iter()
                    .position(|a| a.kind == OfferKind::Draw)
            })
            .flatten()
    }

    /// A free steal can be compulsory even when the identity's buyout
    /// afterwards is unaffordable. Use the same payable win exception
    /// and reachable cards at the route quote and the last exit.
    pub(in crate::runner) fn risks_forced_steal(
        &self,
        site: &Server,
        width: usize,
        funds: access::Funding,
        clicks: i64,
    ) -> bool {
        if self.steal_avoidance().is_none()
            || !self.steal_window().may_steal(site.id == "archives")
            || self.breach_reward(&site.id).is_some()
        {
            return false;
        }
        self.possible_breach_card(site, width, |card, installed| {
            let known = card
                .print()
                .or_else(|| self.memory.knowledge.known_root(&card.uid));
            let Some(id) = known.filter(|p| p.card().kind == Kind::Agenda) else {
                return false;
            };
            let agenda = if installed {
                prize::Agenda::installed(id, card)
            } else {
                prize::Agenda::candidate(self, site, id)
            };
            self.quote_agenda(site, agenda, self.local_steal_tax(site), false)
                .is_some_and(|q| {
                    q.steal == planning::Spend::default()
                        && !near_win(&self.view.runner, q.points)
                        && funds.budget(clicks).covers(q.entry)
                        && self.fatal_unpaid_hit(
                            funds.cards - q.entry.cards,
                            clicks - q.entry.clicks,
                            funds.cash + funds.temporary - q.entry.credits,
                        )
                })
        }) && !self.can_win_breach(site, width, funds, clicks)
    }

    pub(crate) fn last_access_risk(&self, site: &Server, grip: i64) -> bool {
        let Some(run) = &self.view.run else {
            return false;
        };
        let r = &self.view.runner;
        if self.level != ARCHITECT
            || self.flatline_blocked()
            || run.no_access
            || site.id == "archives"
                && (self.replaces_access(run.source) || self.breach_reward(&site.id).is_some())
        {
            return false;
        }
        let Some(budget) = self.success_budget(grip) else {
            return false;
        };
        if !run.no_steal && !self.replaces_access(run.source) {
            let (breach, width) = self.live_breach(site);
            if self.risks_forced_steal(breach, width, budget.funds, self.clicks) {
                return true;
            }
        }
        if (self.opponent.is_none() || r.deck == 0) && site.id != "archives" {
            return false;
        }
        // A replacement can return a face-up trap instead of breaching.
        if site.id == "archives"
            && self
                .rig()
                .filter(|p| !p.suppressed)
                .filter_map(crate::rules)
                .any(|d| {
                    matches!(
                        d.alternative_breach,
                        Some(trace7_rules::cards::AlternativeBreach::ReturnArchive)
                    )
                })
            && self
                .view
                .corp
                .discard
                .iter()
                .filter_map(|p| p.id)
                .any(|id| {
                    self.single_access_damage(
                        id,
                        trace7_rules::cards::combat::AccessSite::Archives,
                        0,
                    ) > 0
                })
        {
            return false;
        }
        // Once a compulsory attack is satisfied, decline a pointless
        // injury even when we could survive it. Keep successful-run
        // rewards and unexplored or payable cards in consideration.
        if site.id == "archives"
            && site.root_slots().is_empty()
            && self
                .view
                .corp
                .discard
                .iter()
                .all(|p| p.id.is_some() && !crate::agenda(p))
            && self.known_access_damage(site) > 0
            && !self.independent_run_reward(&site.id, run.source, run.instruction.as_ref())
            && self.run_objective(site, run.source, self.credits, 0, 0) <= 0
            && self.view.mission.is_none()
            && self.view.heist.is_none()
        {
            return true;
        }
        self.withdraw_at_access(site, budget.funds.cards, budget.corp, self.clicks, || {
            !run.no_steal && self.win_on_this_breach(site, budget.funds)
        })
    }

    /// Minimum grip for a surviving breach and a nonterminal steal.
    /// The room can impose both costs without revealing any agenda.
    pub(in crate::runner) fn minimum_access_cover(
        &self,
        site: &Server,
        mut bank: i64,
    ) -> (i64, i64) {
        let hit = self.arrival_hits(site, &mut bank).total();
        (hit, hit + SiteTax::active(site).grip)
    }

    /// Test the actual or projected arrival, after ice payments and
    /// success draws. Recovery clicks come too late for a lethal access.
    pub(in crate::runner) fn withdraw_at_access(
        &self,
        site: &Server,
        grip: i64,
        corp: i64,
        clicks: i64,
        win: impl FnOnce() -> bool,
    ) -> bool {
        let trap = self.central_loss(&site.id, grip, corp, false);
        let (installed, need) = self.minimum_access_cover(site, corp);
        if trap.is_none() && (installed == 0 || need <= grip) {
            return false;
        }
        if clicks > 1 && (grip < self.view.runner.limit || grip < need) {
            return !self.visible_win(site) || !win();
        }
        (trap.is_some() || installed > grip) && !win()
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
