//! Settlement, access and paid choices. Never rely on the printed position
//! of an answer, or infer a hidden bid from the stored game.
use super::*;
use trace7_rules::observation::Interaction;

const TRASH_CREDIT: i64 = 21;

/// A close option on an identified selection submits the existing picks.
/// A Boolean No elsewhere can pay a different cost, so use this only in
/// the context of a selection, never to classify general consent.
pub(crate) fn closes_selection(a: &Offer) -> bool {
    a.decline_scope().is_none()
        && (matches!(a.interaction, Some(Interaction::CommitSelection { .. }))
            || a.answer == Some(false)
            || matches!(a.mode.as_deref(), Some("done" | "decline")))
}

impl Seat<'_> {
    pub(crate) fn run_mode_value(&self, reward: trace7_rules::cards::modes::Reward) -> i64 {
        use trace7_rules::cards::modes::Reward;
        let r = &self.view.runner;
        match reward {
            Reward::RemoveTags(1..) if r.tags > 0 => 120,
            Reward::Draw(1..) if r.deck > 0 && r.draw_limit != Some(0) => 100,
            Reward::Install { discount }
                if self.hand.iter().filter_map(|p| p.id).any(|id| {
                    let face = id.card();
                    matches!(face.kind, Kind::Hardware | Kind::Program | Kind::Resource)
                        && self
                            .install_price(id, InstallFrom::Standard(discount.into()), None, None)
                            .is_some_and(|(due, _)| due <= r.credits)
                        && !self.installed(&face.id)
                }) =>
            {
                70
            }
            Reward::TrashBudget(1..) => 30,
            _ => 0,
        }
    }

    pub(super) fn trash_payoff(&self) -> bool {
        let payoff = |id| {
            definition(id).is_some_and(|d| d.ai.iter().any(|h| matches!(h, Hint::TrashPayoff)))
        };
        match self.own {
            Some(list) => list.iter().any(|(&id, &n)| n > 0 && payoff(id)),
            None => self
                .hand
                .iter()
                .chain(&self.view.rig)
                .filter_map(|p| p.id)
                .any(payoff),
        }
    }

    fn accessed_installation(&self) -> Option<(&Server, &Seen)> {
        // The access reveals the print. Counters and stable handles
        // come from the seat's public root, never from the access alias.
        self.view.focus.as_ref().and_then(|focus| {
            self.view.servers.iter().find_map(|site| {
                site.root
                    .iter()
                    .find(|p| p.uid == focus.uid)
                    .map(|p| (site, p))
            })
        })
    }

    // paidTrash in the reference policy, in twentieths. A leave has value
    // 0.7. Apply the same offset to both answers to keep them comparable
    // with special, non-credit access options.
    fn access_trash_score(&self, a: &Offer, accessed: &Seen, fee: i64) -> i64 {
        let installed = self.accessed_installation();
        let root = installed.map(|(_, p)| p);
        let site = root.is_some();
        if let Some(h) = self.view.heist.as_ref() {
            use trace7_rules::{heist::Status, observation::HeistJob};
            let prize = h
                .system_target
                .as_ref()
                .is_some_and(|t| t.status == Status::Installed && Some(t.id) == accessed.id);
            if prize || (!h.pushing && h.job == HeistJob::Evidence && h.project.is_none()) {
                return if a.access_source { 220 } else { 200 };
            }
            if !h.pushing && h.job == HeistJob::Relay && cost(a) > 0 {
                return -10;
            }
        }
        if site && self.risky_raid_trash() {
            return -50;
        }
        if cost(a) > 0
            && let Some(id) = accessed.print()
        {
            let reserve = self.remaining_steal_fee(accessed);
            // Use the same account categories as the approach. Money
            // hosted for this run can pay for either card. Ignoring it
            // here can reject a legal trash even with no later steal.
            let purse = self.view.run.as_ref().map_or(self.credits, |r| {
                self.runner_funds(self.server(&r.server)).ordinary
            });
            // A recurring trash credit cannot pay the later steal. Reserve
            // only the portion of this fee that consumes shared funds.
            let spend = (cost(a) - self.trash_credits(id, site)).max(fee);
            if reserve > 0 && purse >= reserve && purse - spend < reserve {
                return -1;
            }
        }
        if root.is_some_and(|source| self.preserve_steal(source, fee))
            || installed
                .is_some_and(|(server, source)| self.reserve_second_steal(server, source, fee))
        {
            return -1;
        }
        let denial = installed.map_or(0., |(server, source)| self.remote_denial(server, source));
        if a.access_source {
            // A run permission expires at this access. It spends no
            // installed charge and is offered even for ice or operations.
            if self.level == ARCHITECT
                && a.alternative.is_none()
                && a.trash_grip == 0
                && a.return_grip == 0
                && fee == 0
                && Self::free_run_trash(self.view.run.as_ref().and_then(|r| r.source)).is_some()
            {
                return self.denial_score(
                    self.trash_value(accessed, site),
                    0,
                    self.credits,
                    denial,
                );
            }
            let bid = self.tool_score(accessed, site, fee, a.trash_grip, a.trash_draw, denial);
            // A charge can remove even a card without a printed trash
            // price. A safe steal or a free ordinary trash still wins.
            if self.level == ARCHITECT
                && !site
                && cost(a) == 0
                && a.trash_grip == 0
                && a.trash_draw == 0
            {
                let lane = self.view.access_server.as_deref();
                let renewed = lane == Some("rd")
                    && !self.view.run_bottom_access
                    && self.view.corp.deck > 1
                    && self.clicks > 0
                    && self.server("rd").ice.is_empty();
                let denied = matches!(lane, Some("hq" | "rd"))
                    && (printed(accessed).is_some_and(|c| c.kind == Kind::Agenda)
                        || lane == Some("hq")
                            && printed(accessed).is_some_and(|c| c.kind == Kind::Operation));
                if renewed || denied {
                    return bid.max(80);
                }
            }
            return bid;
        }
        self.denial_score(self.trash_value(accessed, site), fee, self.credits, denial)
    }

    /// Put the remaining spendable income in the same units as a trash payment.
    pub(super) fn bank_denial_value(&self, accessed: &Seen) -> Option<i64> {
        self.remaining_bank_value(accessed)
            .map(|n| n * TRASH_CREDIT)
    }

    pub(super) fn trash_value(&self, accessed: &Seen, site: bool) -> i64 {
        if site && self.refill_target(accessed) {
            // A recurring refill can deny exhaustion indefinitely. Price
            // it like repeatable draw denial even before the final draw.
            return if self.view.corp.deck <= 1 { 400 } else { 330 };
        }
        if site
            && self.opponent.is_some()
            && let Some(value) = self.bank_denial_value(accessed)
        {
            // Price denial in the same units as the actual fee below.
            // A score prevented, occupancy bonus or trash reward is extra.
            return value.min(160);
        }
        if site
            && !accessed.suppressed
            && let Some(id) = accessed.print()
        {
            let hit = self.hit_on_success(std::iter::once(id));
            if hit > 0 {
                // Removing it protects later visits, especially if the
                // Runner cannot refill or one less card exposes a kill.
                let r = &self.view.runner;
                let thin = r.deck < r.limit
                    || self.start_damage() + hit >= r.limit
                    || self.central_danger("rd", r.limit - hit).is_some();
                return (TRASH_CREDIT * hit * if thin { 10 } else { 8 }).min(260);
            }
        }
        if self.level == ARCHITECT
            && self.opponent.is_some()
            && !accessed.suppressed
            && rules(accessed).is_some_and(|d| self.draw_denial(d))
        {
            return if site { 330 } else { 160 };
        }
        let hints = rules(accessed).map_or(&[][..], |d| d.ai);
        if !accessed.suppressed
            && hints
                .iter()
                .any(|h| matches!(h, Hint::TrashPoints(points) if *points > 0))
        {
            // Trashing this card awards an agenda in addition to denial.
            500
        } else if site
            && !accessed.suppressed
            && rules(accessed).is_some_and(|d| self.archive_outlet(d))
        {
            // Can both advance and prepare a second scored agenda.
            240
        } else if site
            && runner::access_trace::restriction(accessed).is_some()
            && let Some(saving) = self.access_guard_saving(accessed)
        {
            (saving * TRASH_CREDIT as f64).round() as i64
        } else if site
            && ((!accessed.suppressed
                && (self.opponent.is_some() || (self.level == ARCHITECT && accessed.rezzed))
                && runner::access_trace::escape(accessed).is_some())
                || self.opponent.is_some()
                    && (runner::access_trace::restriction(accessed).is_some()
                        || accessed.print().is_some_and(|id| {
                            prizes::SiteTax::from_print(id) != prizes::SiteTax::default()
                        })))
        {
            // Remove a persistent tax or a defense that can move future prizes.
            260
        } else if site && self.opponent.is_some() && crate::corp::local_discount(accessed) > 0 {
            // Removing a persistent local discount also closes the next
            // one-turn scoring window in this remote.
            300
        } else if hints
            .iter()
            .any(|h| matches!(h, Hint::TaggedAfterSuccess(_)))
        {
            // Continuing damage can make every later success lethal.
            // Without a live tag source, this is only prospective denial.
            if self.live_tag_pressure() { 240 } else { 114 }
        } else if site
            && self.opponent.is_some()
            && !accessed.suppressed
            && accessed
                .print()
                .or_else(|| self.memory.knowledge.known_root(&accessed.uid))
                .and_then(definition)
                .is_some_and(|d| d.timing.threatens_start.is_some())
        {
            // Removing an installed start-of-turn threat can save grip
            // on several turns. The same bid applies on the route and on access.
            300
        } else if self.level == ARCHITECT
            && site
            && accessed.rezzed
            && !accessed.suppressed
            && let Some(id) = accessed.print()
            && crate::income::countdown(id).is_some()
        {
            // The final counter makes this the last turn to deny the payoff.
            if !self.clock_pays(id, accessed.counters.power) {
                0
            } else if accessed.counters.power <= 1 {
                240
            } else {
                160
            }
        } else if site && hints.iter().any(|h| matches!(h, Hint::AccessOnly)) {
            0
        } else if hints.iter().any(|h| matches!(h, Hint::TrashPriority))
            || (self.level == ARCHITECT
                && site
                && !accessed.suppressed
                && rules(accessed).is_some_and(|d| {
                    self.live_bonus(accessed).is_some()
                        || self.tempo_asset(d)
                        || self.scoring_asset(accessed.print(), d)
                        || self.view.runner.tags > 0 && crate::corp::end_with_tag(d)
                }))
            || (site && self.raid_threat(accessed).is_some())
            || (site && rules(accessed).is_some_and(crate::income::steal_threat))
        {
            if printed(accessed).is_some_and(|c| c.kind == Kind::Upgrade) {
                140
            } else {
                160
            }
        } else if hints.iter().any(|h| matches!(h, Hint::UtilityAsset))
            || rules(accessed).is_some_and(|d| income(d) || !d.abilities.is_empty())
        {
            114
        } else {
            60
        }
    }

    pub(super) fn trash_score(&self, value: i64, fee: i64, cash: i64) -> i64 {
        self.denial_score(value, fee, cash, 0.)
    }

    pub(crate) fn denial_score(&self, value: i64, fee: i64, cash: i64, denial: f64) -> i64 {
        let reserve = if self.opponent.is_some() && denial == 0. {
            (fee - (cash - self.cash_reserve()).max(0)).max(0)
        } else {
            0
        };
        let payoff = self.trash_payoff();
        // Economic denial is measured in face-value credits. Treat
        // the paid fee at par here so a discount on surplus cash alone
        // cannot create positive denial. A concrete lost play costs extra.
        let deadline = self.spending_race(cash, fee, 0);
        let delay = self.funded_followup(cash, fee, self.hand.len() as i64, self.clicks);
        // The income delay and lost access may describe the very same
        // purchase. Keep the stronger quote, not two penalties for it.
        let cost = if deadline == 0. {
            delay.max(2. * self.trash_opportunity(cash, fee))
        } else {
            2. * deadline + delay
        };
        let units = fee as f64 + cost;
        let price = if payoff { 15 } else { TRASH_CREDIT };
        61 + value + 60 * i64::from(payoff) + 60 * i64::from(fee == 0)
            - 20 * i64::from(cash < fee + 3)
            - (units * price as f64).round() as i64
            - 25 * reserve
            + (20. * denial).round() as i64
    }

    pub(crate) fn outside_spend_risk(site: &Server) -> bool {
        use trace7_rules::cards::Event;
        site.root.iter().any(|p| {
            p.rezzed
                && rules(p).is_some_and(|d| d.triggers.iter().any(|t| t.on == Event::OutsideSpent))
        })
    }

    /// Reserve Stealth for another encounter or a live post-ice use.
    /// On the last layer of the last click prefer a restricted recurring
    /// credit to pool money still useful on access or on the Corp turn.
    fn final_break_funds(&self) -> Option<i64> {
        use trace7_rules::cards::bonuses::CreditScope;
        let run = self.view.run.as_ref()?;
        if self.corp()
            || self.clicks > 0
            || run.position != 1
            || run.phase != "encounter-ice"
            || run.no_access
            || run.prevent_success
        {
            return None;
        }
        let focus = self.view.focus.as_ref()?;
        let source = rules(focus)?;
        let companion = source.modifiers.iter().any(|m| {
            matches!(
                m,
                Modifier::CompanionCredits {
                    spend: trace7_rules::cards::CompanionSpend::ProgramAbilityDuringRun,
                    ..
                }
            )
        });
        if !companion
            && (source.bonuses.recurring.is_none()
                || !matches!(
                    source.credit_scope,
                    CreditScope::ProgramOrHardware
                        | CreditScope::Program
                        | CreditScope::ProgramDuringRun
                        | CreditScope::Icebreaker
                        | CreditScope::EncounterBreaker
                        | CreditScope::BreakerClass
                ))
        {
            return None;
        }
        let site = self.server(&run.server);
        if Self::outside_spend_risk(site) {
            return None;
        }
        let ice = run.ice.as_ref()?;
        let max = self.view.offers.iter().filter_map(|a| a.amount).max()?;
        if self.rig().any(|p| {
            rules(p).is_some_and(|d| {
                crate::style::stealth_cost(d)
                    && d.breaker.is_none_or(|b| {
                        matches_class(ice, b.class) && (!companion || focus.counters.credit <= max)
                    })
            })
        }) {
            return None;
        }
        // A companion's stored money survives the run. Prefer it only
        // when spending pool money instead would cost a known purchase
        // or a defense. Leave a charge for an applicable Stealth breaker.
        if companion && !self.needs_pool_after_break(site, max) {
            return None;
        }
        Some(max)
    }

    fn contest(&self, a: &Offer) -> Option<i64> {
        let bid = a.amount?;
        if let Some(trace) = &self.view.trace {
            let needed = self.trace_price(trace);
            return Some(if bid == needed { 120 } else { 60 - bid });
        }
        if self.view.psi.is_some() {
            // Practice resolves the full bid matrix before per-option ranking.
            // Scripted play and hints prefer the least expensive legal bid.
            return Some(100 - bid);
        }
        let suggested = self.view.suggested_funding?;
        if self.level == ARCHITECT && bid > suggested && self.final_break_funds() == Some(bid) {
            return Some(102);
        }
        if a.funding_bonus && self.level == ARCHITECT {
            return Some(101);
        }
        Some(100 - (bid - suggested).abs())
    }

    /// Immediate consequences belong to the target, independent of
    /// whether the Runner buys it or pays with an installed tool.
    pub(crate) fn tactical_trash(&self, card: &Seen, installed: bool, grip: i64) -> Option<i64> {
        self.trash_consequences(
            card,
            installed,
            grip,
            self.trash_loss(card, installed, self.credits).0,
        )
    }

    pub(crate) fn trash_consequences(
        &self,
        card: &Seen,
        installed: bool,
        grip: i64,
        hits: i64,
    ) -> Option<i64> {
        if self.level == ARCHITECT && !self.finale() && !self.flatline_blocked() && hits > grip {
            return Some(-60);
        }
        if installed && (self.prevents_retaliation(card, grip) || self.winning_access_trigger(card))
        {
            return Some(400);
        }
        if let Some(score) = self.observed_trash(card, installed, grip, hits) {
            return Some(score);
        }
        if installed && (self.protects_scoring_lock(card) || self.lethal_score_source(card, grip)) {
            return Some(300);
        }
        let wins = rules(card).is_some_and(|d| {
            d.ai.iter().any(|hint| match hint {
                Hint::TrashPoints(n) if *n > 0 => near_win(&self.view.runner, i64::from(*n)),
                _ => false,
            })
        });
        if !card.suppressed && wins {
            return Some(400);
        }
        (installed && self.would_sustain_on_trash(card)).then_some(-1)
    }

    /// Deny the same threat by either payment. A tool with no pool fee
    /// still spends a charge, a use or grip. A follow-up draw can replace
    /// that spent card, but it cannot cover earlier trash costs or damage.
    pub(super) fn tool_score(
        &self,
        card: &Seen,
        installed: bool,
        fee: i64,
        discard: u8,
        draw: u8,
        denial: f64,
    ) -> i64 {
        let value = self.trash_value(card, installed);
        let r = &self.view.runner;
        let draw = i64::from(draw)
            .min(r.deck)
            .min(r.draw_limit.map_or(i64::MAX, |n| n as i64));
        let threat = rules(card).is_some_and(income)
            || printed(card).is_some_and(|c| c.kind == Kind::Upgrade)
            || value >= 140
            || denial > 0.;
        if !threat && draw == 0 {
            return 46;
        }
        let spent = i64::from(discard.max(1)) - draw;
        // A free tool leaves the pool intact even when the Runner
        // arrives broke. No cash reserve or free-cash bonus applies.
        let cash = if fee == 0 {
            self.credits.max(3)
        } else {
            self.credits
        };
        self.denial_score(value, fee, cash, denial)
            - 60 * i64::from(fee == 0)
            - TRASH_CREDIT * spent
    }

    pub(super) fn safe_trash_payment(
        &self,
        grip: i64,
        discard: u8,
        returned: i64,
        damage: i64,
        installed: bool,
    ) -> bool {
        let left = grip - i64::from(discard) - returned;
        if left < damage {
            return false;
        }
        if self.opponent.is_none() || discard == 0 {
            return true;
        }
        let hit = self.first_agenda_damage() + self.after_steal(&mut 0, &mut 0);
        let risk = hit.max(self.tag_damage(self.view.runner.tags));
        let refill = if installed {
            self.clicks.min(self.view.runner.deck)
        } else {
            0
        };
        left + refill >= risk
    }

    fn access(&self, a: &Offer) -> i64 {
        let accessed = self.view.accessing.as_ref();
        match a.access {
            Some(AccessKind::Steal) if self.lethal_steal(a) => -50,
            Some(AccessKind::Steal) => 400,
            Some(AccessKind::Leave) => 75,
            _ if a.trash_grip > 0 && a.access == Some(AccessKind::Ability) => -10,
            Some(AccessKind::Trash) => {
                if let Some(card) = accessed {
                    let root = self.accessed_installation().map(|(_, p)| p);
                    let installed = root.is_some();
                    let grip =
                        self.hand.len() as i64 - i64::from(a.trash_grip) - i64::from(a.return_grip);
                    // Use the stable installation for both tactical and economic
                    // bids, including unrezzed cards revealed only to this seat.
                    let face = root.filter(|p| p.print() == card.print()).unwrap_or(card);
                    let fee = a.trash_pool_cost.unwrap_or_else(|| {
                        (cost(a) - self.view.run.as_ref().map_or(0, |r| r.credits)).max(0)
                    });
                    let (hits, prevention) = self.trash_loss(face, installed, self.credits - fee);
                    let fee = fee + prevention;
                    if !self.safe_trash_payment(
                        self.hand.len() as i64,
                        a.trash_grip,
                        i64::from(a.return_grip),
                        self.damage_on_own_trash(card).min(hits),
                        installed,
                    ) {
                        return -100;
                    }
                    let assessment = if self.view.runner.successful_run {
                        let hand = self.hand.len() as i64;
                        self.checked_trash(
                            face,
                            installed,
                            &runner::TrashQuote {
                                cash: self.credits,
                                fee,
                                grip: hand,
                                committed: hand - grip,
                                hits,
                                left: self.clicks,
                            },
                        )
                    } else {
                        self.trash_consequences(face, installed, grip, hits)
                    };
                    if let Some(value) = assessment {
                        return value;
                    }
                    return self.access_trash_score(a, face, fee);
                }
                0
            }
            _ => 0,
        }
    }

    pub(super) fn choice(&self, a: &Offer) -> Option<i64> {
        if let Some(value) = self.optional_turn_attack(a) {
            return Some(value);
        }
        // The event or ability already committed its activation cost.
        // Compare paying the remaining toll against ending the attempt.
        if !self.corp()
            && self.view.pending_run.is_some()
            && let Some(yes) = a.answer
            && let Some(site) = a.server.as_deref()
        {
            return Some(if yes { self.run(site, cost(a)) } else { 0 });
        }
        if !self.corp()
            && let Some(yes) = a.answer
            && let Some((publicity, removal)) = self
                .view
                .focus
                .as_ref()
                .and_then(rules)
                .and_then(|d| self.publicity_or_displacement(d))
        {
            return Some(if yes == (publicity <= removal) {
                120
            } else {
                0
            });
        }
        if !self.corp()
            && let Some(score) = self.starting_card_choice(a)
        {
            return Some(score);
        }
        if self.corp()
            && let Some(Interaction::Sabotage(loss)) = &a.interaction
        {
            return Some(self.sabotage_rank(a, loss));
        }
        if let Some(price) = a.prevention_cost {
            use trace7_rules::cards::prevention::Cost;
            return Some(match price {
                Cost::Free | Cost::Power | Cost::Credits(_) => 130,
                Cost::TrashBatch(_) | Cost::TrashInstalled | Cost::TrashProgram => 90,
                _ => 105,
            });
        }
        if self.view.phase == "access"
            && a.kind == OfferKind::Ability
            && let Some(score) = self.host_access(a)
        {
            return Some(score);
        }
        if a.access.is_some() {
            return Some(self.access(a));
        }
        if !matches!(a.kind, OfferKind::Choice | OfferKind::Select) {
            return None;
        }
        if !self.corp()
            && let Some(Interaction::Alternatives { selected, other }) = a.interaction
        {
            use trace7_rules::cards::{behavior::Damage, combat::Impact};
            let (penalty, alternative) = match (selected, other) {
                (Impact::AddToScore(trace7_rules::Side::Runner, n), alt) if n < 0 => (true, alt),
                (alt, Impact::AddToScore(trace7_rules::Side::Runner, n)) if n < 0 => (false, alt),
                _ => return None,
            };
            match alternative {
                Impact::Tags(n) => {
                    let n = i64::from(n);
                    let can_clear = self.clicks >= n
                        && self.credits >= self.view.runner.basic_remove_tag_cost() * n;
                    let lethal =
                        self.tag_damage(self.view.runner.tags + n) > self.hand.len() as i64;
                    return Some(if penalty == (lethal && !can_clear) {
                        160
                    } else {
                        0
                    });
                }
                Impact::Damage(Damage::Core, n) => {
                    let take_hit = self.preserve_point_after_core(n as i64);
                    return Some(if penalty != take_hit { 70 } else { 0 });
                }
                _ => {}
            }
        }
        if let Some(rank) = self.voluntary_trigger(a) {
            return Some(rank);
        }
        if let Some(rank) = self.protect_next_attack(a) {
            return Some(rank);
        }
        if let Some(term) = self.printed_choice(a) {
            return Some(term);
        }
        if let Some(rank) = self.ambush_choice(a) {
            return Some(rank);
        }
        if let Some(toll) = a.toll {
            return Some(self.toll(a, toll));
        }
        if let Some(bid) = self.contest(a) {
            return Some(bid);
        }
        if let Some(score) = self.tag_escape(a) {
            return Some(score);
        }
        if let Some(score) = self.psi_follow_up(a) {
            return Some(score);
        }
        let purpose = a.pick_purpose;
        if !self.corp() && purpose == Some(PickPurpose::Forfeit) && !a.unselect {
            // Only an optional forfeit offers a decline. A committed cost
            // still needs the least valuable legal copy, even at a loss.
            if a.mode.as_deref() == Some("decline") {
                return Some(0);
            }
            let points = self
                .view
                .runner
                .forfeitable_agendas()
                .find(|card| a.card.as_ref() == Some(&card.uid))
                .and_then(|card| card.score_points)?;
            return Some(1 - 10 * i64::from(points));
        }
        if !self.corp()
            && let Some(value) = self.store_choice(a)
        {
            return Some(value);
        }
        if !self.corp()
            && purpose == Some(PickPurpose::Install)
            && let Some(score) = self.end_turn_install(a)
        {
            return Some(score);
        }
        if !self.corp()
            && purpose == Some(PickPurpose::TargetServer)
            && let Some(value) = self.redirect_choice(a)
        {
            return Some(value);
        }
        if self.corp()
            && matches!(
                purpose,
                Some(PickPurpose::NameHeap | PickPurpose::NameArchives)
            )
        {
            let heap = purpose == Some(PickPurpose::NameHeap);
            let discard = if heap {
                &self.view.runner.discard
            } else {
                &self.view.corp.discard
            };
            let copies = discard.iter().filter(|p| p.id == a.id).count() as i64;
            if copies == 0 {
                return Some(0);
            }
            let useful = rules(a).is_some_and(|d| d.breaker.is_some() || income(d));
            return Some(if heap {
                copies + 3 * i64::from(useful)
            } else {
                copies * (1 + 2 * i64::from(useful) + 3 * i64::from(agenda(a)))
            });
        }
        // The legal heap picker returns a matching copy to the stack.
        // Its source may have left play and have no decision focus.
        if !self.corp() && purpose == Some(PickPurpose::ShuffleCopy) {
            return Some(105);
        }
        let mode = a.mode.as_deref().unwrap_or_default();
        if !self.corp()
            && !mode.is_empty()
            && let Some(menu) = Self::success_menu(self.view.focus.as_ref().and_then(|p| p.id))
            && let Some(entry) = menu.choices.iter().find(|entry| entry.id == mode)
        {
            use trace7_rules::cards::modes::{Count, Reward};
            if matches!(menu.count, Count::IcePassed { .. })
                && matches!(entry.reward, Reward::Gain(1..))
            {
                return Some(140);
            }
            if menu
                .choices
                .iter()
                .any(|o| matches!(o.reward, Reward::Draw(_)))
            {
                return Some(self.run_mode_value(entry.reward));
            }
        }
        if !self.corp()
            && a.pick_purpose == Some(PickPurpose::Trash)
            && a.card_pick
            && a.card.is_none()
            && agenda(a)
            && self.view.focus.as_ref().and_then(rules).is_some_and(|d| {
                matches!(
                    d.run_notes.instead,
                    Some(trace7_rules::cards::selection::Instead::TrashTopRd(_))
                ) || d
                    .modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::ReplaceRevealTrash(_)))
            })
        {
            return Some(128);
        }
        if self.corp()
            && !mode.is_empty()
            && let Some(focus) = &self.view.focus
            && let Some(d) = rules(focus)
            && d.damage_mode() == Some(mode)
        {
            let hit = self.strike(focus, d, self.view.runner.tags);
            return Some(
                if hit.damage > self.view.runner.hand_size as i64 || hit.damage >= 3 {
                    133
                } else {
                    0
                },
            );
        }
        if self.corp() {
            if let Some(score) = self.corp_prompt(a) {
                return Some(score);
            }
        } else if let Some(score) = self.runner_prompt(a) {
            return Some(score);
        }
        if let Some(i) = a.sub_index {
            // Price conditional stops the same way when picking the
            // row as when committing the credit to break it.
            let danger = if !self.corp()
                && self.level == ARCHITECT
                && a.sub_operation == Some(RowAction::Break)
            {
                self.break_priority(i)
                    .unwrap_or_else(|| self.threat(&a.row))
            } else {
                self.threat(&a.row)
            };
            return Some(if danger > 0 { 102 + danger } else { 0 });
        }
        if purpose == Some(PickPurpose::JackOut) && a.answer == Some(true) && self.escape_hit() {
            return Some(225);
        }
        if purpose == Some(PickPurpose::PreventDamage) {
            let amount = a
                .amount
                .unwrap_or_else(|| i64::from(a.answer == Some(true)));
            return Some(100 + amount);
        }
        if purpose == Some(PickPurpose::PreventTrash) && !self.corp() {
            // Only threatened copies we can still pay for appear here.
            // Preserve the one that would be most expensive to reinstall.
            return Some(100 + a.id.and_then(|p| p.card().cost).map_or(0, i64::from));
        }
        if purpose == Some(PickPurpose::Discard) || !self.corp() && self.pays_with_grip(a) {
            return Some(if self.corp() {
                self.discard_from_hq(a)
            } else {
                self.discard_from_grip(a)
            });
        }
        if purpose == Some(PickPurpose::Run) && mode != "decline" && !mode.is_empty() {
            return Some(self.run(mode, 0));
        }
        if a.answer == Some(true)
            && matches!(
                purpose,
                Some(PickPurpose::RemoveTags | PickPurpose::PreventTags)
            )
        {
            return Some(124);
        }
        // A free, generic yes/no is useful at a choice prompt. In a
        // priority window an unclassified option has no stated benefit.
        if self.generic_yes(a) {
            return Some(97);
        }
        // Only a policy that has evaluated the whole group should opt
        // out of later decisions. In Archives the local No can itself
        // cover other tools for this card, so preserve that exact answer.
        if a.decline_scope().is_some() {
            return Some(if a.answer == Some(false) { 96 } else { 0 });
        }
        if closes_selection(a) {
            return Some(96);
        }
        if purpose == Some(PickPurpose::Access)
            && !self.corp()
            && let Some(score) = self.breach_order(a)
        {
            return Some(score);
        }
        if (a.advances_target() || purpose == Some(PickPurpose::Access)) && agenda(a) {
            let points = if purpose == Some(PickPurpose::Access) && !self.corp() {
                let from_archives = a
                    .card
                    .as_ref()
                    .is_some_and(|uid| self.view.corp.discard.iter().any(|p| p.uid == *uid));
                a.id.and_then(|id| prizes::prize(id, from_archives))
                    .unwrap_or(0)
            } else {
                0
            };
            return Some(128 + points as i64);
        }
        if purpose == Some(PickPurpose::Install) && self.corp() && agenda(a) {
            return Some(117);
        }
        if !self.corp()
            && let Some(score) = self.directive_pick(a)
        {
            return Some(score);
        }
        if matches!(
            purpose,
            Some(PickPurpose::Recover | PickPurpose::Install | PickPurpose::Search)
        ) && rules(a).is_some_and(income)
        {
            return Some(110);
        }
        if mode == "gain" || mode == "pay" {
            return Some(94);
        }
        if mode == "draw" && self.hand.len() < 3 {
            return Some(95);
        }
        Some(30)
    }
}
