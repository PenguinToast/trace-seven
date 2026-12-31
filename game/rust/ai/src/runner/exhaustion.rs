//! Price the Corp's mandatory draw separately from a draw past the
//! end of R&D. Resource installs and activations share the same clicks.
use super::*;
use trace7_rules::{
    Side,
    cards::{CorpEffect, Event, effects, orders::Batch},
};

fn ready(a: &Offer) -> bool {
    !a.secondary && !a.early_answer && !a.play_warning
}

fn corp_draw(a: &Offer) -> Option<i64> {
    let steps = match a.kind {
        OfferKind::Play => rules(a)?.play,
        OfferKind::Ability => a.direct_ability()?.effects(),
        _ => return None,
    };
    match steps {
        [Effect::DrawTogether(n) | Effect::DrawFor(Side::Corp, n)] => Some(i64::from(*n)),
        _ => None,
    }
}

fn repeatable(a: &Offer) -> bool {
    a.kind == OfferKind::Ability && a.direct_ability().is_some_and(Seat::tagged_activation)
}

fn start_refill(card: &Seen) -> bool {
    card.rezzed && !card.suppressed && card.id.is_some_and(crate::corp::recycler)
}

fn access_refill(id: PrintId) -> bool {
    [
        Event::Accessed,
        Event::AccessedOutsideArchives,
        Event::AccessedInstalled,
    ]
    .into_iter()
    .any(|event| {
        effects(id, event).any(|e| matches!(e, Effect::Corp(CorpEffect::Batch(Batch::BottomHq))))
    })
}

impl Seat<'_> {
    // A face-up paid recycling ability can resolve before the mandatory draw.
    // Its existence limits the finish, not the value of individual mills.
    pub(super) fn visible_recycler(&self) -> bool {
        self.view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| p.rezzed && !p.suppressed)
            .any(|p| {
                p.id.is_some_and(crate::corp::recycler)
                    || rules(p).is_some_and(|d| {
                        d.abilities.iter().any(|a| {
                            a.cost.clicks().unwrap_or_default() == 0
                                && a.effects()
                                    .iter()
                                    .any(|e| matches!(e, Effect::Corp(CorpEffect::Recycle(1..))))
                        })
                    })
            })
    }

    // A scored ability (or its copy on a Current) can cover the mandatory
    // draw, but cannot move a prize during the Runner's turn. A mill puts
    // cards into Archives even when the pile is currently empty.
    fn can_refill_before_draw(&self, milled: i64) -> bool {
        let corp = &self.view.corp;
        self.visible_recycler()
            || (milled > 0 || !corp.discard.is_empty())
                && corp
                    .scored
                    .iter()
                    .filter(|p| !p.suppressed)
                    .filter_map(|p| p.id)
                    .chain(corp.active_current)
                    .any(crate::corp::replenishes_at_start)
    }

    // End and start windows occur before the mandatory draw. Reserve
    // grip for known hits, spending only uncommitted clicks to refill.
    fn reaches_mandatory_draw(&self, grip: i64, spare: i64) -> bool {
        spare >= 0
            && (self.flatline_blocked()
                || self.grip_after_draws(grip, spare) >= self.turn_end_hit() + self.start_damage())
    }

    // A free first-success draw can force a loss before access. An
    // empty but open central is a valid destination for that reward.
    fn force_last_draw(&self) -> Option<usize> {
        if !self.view.central_runs.is_empty() {
            return None;
        }
        if !self.identity_rules().any(|d| {
            d.optional_choice(trace7_rules::Event::FirstCentralSuccess, Default::default())
            .is_some_and(|q| {
                matches!(q.yes.instructions(), Some([Effect::DrawFor(Side::Corp, n)]) if i64::from(*n) > self.view.corp.deck)
                    && q.side == Side::Runner && q.yes.price.credits == 0 && q.yes.price.clicks == 0
            })
        })
        {
            return None;
        }
        self.view.offers.iter().position(|a| {
            ready(a)
                && a.kind == OfferKind::Run
                && a.server.as_deref().is_some_and(|name| {
                    matches!(name, "rd" | "hq" | "archives")
                        && self.arrival_succeeds(name)
                        && self.server(name).ice.is_empty()
                        && self.server(name).root.is_empty()
                })
        })
    }

    // A final countdown or a score can resolve before the draw. The
    // normal score window counts free counters but no action clicks
    // on an empty deck. Without a list, respect any advanced candidate.
    fn can_act_before_draw(&self, site: &Server) -> bool {
        if site.root.iter().any(|p| {
            p.rezzed
                && !p.suppressed
                && p.counters.power == 1
                && p.id.is_some_and(|id| {
                    crate::income::countdown(id).is_some() && self.clock_pays(id, 1)
                })
        }) {
            return true;
        }
        if !site.id.starts_with("remote")
            || !site.root.iter().any(|p| {
                !p.cannot_score
                    && self.may_hold_agenda(p)
                    // A passed scoring window weakens a bluff, never an
                    // identified agenda. Use the same evidence when deciding
                    // to wait as when pricing a run that would refill R&D.
                    && !(self.unknown_prize(p)
                        && self.memory.knowledge.unchanged_threat(self.view, p))
                    && (self.opponent.is_some() || p.counters.advancement > 0)
            })
        {
            return false;
        }
        if self.opponent.is_none() {
            return true;
        }
        let window = self.score_window(site);
        if self.view.corp.deck == 0 {
            // A score before the mandatory draw can change the outcome.
            window.ready > 0.
        } else {
            // The forecast also includes clicks *after* the draw. A
            // possible nonwinning score still merits contesting this
            // remote, but it needn't justify refilling R&D elsewhere.
            window.wins > 0.
        }
    }

    fn threat_before_draw(&self) -> bool {
        self.view
            .servers
            .iter()
            .any(|site| self.can_act_before_draw(site))
    }

    pub(super) fn one_hand_left(&self) -> bool {
        let corp = &self.view.corp;
        corp.deck + corp.hand_size as i64 <= corp.limit
    }

    // Repeated returns can cycle the whole pool through one hand, or
    // at least double a dwindling R&D while HQ is still full.
    fn can_cycle_hq(&self) -> bool {
        let corp = &self.view.corp;
        corp.hand_size > 0 && (self.one_hand_left() || corp.deck <= corp.hand_size as i64)
    }

    // Waiting only helps if the Corp needs this run to replace a draw.
    fn can_wait_out_refill(&self) -> bool {
        self.view.mission.is_none()
            && self.view.heist.is_none()
            && !self.can_refill_before_draw(0)
            && !self.threat_before_draw()
            && self.can_wait(self.hand.len() as i64, self.credits)
    }

    /// Trashing can give the Corp a draw it could not replace by waiting.
    /// The campaign also pays out at the start before the first failed
    /// mandatory draw. If it empties by then it can recycle on its own.
    pub(crate) fn would_sustain_on_trash(&self, card: &Seen) -> bool {
        if self.level != ARCHITECT || !card.rezzed || card.suppressed {
            return false;
        }
        let Some(id) = card.id else { return false };
        let returns = definition(id)
            .and_then(|d| d.optional_choice(Event::TrashedRezzed, Default::default()))
            .is_some_and(|q| {
                q.side == Side::Corp
                    && matches!(
                        q.yes.instructions(),
                        Some([Effect::RecycleSelfFromArchives])
                    )
            });
        returns
            && !crate::income::empties_by_start(card, self.view.corp.deck + 1)
            && self.can_wait_out_refill()
    }

    // A return can replace the mandatory draw well before R&D is small.
    // Look for consecutive HQ successes with blank samples on both of
    // the last two draws. Multiaccess in a single visit counts only once.
    fn repeated_hq_misses(&self) -> bool {
        use trace7_rules::observation::{HqChange, RunEvent};
        let v = self.view;
        if v.corp_shuffles < 2 {
            return false;
        }
        let mut runs = v.run_events.iter().rev().filter_map(|event| match event {
            RunEvent::Outcome {
                server, success, ..
            } => Some(*success && server == "hq"),
            _ => None,
        });
        if runs.next() != Some(true) || runs.next() != Some(true) {
            return false;
        }
        let mut samples = [false; 2];
        for &(draws, change) in v.hq_changes.recent.iter().rev() {
            let age = v.corp_draws.saturating_sub(draws);
            if age > 2 {
                break;
            }
            match change {
                // Additional arrivals can introduce prizes beyond what
                // the ice can hide. A known nonagenda cannot do that.
                HqChange::Arrived(None) => return false,
                HqChange::Seen(id) | HqChange::Arrived(Some(id))
                    if id.card().kind == Kind::Agenda =>
                {
                    return false;
                }
                HqChange::Seen(_) if age > 0 => samples[age as usize - 1] = true,
                _ => {}
            }
        }
        samples == [true; 2]
    }

    /// An encounter can replace the next draw on the way to either
    /// central. Check what survives before projecting away card titles.
    pub(super) fn would_sustain_on_passage(
        &self,
        site: &Server,
        returned: usize,
        quota: ProjectedAccess,
        via: Option<PrintId>,
    ) -> bool {
        if returned == 0 || !(self.can_cycle_hq() || site.id == "hq" && self.repeated_hq_misses()) {
            return false;
        }
        let memory = &self.memory.knowledge;
        let agenda_in_reach = match site.id.as_str() {
            // HQ is sampled at random. The Runner can still know an
            // agenda remains without knowing which one the Corp kept.
            "hq" => {
                memory
                    .known_hq()
                    .filter(|id| id.card().kind == Kind::Agenda)
                    .count()
                    > returned
            }
            // Shuffling loses the order, but a full breach still covers a
            // known agenda in R&D or one leaving a completely emptied HQ.
            "rd" => {
                self.access_width(true, quota, via) >= self.view.corp.deck + returned as i64
                    && (memory
                        .depths()
                        .iter()
                        .flatten()
                        .any(|id| id.card().kind == Kind::Agenda)
                        || returned == self.view.corp.hand_size
                            && memory.known_hq().any(|id| id.card().kind == Kind::Agenda))
            }
            _ => return false,
        };
        !agenda_in_reach && self.can_wait_out_refill()
    }

    /// A recurring start-of-turn return works even if the Runner waits.
    /// An access trigger needs another visit. Prioritize it when the Corp
    /// can cycle the entire remaining pool through one hand. Moving cards
    /// from HQ to R&D must not change that estimate during the access.
    pub(crate) fn refill_target(&self, card: &Seen) -> bool {
        self.level == ARCHITECT
            && self.view.mission.is_none()
            && self.view.heist.is_none()
            && (start_refill(card)
                || self.one_hand_left()
                    && !card.suppressed
                    && card.print().is_some_and(access_refill))
    }

    fn known_upgrade(&self, card: &Seen) -> Option<PrintId> {
        card.print()
            .or_else(|| self.memory.knowledge.known_root(&card.uid))
            .filter(|id| id.card().kind == Kind::Upgrade)
    }

    fn would_remove_upgrade(
        &self,
        site: &Server,
        card: &Seen,
        id: PrintId,
        funds: access::Funding,
    ) -> bool {
        let known = Seen {
            seen_id: Some(id),
            ..card.clone()
        };
        self.enter_root(site, funds)
            .and_then(|arrival| self.root_investment(&known, arrival))
            .is_some()
    }

    // A root can give a refill run a separate objective, but only
    // count a known copy we would take with the funds left at access.
    pub(super) fn has_root_target(&self, site: &Server, funds: access::Funding) -> bool {
        site.root.iter().any(|card| {
            self.known_upgrade(card)
                .is_some_and(|id| self.would_remove_upgrade(site, card, id, funds))
        })
    }

    /// A blind sample can keep the same cards circulating. Before the
    /// Corp moves them, even a larger pool is at risk when returning HQ
    /// can at least double R&D. Save up for removal on the way in.
    pub(super) fn would_sustain_on_access(&self, site: &Server, funds: access::Funding) -> bool {
        if site.id != "hq" || !self.can_cycle_hq() {
            return false;
        }
        let leaves_refill = site.root.iter().any(|card| {
            !card.suppressed
                && self.known_upgrade(card).is_some_and(|id| {
                    access_refill(id) && !self.would_remove_upgrade(site, card, id, funds)
                })
        });
        leaves_refill
            && self.can_wait_out_refill()
            && !self
                .memory
                .knowledge
                .known_hq()
                .any(|id| id.card().kind == Kind::Agenda)
    }

    // Only the pool left after removal and its reactions can pay for
    // prevention on the next turn. End-of-turn damage is unpreventable.
    fn can_wait(&self, grip: i64, cash: i64) -> bool {
        use trace7_rules::cards::behavior::Damage;
        let mut other = self.turn_end_hit();
        let mut net = 0;
        for (kind, n) in self.start_hits() {
            if kind == Damage::Net {
                net += i64::from(n);
            } else {
                other += i64::from(n);
            }
        }
        self.flatline_blocked()
            || grip.min(self.view.runner.limit)
                >= other + (net - self.with_defense_bank(cash, |s| s.net_guard(net))).max(0)
    }

    fn contest_recycling(&self) -> Option<usize> {
        // Earlier in the game, value the removal during normal route
        // selection. Only displace other plans at the last draw.
        if self.view.corp.deck > 1 {
            return None;
        }
        self.view.offers.iter().position(|run| {
            if !ready(run) || run.kind != OfferKind::Run {
                return false;
            }
            let Some(name) = run.server.as_deref().filter(|id| id.starts_with("remote")) else {
                return false;
            };
            let site = self.server(name);
            let [card] = site.root.as_slice() else {
                return false;
            };
            if !start_refill(card) || self.breach_reward(name).is_some() {
                return false;
            }
            let Some(funds) = self.open_arrival(site, run) else {
                return false;
            };
            let Some(after) = self
                .tool_trash(card, funds)
                .or_else(|| self.purchase(card, true, false, funds))
            else {
                return false;
            };
            self.can_wait(after.cards, after.cash)
                && self.safe_removal(site, run, card, funds, after)
        })
    }

    /// With R&D already empty the Runner can win without giving the Corp
    /// an encounter, success or access trigger. Reassess after every click.
    pub(super) fn protect_last_draw(&self) -> Option<usize> {
        let recycling = self.can_refill_before_draw(0);
        if self.view.corp.deck > 0 && !recycling {
            return None;
        }
        if let Some(i) = self.exhaust_rd() {
            return Some(i);
        }
        let basic = |kind| {
            self.view
                .offers
                .iter()
                .position(|a| ready(a) && a.kind == kind)
        };
        let credit = basic(OfferKind::Credit)?;
        if self.threat_before_draw() {
            return None;
        }
        if let Some((i, true)) = self.finishing_run() {
            return Some(i);
        }
        if recycling {
            return self.contest_recycling();
        }
        let grip = self.hand.len() as i64;
        if self.can_wait(grip, self.credits) {
            return Some(credit);
        }
        if self.available_draws(1) > 0
            && self.can_wait(self.grip_after_draws(grip, self.clicks), self.credits)
        {
            return basic(OfferKind::Draw);
        }
        None
    }

    /// Extra draws win immediately. Otherwise exhaust R&D with a legal
    /// draw and/or enough repeatable mills, including the two setup
    /// purchases if necessary. Recheck the offers after each action.
    pub(super) fn exhaust_rd(&self) -> Option<usize> {
        let deck = self.view.corp.deck;
        let menu = &self.view.offers;
        let draws = || {
            menu.iter()
                .enumerate()
                .filter(|(_, a)| ready(a))
                .filter_map(|(i, a)| Some((i, corp_draw(a)?)))
        };
        if let Some((i, _)) = draws().find(|&(_, n)| n > deck) {
            return Some(i);
        }
        if let Some(i) = self.force_last_draw() {
            return Some(i);
        }
        if deck == 0 || deck > self.clicks && !draws().any(|(_, n)| n + self.clicks >= deck) {
            return None;
        }
        let mill = self.mill_setup();
        for (i, n) in draws() {
            if self.can_refill_before_draw(deck - n) {
                continue;
            }
            let a = &menu[i];
            let (clicks, cash) = if n == deck {
                (0, 0)
            } else if let Some((_, clicks, cash)) = mill {
                (clicks, cash)
            } else {
                continue;
            };
            let play = i64::from(a.kind == OfferKind::Play);
            let spare = self.clicks - clicks - a.click_cost.max(play) - (deck - n);
            let grip = self.hand.len() as i64 - clicks - play;
            let both = a.kind == OfferKind::Play
                && rules(a).is_some_and(|d| matches!(d.play, [Effect::DrawTogether(_)]));
            let refill = if both {
                n.min(self.view.runner.deck)
                    .min(self.view.runner.draw_limit.map_or(n, |cap| cap as i64))
            } else {
                0
            };
            if cash + cost(a) <= self.credits
                && spare >= 0
                && (self.reaches_mandatory_draw(grip, spare)
                    || self.reaches_mandatory_draw(grip + refill, 0))
            {
                return Some(i);
            }
        }
        let (i, clicks, cash) = mill?;
        (self.credits >= cash
            && !self.can_refill_before_draw(deck)
            && self.reaches_mandatory_draw(
                self.hand.len() as i64 - clicks,
                self.clicks - clicks - deck,
            ))
        .then_some(i)
    }

    /// First action and setup cost. The actual play offers enforce the
    /// central success requirement. A delayed tag cannot fund this turn.
    fn mill_setup(&self) -> Option<(usize, i64, i64)> {
        let menu = &self.view.offers;
        if let Some(i) = menu.iter().position(|a| ready(a) && repeatable(a)) {
            return Some((i, 0, 0));
        }
        let play = |test: fn(&Definition) -> bool| {
            menu.iter()
                .position(|a| ready(a) && a.kind == OfferKind::Play && rules(a).is_some_and(test))
        };
        let mut installs = [None; 2];
        if !self.mill_installed() {
            installs[0] = Some(play(Self::tagged_mill)?);
        }
        if !self.view.runner.tagged() {
            installs[1] = Some(play(|d| d.modifiers.contains(&Modifier::AlwaysTagged))?);
        }
        let first = installs[0].or(installs[1])?;
        let (mut clicks, mut credits) = (0, 0);
        for i in installs.into_iter().flatten() {
            clicks += menu[i].click_cost.max(1);
            credits += cost(&menu[i]);
        }
        Some((first, clicks, credits))
    }

    // Some decks attack the size of R&D by spending clicks while
    // tagged. Protection and a dependable tag make the engine repeatable.
    pub(crate) fn tagged_mill(d: &Definition) -> bool {
        d.abilities.iter().any(Self::tagged_activation)
    }

    fn tagged_activation(a: &trace7_rules::cards::Ability) -> bool {
        use trace7_rules::cards::ability::Requirement;
        matches!(a.cost, Cost::Click(1))
            && !a.once
            && a.extra.is_none()
            && a.requirement == Some(Requirement::Tagged)
            && matches!(a.effects(), [Effect::TrashTopRd])
    }

    pub(super) fn mill_this_turn(&self) -> bool {
        self.view.corp.deck > 0
            && self
                .mill_setup()
                .is_some_and(|(_, clicks, cash)| clicks < self.clicks && cash <= self.credits)
    }

    fn guards_mill(d: &Definition) -> bool {
        d.modifiers.iter().any(|m| {
            matches!(
                m,
                Modifier::ProtectOtherResources | Modifier::ResourceTrashCredits(1..)
            )
        })
    }

    pub(super) fn defend_mill(&self) -> Option<usize> {
        if self.view.corp.deck <= 0 || !self.view.offers.iter().any(repeatable) {
            return None;
        }
        self.view.offers.iter().position(|a| {
            ready(a)
                && a.kind == OfferKind::Play
                && rules(a).is_some_and(Self::guards_mill)
                && !self.fatal_tag_swap(self.view.runner.tags)
                && self.tag_damage_at(self.view.runner.tags, true) < self.hand.len() as i64
        })
    }

    pub(super) fn mill_installed(&self) -> bool {
        self.rig()
            .filter_map(|p| p.live_text())
            .any(Self::tagged_mill)
    }

    fn end_tag(id: PrintId) -> bool {
        use trace7_rules::cards::{Event, effects};
        id.card().kind == Kind::Resource
            && effects(id, Event::DelayedTurnEnd).any(|e| matches!(e, Effect::Tag(1..)))
    }

    pub(super) fn mill_component(&self, id: PrintId, d: &Definition) -> Option<i64> {
        if self.level != ARCHITECT || id.card().kind != Kind::Resource {
            return None;
        }
        let permanent = d.modifiers.contains(&Modifier::AlwaysTagged);
        let protect = Self::guards_mill(d);
        let source = |p| {
            definition(p).is_some_and(|d| d.modifiers.contains(&Modifier::AlwaysTagged))
                || Self::end_tag(p)
        };
        if Self::tagged_mill(d) {
            if self.mill_installed() || self.view.corp.deck == 0 {
                return Some(0);
            }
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

    pub(super) fn mill_install(&self, id: PrintId, d: &Definition) -> Option<i64> {
        self.mill_install_at(id, d, self.clicks)
    }

    fn mill_install_at(&self, id: PrintId, d: &Definition, clicks: i64) -> Option<i64> {
        let value = self.mill_component(id, d)?;
        let tagged = self.view.runner.tagged();
        // With three clicks the Corp can buy two credits and trash an
        // unguarded last-click install before its first activation.
        if Self::tagged_mill(d)
            && clicks <= 1
            && tagged
            && !self
                .rig()
                .filter_map(|p| p.live_text())
                .any(Self::guards_mill)
        {
            return Some(0);
        }
        // Keep the permanent tag in grip until the tag can be used.
        if d.modifiers.contains(&Modifier::AlwaysTagged)
            && !tagged
            && (!self.mill_installed() || clicks <= 1)
        {
            return Some(0);
        }
        Some(value)
    }

    pub(super) fn enables_mill(&self, cash: i64, clicks: i64) -> bool {
        use trace7_rules::cards::Condition;
        self.level == ARCHITECT
            && self.view.central_runs.is_empty()
            && self.hand.iter().filter_map(|p| p.id).any(|id| {
                id.card().kind == Kind::Resource
                    && self
                        .uncommitted_install(id, InstallWindow::Current, None)
                        .is_some_and(|fee| cash >= fee)
                    && definition(id).is_some_and(|d| {
                        Self::tagged_mill(d)
                            && self
                                .mill_install_at(id, d, clicks)
                                .is_some_and(|score| score > 0)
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
        } else if deck == n && !self.can_refill_before_draw(0) {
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
        let deck = self.view.corp.deck;
        if deck <= 0 {
            return Some(-1);
        }
        let grip = self.hand.len() as i64;
        if !self.reaches_mandatory_draw(grip, self.clicks - 1)
            && self.reaches_mandatory_draw(grip, self.clicks)
        {
            return Some(0);
        }
        if Self::tagged_activation(ability) {
            if self.reaches_mandatory_draw(grip, self.clicks - deck)
                && !self.can_refill_before_draw(deck)
            {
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
        Some(if deck == 1 && !self.can_refill_before_draw(1) {
            400
        } else {
            61
        })
    }
}
