//! Easy and Medium compare the whole menu directly. Carry hundredths
//! through route comparisons: the 0.65 rez pressure and 0.36 entry tax
//! can put two plans only 0.01 apart, before seeded variation.
use super::*;
use trace7_rules::cards::{CorpEffect, Cost, Event, Run, ability::Requirement, effects};

pub(super) fn rd_trash_width(d: &Definition) -> Option<i64> {
    match d.run_notes.instead? {
        trace7_rules::cards::selection::Instead::TrashTopRd(n) => Some(i64::from(n)),
        _ => None,
    }
}

pub(crate) fn printed_break(ice: &Seen, runner: &Player) -> Option<(i64, i64)> {
    ice.printed_break_price(runner, None)
        .filter(|&cost| cost != (0, 0))
}

/// The source's printed hit fires on every exit (including a failed run),
/// unless play ends during access. Core damage also lowers the grip limit.
#[derive(Clone, Copy, Default)]
pub(super) struct ExitDamage {
    pub cards: i64,
    pub core: i64,
}

impl ExitDamage {
    /// The run source charges this price even when the Corp stops the run.
    pub(super) fn price(&self) -> i64 {
        100 * self.cards + 280 * self.core
    }

    pub(super) fn against(mut self, seat: &Seat<'_>, grip: i64) -> Self {
        if self.cards > grip && seat.flatline_blocked() {
            self.cards = grip.max(0);
            self.core = self.core.min(self.cards);
        }
        self
    }
}

pub(super) fn exit_damage(via: Option<PrintId>) -> ExitDamage {
    let mut hit = ExitDamage::default();
    if let Some(id) = via {
        for effect in effects(id, Event::OwnRunEnded) {
            let (kind, n) = match effect {
                Effect::Damage(kind, n) | Effect::UnpreventableDamage(kind, n) => {
                    (kind, i64::from(n))
                }
                Effect::DamageCost(kind, n) => (kind, i64::from(n)),
                _ => continue,
            };
            hit.cards += n;
            if kind == trace7_rules::cards::behavior::Damage::Core {
                hit.core += n;
            }
        }
    }
    hit
}

impl Seat<'_> {
    pub(crate) fn pending_exit_damage(&self, grip: i64) -> i64 {
        exit_damage(self.view.run.as_ref().and_then(|r| r.source))
            .against(self, grip)
            .cards
    }
}

/// Public resources still available after initiating the run. Discarding
/// the event changes both grip size and possible damage results.
#[derive(Clone, Copy)]
pub(super) struct Entry<'a> {
    pub event: Option<PrintId>,
    pub clicks: i64,
    pub cash: i64,
    pub setup: preparation::Step<'a>,
    /// Taking a stop-only click break can let the Corp install more ice.
    pub pending_install: bool,
}

/// A tag from entering ice can fund a stop before subroutines matter.
/// Keep per-run protection separate from expendable cards, which stay
/// spent on a follow-up run. A bypass never enters this calculation.
#[derive(Clone, Copy, Default)]
pub(super) struct EncounterTags {
    attempted: bool,
    spent: usize,
}

impl EncounterTags {
    pub(super) fn next_run(&mut self) {
        self.attempted = false;
    }

    pub(super) fn enter(
        &mut self,
        seat: &Seat<'_>,
        site: &str,
        ice: &Seen,
        via: Option<PrintId>,
    ) -> Option<LayerCost<'static>> {
        use trace7_rules::cards::{Modifier, selection::TagOffer};
        use trace7_rules::observation::row::EncounterTag;

        let entry = LayerCost::enter(ice);
        let Some(tag) = ice.encounter_tag() else {
            return Some(entry);
        };
        if !seat.tag_stops_run(site) {
            return Some(entry);
        }
        // Paying a tag as a cost cannot be replaced by preventing it.
        let EncounterTag::Effect(count) = tag else {
            return None;
        };
        if via
            .and_then(definition)
            .is_some_and(|d| d.modifiers.contains(&Modifier::PreventTagsOnOwnRun))
        {
            return Some(entry);
        }
        let first = !std::mem::replace(&mut self.attempted, true)
            && seat
                .view
                .runner
                .active_identity
                .and_then(definition)
                .is_some_and(|d| d.modifiers.contains(&Modifier::PreventFirstTagEachRun));
        let mut remaining = count.saturating_sub(u8::from(first));
        if remaining == 0 {
            return Some(entry);
        }
        let mut price = None;
        let mut skipped = self.spent;
        for p in seat.rig().filter(|p| !p.suppressed) {
            let Some(id) = p.id.filter(|id| {
                definition(*id).is_some_and(|d| d.triggers.iter().any(|t| t.on == Event::BeforeTag))
            }) else {
                continue;
            };
            // A repeatable paid response needs ordinary funds at this
            // layer. Other visible responses give one chance per copy.
            if let Some(unit) = effects(id, Event::BeforeTag).find_map(|e| match e {
                Effect::ChooseTags(TagOffer::PayToAvoid(n)) => Some(i64::from(n)),
                _ => None,
            }) {
                price = Some(unit);
            } else if skipped > 0 {
                skipped -= 1;
            } else {
                self.spent += 1;
                remaining -= 1;
                if remaining == 0 {
                    return Some(entry);
                }
            }
        }
        Some(entry.with_pool(price? * i64::from(remaining)))
    }
}

/// Accepting a tag to continue the encounter leaves a tag-only layer
/// passable. Budget the cost of clearing the additional tag if that
/// is cheaper than breaking it. The first tag carries a separate risk.
pub(super) fn tag_passage(ice: &Seen, runner: &Player) -> Option<i64> {
    if !ice
        .subs
        .iter()
        .filter(|r| r.unresolved())
        .all(|s| s.effect.tag)
    {
        return None;
    }
    let trace7_rules::observation::row::EncounterTag::Cost(n) = ice.encounter_tag()? else {
        return None;
    };
    Some(runner.basic_remove_tag_cost() * i64::from(n))
}

#[test]
fn projected_passage_uses_the_seats_current_clearance_price() {
    let id = trace7_rules::id("funhouse").unwrap();
    let mut ice = Seen {
        id: Some(id),
        subs: trace7_rules::observation::row::printed_rows(id, None),
        ..Default::default()
    };
    let runner = Player {
        remove_tag_price: Some(3),
        ..Default::default()
    };
    assert_eq!(tag_passage(&ice, &runner), Some(3));
    ice.subs[0].broken = true;
    assert_eq!(tag_passage(&ice, &runner), Some(3));
    ice.suppressed = true;
    assert_eq!(tag_passage(&ice, &runner), None);
}

pub(super) fn odd_cost_stop(ice: &Seen) -> bool {
    ice.subs.iter().any(|row| {
        !row.broken
            && !row.fired
            && !row.effect.safe_to_fire
            && row.effect.extra_condition == Some("endOnOddCost")
    })
}

pub(super) fn even_cost(face: &Seen) -> bool {
    printed(face).and_then(|p| p.cost).unwrap_or_default() % 2 == 0
}

/// Count only unconditional printed gains. Unresolved choices and
/// callbacks need an actual decision before the money is available.
pub(super) fn gain_on(source: Option<PrintId>, event: Event) -> i64 {
    source
        .into_iter()
        .flat_map(|id| effects(id, event))
        .map(|effect| match effect {
            Effect::Gain(n) => i64::from(n),
            _ => 0,
        })
        .sum()
}

/// Value a physical or proposed installation under the same conditions.
pub(super) fn first_success_reward(id: PrintId, r: &Player) -> (i64, i64) {
    use trace7_rules::cards::Response;
    let (mut draw, mut cash) = (0, 0);
    for e in effects(id, Event::FirstSuccessfulRun) {
        match e {
            Effect::Draw(n) => draw += i64::from(n),
            Effect::Gain(n) => cash += i64::from(n),
            Effect::Runner(RunnerEffect::Response(Response::DigitalOrLink { link, gain }))
                if r.link >= i64::from(link)
                    || r.identity
                        .is_some_and(|id| id.card().has_subtype("digital")) =>
            {
                cash += i64::from(gain);
            }
            _ => {}
        }
    }
    (draw, cash)
}

/// Income paid on success is available for access, unlike an end-of-run
/// payout. Neither can pay for a preceding encounter.
pub(super) fn success_income(via: Option<PrintId>) -> i64 {
    gain_on(
        via.filter(|id| id.card().kind == Kind::Event),
        Event::SuccessfulRun,
    )
}

/// A successful event can grant a distinct income choice per passed
/// layer. The menu permits each reward only once, even behind more ice.
pub(super) fn success_income_at(via: Option<PrintId>, layers: usize) -> i64 {
    use trace7_rules::cards::modes::{Count, Reward};
    let choice = Seat::success_menu(via)
        .filter(|m| matches!(m.count, Count::IcePassed { .. }) && m.limit(layers) > 0)
        .and_then(|m| {
            m.choices.iter().find_map(|o| match o.reward {
                Reward::Gain(n) => Some(i64::from(n)),
                _ => None,
            })
        });
    success_income(via) + choice.unwrap_or_default()
}

/// The same success projection applies before agreeing to a final
/// encounter toll and after passing the ice. End-of-run credits protect
/// the Runner from responses but cannot fund a steal in this breach.
pub(super) struct SuccessBudget {
    pub corp: i64,
    pub funds: access::Funding,
    pub bank: i64,
    pub drawn: i64,
}

/// A hypothetical card without a selected ability can be priced only
/// when it has one opening. A live run carries the resolved instruction.
#[cfg(test)]
pub(super) fn source_run(via: PrintId) -> Option<&'static Run> {
    let d = definition(via)?;
    let mut plans = d
        .play_runs()
        .take(1)
        .chain(d.run_abilities().map(|(_, step)| step));
    let plan = plans.next()?;
    plans.next().is_none().then_some(plan.run)
}

impl Seat<'_> {
    /// Estimate the cash recoverable through a currently open central.
    /// A designated server can pay on successive runs even after access
    /// is exhausted. Count only the requested number of successes.
    pub(super) fn open_designated_income(&self, id: PrintId, runs: i64) -> i64 {
        let Some((load, take)) = central::designated_balance(id) else {
            return 0;
        };
        if self.view.servers.iter().any(|site| {
            matches!(site.id.as_str(), "rd" | "hq" | "archives")
                && site.ice.is_empty()
                && self.arrival_succeeds(&site.id)
        }) {
            load.min(take * runs)
        } else {
            0
        }
    }

    /// A card that funds an early run can support an opening even
    /// before the first specialist arrives. Value the actual transfer,
    /// including the cost of clearing its tags.
    pub(crate) fn opening_run_funding(&self, id: PrintId) -> bool {
        let Some(d) = definition(id) else {
            return false;
        };
        let Some(fee) = self.opening_price(id) else {
            return false;
        };
        if fee > self.credits || d.has_play_restrictions() {
            return false;
        }
        // Install and run twice. Compare the net return with three
        // basic credits without assuming the rest of the balance pays.
        if self.open_designated_income(id, 2) >= fee + 3 {
            return true;
        }
        if d.ai.iter().any(|h| matches!(h, Hint::RunFunding))
            && effects(id, Event::Installed)
                .any(|e| matches!(e, Effect::Load(n) if i64::from(n) > fee))
        {
            return true;
        }
        if id.card().kind != Kind::Event {
            return false;
        }
        let Some(step) = d.play_runs().next() else {
            return false;
        };
        let p = step.run;
        let net = d.success_transfer().map_or(0, |terms| {
            terms.payout(self.view.corp.credits).1
                - i64::from(terms.tags) * self.view.runner.basic_remove_tag_cost()
        });
        let payout = i64::from(p.gain_after)
            + i64::from(p.gain_after_success)
            + success_income(Some(id))
            + net;
        payout >= fee + 2
    }

    /// A successful-run draw only covers damage at the destination.
    /// Earlier costs still need real cards, including the toll to pass ice.
    pub(crate) fn access_cover(&self, server: &str, setup_draws: i64) -> i64 {
        let remaining = (self.view.runner.deck - setup_draws).max(0);
        let blocked = !self.arrival_succeeds(server);
        let draw = if blocked {
            0
        } else {
            self.first_success_bonus().0.min(remaining)
        };
        draw + self.raid_access_cover()
    }

    /// Installed rewards arrive once, even if the breach is replaced
    /// or the successful server has no card worth accessing.
    pub(super) fn first_success_bonus(&self) -> (i64, i64) {
        let r = &self.view.runner;
        if r.successful_run || self.memory.runs.successful() || !self.view.central_runs.is_empty() {
            return (0, 0);
        }
        let (mut draw, mut cash) = (0, 0);
        for id in self.rig().filter(|p| !p.suppressed).filter_map(|p| p.id) {
            let (d, c) = first_success_reward(id, r);
            draw += d;
            cash += c;
        }
        (draw.min(r.draw_limit.map_or(i64::MAX, |n| n as i64)), cash)
    }

    /// No server is quoted until the top card is revealed. Price only
    /// destinations available now, without spending unknown credits.
    pub(super) fn revealed_run(&self, a: &Offer) -> Option<i64> {
        if a.kind != "play"
            || !rules(a)?
                .ai
                .iter()
                .any(|h| matches!(h, Hint::StackFundedRun))
        {
            return None;
        }
        if self.view.runner.deck == 0 {
            return Some(0);
        }
        let top = self.view.stack.top.first();
        let plan = Run {
            credits: top.and_then(|p| p.card().cost).unwrap_or_default(),
            ..Run::ANY
        };
        self.view
            .offers
            .iter()
            .filter(|t| t.kind == "run" && !t.secondary && !t.early_answer && !t.play_warning)
            .filter_map(|t| {
                let score = self.route_cents(
                    t.server.as_deref()?,
                    a.id,
                    cost(a),
                    a.click_cost,
                    Some(&plan),
                    Launch::Prepared(preparation::Step {
                        draw: 1,
                        ..Default::default()
                    }),
                );
                // It replaces itself and may fund the approach. A live
                // destination prompt will use the actual credit amount.
                Some(if score > 0 { score + 35 } else { score })
            })
            .max()
    }

    pub(super) fn mode_draw(id: Option<PrintId>) -> i64 {
        use trace7_rules::cards::modes::Reward;
        Self::success_menu(id)
            .and_then(|m| {
                m.choices.iter().find_map(|o| match o.reward {
                    Reward::Draw(n) => Some(i64::from(n)),
                    _ => None,
                })
            })
            .unwrap_or_default()
    }

    pub(crate) fn success_menu(
        id: Option<PrintId>,
    ) -> Option<&'static trace7_rules::cards::modes::Menu> {
        let id = id?;
        let menu = definition(id)?.modes?;
        effects(id, Event::SuccessfulRun)
            .any(|e| matches!(e, Effect::Runner(RunnerEffect::ChooseModes)))
            .then_some(menu)
    }

    pub(super) fn success_budget(&self, grip: i64) -> Option<SuccessBudget> {
        let run = self.view.run.as_ref()?;
        let plan = run.instruction.as_ref();
        let mut corp = self.view.corp.credits;
        let (cash, drawn, reward) = if let Some(server) = self.projected_success() {
            let swing = self.success_swing(server, run.source, corp);
            corp -= swing.lost;
            let (first_success, first_cash) = self.first_success_bonus();
            let bonus = Self::mode_draw(run.source);
            let drawn = (first_success + bonus + plan.map_or(0, |p| i64::from(p.draw_on_success)))
                .min(self.view.runner.deck);
            let stored = run
                .source_handle
                .as_ref()
                .and_then(|uid| self.rig().find(|p| p.uid == *uid))
                .map_or(0, |p| {
                    p.counters
                        .credit
                        .min(plan.map_or(0, |r| i64::from(r.take_on_success)))
                });
            let cash = self.credits
                + swing.gained
                + first_cash
                + self.successful_run_income(server)
                + self.identity_income(server)
                + self.designated_income(server)
                + success_income_at(run.source, self.server(&run.server).ice.len())
                + stored;
            (
                cash,
                drawn,
                plan.map_or(0, |p| i64::from(p.gain_after_success)),
            )
        } else {
            (self.credits, 0, 0)
        };
        let after = plan.map_or(0, |p| i64::from(p.gain_after))
            + gain_on(run.source, trace7_rules::cards::Event::OwnRunEnded)
            + reward;
        Some(SuccessBudget {
            corp,
            drawn,
            bank: cash + after,
            funds: access::Funding {
                cash: if run.no_spend { 0 } else { cash },
                temporary: run.credits,
                cards: grip + drawn,
                ..Default::default()
            },
        })
    }
}

impl Entry<'_> {
    pub(super) fn loss(&self, ice: &Seen, budget: i64) -> Option<i64> {
        let pass = ice.pool_pass()?;
        pass.available(self.cash.min(budget)).then_some(pass.loss)
    }

    /// Fraction of the entry grip that would stop a random hit.
    /// Estimate additional draws from the unseen stack when available.
    fn odd_share(&self, seat: &Seat<'_>) -> f64 {
        let mut played = self.event;
        let mut total = self.setup.draw;
        let mut odd = if total <= 0 {
            0.
        } else {
            let rate = seat
                .remaining_stack()
                .and_then(|cards| {
                    let (mut odd, mut n) = (0, 0);
                    for (id, copies) in cards {
                        n += i64::from(copies);
                        if id.card().cost.unwrap_or_default() % 2 != 0 {
                            odd += i64::from(copies);
                        }
                    }
                    (n > 0).then(|| odd as f64 / n as f64)
                })
                .unwrap_or(0.5);
            total as f64 * rate
        };
        for face in seat.hand.iter() {
            if self.setup.consumes(face) {
                continue;
            }
            if played.is_some() && face.id == played {
                played = None;
                continue;
            }
            total += 1;
            odd += f64::from(!even_cost(face));
        }
        if total == 0 { 1. } else { odd / total as f64 }
    }

    pub(super) fn unbroken(
        &mut self,
        seat: &Seat<'_>,
        ice: &Seen,
        grip: i64,
        break_cost: Option<i64>,
        discard_stop: &mut f64,
        paid_clicks: &mut i64,
    ) -> Option<i64> {
        let consequences = || {
            ice.subs
                .iter()
                .filter(|r| !r.fired && !r.broken && !r.effect.safe_to_fire)
                .map(|r| &r.effect)
        };
        if odd_cost_stop(ice) {
            // Gamble on a random discard only when the rig has no
            // solution. Otherwise plan to fund the guaranteed break.
            if break_cost.is_some() || grip < 3 {
                return None;
            }
            let chance = self.odd_share(seat);
            if chance >= 1. {
                return None;
            }
            if seat.level == ARCHITECT {
                *discard_stop += (1. - *discard_stop) * chance;
                return Some(10 * seat.unbroken_damage(ice));
            }
            return Some(20);
        }
        let stops_run = |r: &trace7_rules::observation::Row| {
            let fx = &r.effect;
            (fx.end.is_some() && !(fx.end == Some("unless") && fx.damage.is_some())) || fx.no_steal
        };
        let unresolved = || {
            ice.subs
                .iter()
                .filter(|r| r.unresolved() && !r.effect.safe_to_fire)
        };
        let stops = unresolved().filter(|r| stops_run(r)).count();
        if stops > 0 {
            let (spent, _) = seat
                .native_break(ice, stops)
                .filter(|(clicks, _)| *clicks > 0)?;
            if spent > self.clicks {
                return None;
            }
            // Include possible new inward defenses when there are
            // enough clicks. Otherwise cover only the mandatory stops.
            let others = || unresolved().filter(|r| !stops_run(r));
            let install = others().position(|r| {
                r.effect.install_from.is_some()
                    && (r.effect.ice_only != Some("inward") || seat.possible_inward_ice())
            });
            let (all, _) = seat.native_break(ice, stops + usize::from(install.is_some()))?;
            let uncovered = all > self.clicks;
            let paid = if uncovered { spent } else { all };
            let covered = install.filter(|_| !uncovered);
            let mut risk = 10 * i64::from(uncovered);
            if seat.level == ARCHITECT {
                // Protect the rig and hand limit with spare slots in paid
                // batches only. Later layers still own the unspent clicks.
                let mut harm: Vec<_> = others()
                    .enumerate()
                    .filter(|(i, r)| Some(*i) != covered && (r.effect.core || r.effect.trash))
                    .map(|(_, r)| seat.threat(r))
                    .collect();
                harm.sort_unstable_by(|a, b| b.cmp(a));
                let reserved = stops + usize::from(covered.is_some());
                for (i, danger) in harm.into_iter().enumerate() {
                    if seat.native_break(ice, reserved + i + 1)?.0 > paid {
                        risk += danger;
                    }
                }
            }
            self.clicks -= paid;
            *paid_clicks += paid;
            self.pending_install |= uncovered;
            return Some(risk);
        }
        if Seat::pass_reserve(ice) > 0 {
            let lost = ice
                .subs
                .iter()
                .filter(|r| r.unresolved() && r.loses_clicks)
                .count();
            self.clicks = (self.clicks - lost as i64).max(0);
        }
        let damage = seat.unbroken_damage(ice);
        if damage > 0 && consequences().all(|fx| !fx.core && !fx.trash && !fx.tag) {
            return Some(10 * damage);
        }
        let danger = seat.ice_threat(ice);
        (danger < 75).then_some(if seat.level == APPRENTICE {
            danger / 2
        } else {
            danger
        })
    }
}

impl Seat<'_> {
    fn printed_break_limit(&self, ice: &Seen) -> Option<usize> {
        if ice.suppressed {
            return None;
        }
        rules(ice)?
            .modifiers
            .iter()
            .filter_map(|m| {
                m.printed_break_limit(
                    || ice.ice_advancement(),
                    || {
                        self.view.servers.iter().any(|s| {
                            s.id == "hq"
                                && s.ice.iter().any(|p| !p.uid.is_empty() && p.uid == ice.uid)
                        })
                    },
                )
            })
            .min()
            .map(|n| n.saturating_sub(ice.subs.iter().filter(|s| s.broken && !s.granted).count()))
    }

    pub(crate) fn breaks_needed(&self, ice: &Seen) -> usize {
        self.breaks_needed_after(ice, None)
    }

    pub(super) fn breaks_needed_after(&self, ice: &Seen, spare: Option<i64>) -> usize {
        if self.break_would_divert(ice) {
            return 0;
        }
        if Self::incomplete_damage(ice) > 0 {
            return ice.subs.iter().filter(|r| r.unresolved()).count();
        }
        let mut limit = self.printed_break_limit(ice).unwrap_or(usize::MAX);
        ice.subs
            .iter()
            .filter(|s| {
                if s.broken || s.fired || s.effect.safe_to_fire || self.inert_click_loss(s, spare) {
                    return false;
                }
                if !s.granted {
                    if limit == 0 {
                        return false;
                    }
                    limit -= 1;
                }
                true
            })
            .count()
    }

    /// A printed cap can leave the least dangerous subroutines firing.
    /// Their loss follows a paid break and cannot consume hosted funds.
    pub(super) fn break_drain(&self, ice: &Seen) -> i64 {
        let Some(limit) = self.printed_break_limit(ice) else {
            return 0;
        };
        let mut live = ice
            .subs
            .iter()
            .filter(|s| !s.granted && !s.broken && !s.fired)
            .collect::<Vec<_>>();
        live.sort_by_key(|s| std::cmp::Reverse(self.threat(s)));
        live.into_iter()
            .skip(limit)
            .map(|s| s.credit_loss().unwrap_or(0))
            .sum()
    }

    /// Only unconditional installed income arrives before the breach.
    /// Event income and run-specific rewards are priced by their caller.
    pub(crate) fn successful_run_income(&self, server: &str) -> i64 {
        if !self.arrival_succeeds(server) {
            return 0;
        }
        self.rig()
            .filter(|p| !p.suppressed)
            .map(|p| {
                let gain = gain_on(p.id, Event::SuccessfulRun);
                // Conservatively count a program hosted on ice only
                // on the approach that contains this physical copy.
                if gain > 0
                    && rules(p).is_some_and(|d| d.modifiers.contains(&Modifier::HostIce))
                    && !self
                        .server(server)
                        .ice
                        .iter()
                        .flat_map(|i| &i.hosted)
                        .any(|q| q.uid == p.uid)
                {
                    0
                } else {
                    gain
                }
            })
            .sum()
    }

    /// A tag taken on encounter is available to the Corp before a
    /// successful run. Removing it on a later click won't save the run.
    pub(super) fn tag_stops_run(&self, site: &str) -> bool {
        self.view
            .servers
            .iter()
            .filter(|s| s.id != site)
            .flat_map(|s| &s.root)
            .filter(|p| p.rezzed && !p.suppressed)
            .filter_map(rules)
            .flat_map(|d| d.abilities)
            .any(|a| {
                a.cost == Cost::RemoveTag
                    && matches!(a.requirement, Some(Requirement::OtherServer))
                    && a.effects()
                        .iter()
                        .any(|e| matches!(e, Effect::Corp(CorpEffect::EndRun)))
            })
    }

    /// Passing can expose the Runner to a paid end-the-run effect.
    /// A bypass does not satisfy a requirement to break with a decoder.
    pub(crate) fn needs_decoder(&self, site: &str, ice: &Seen) -> bool {
        Self::pass_without_decoder(ice) && self.tag_stops_run(site)
    }

    /// At pass the engine checks the breaker of the *first* subroutine,
    /// not full-break status. A bypass or leaving that row to fire can
    /// therefore grant a tag independently of the row's printed effect.
    pub(crate) fn decoder_pass_tags(ice: &Seen, row: usize) -> i64 {
        if row != 0 || ice.suppressed {
            return 0;
        }
        ice.print().map_or(0, |id| {
            effects(id, Event::PassedWithoutDecoder)
                .filter_map(|e| match e {
                    Effect::Tag(n) if n > 0 => Some(i64::from(n)),
                    _ => None,
                })
                .sum()
        })
    }

    pub(crate) fn pass_without_decoder(ice: &Seen) -> bool {
        Self::decoder_pass_tags(ice, 0) > 0
    }

    /// Printed ice is observed before its encounter trigger grants extra
    /// rows. Once the encounter starts use its actual live row identities.
    pub(crate) fn encounter_rows(
        &self,
        ice: &Seen,
        site: &str,
        grip: usize,
        counters: i64,
    ) -> Option<Seen> {
        use trace7_rules::observation::Row;
        if ice.suppressed
            || self.view.run.as_ref().is_some_and(|r| {
                r.ice.as_ref().is_some_and(|p| p.uid == ice.uid) && r.phase != "approach-ice"
            })
        {
            return None;
        }
        let (grant, row) = rules(ice)?.encounter_grant()?;
        let threat = self.view.runner.points.max(self.view.corp.points);
        if !grant.active(i16::try_from(threat).ok()?) {
            return None;
        }
        let tags = self.view.combat_facts(counters).effective_tags;
        let count = grant.count(Some(grip), Some(tags))?;
        if count == 0 {
            return None;
        }
        let id = ice.print()?;
        let mut projected = horizon::possible_layer(ice, id, site);
        projected.rezzed = ice.rezzed;
        projected.strength = ice.strength;
        projected
            .subs
            .extend(std::iter::repeat_n(Row::projected(id, row), count));
        Some(projected)
    }

    /// A nonwinning steal cannot end the breach before a remaining
    /// funded hit. Faceup damage is already in the steal quote.
    pub(super) fn steal_cover(&self, site: &Server, spend: planning::Spend) -> i64 {
        if self.visible_win(site) {
            spend.cards
        } else {
            self.known_access_damage(site) + (spend.cards - self.faceup_damage(site)).max(0)
        }
    }

    /// An exposed or previously accessed root is priced using the
    /// current counters on the same opaque handle. Other roots still
    /// carry independent uncertainty.
    pub(crate) fn known_access_damage(&self, site: &Server) -> i64 {
        let mut bank = self.view.corp.credits;
        self.arrival_hits(site, &mut bank).total()
            + site
                .root
                .iter()
                .filter(|p| !p.suppressed)
                .filter_map(|p| {
                    let id = p.id.or_else(|| self.memory.knowledge.known_root(&p.uid))?;
                    if id.card().kind == Kind::Agenda {
                        return None;
                    }
                    Some(definition(id)?.access_damage(
                        AccessSite::Installed,
                        bank,
                        p.counters.advancement,
                    ))
                })
                .sum::<i64>()
    }

    pub(super) fn single_access_damage(
        &self,
        id: PrintId,
        site: AccessSite,
        advancement: i64,
    ) -> i64 {
        definition(id).map_or(0, |d| {
            d.access_damage(site, self.view.corp.credits, advancement)
        })
    }

    /// Reveal several cards and choose a single access. Unlike multiaccess,
    /// extra depth only improves the choice of which card to access.
    pub(crate) fn matching_depth(&self, via: PrintId, price: Option<i64>) -> Option<i64> {
        use trace7_rules::cards::selection::{Instead, RunInstruction};
        self.opponent?;
        let Instead::Execute(RunInstruction::MatchRigCosts(limit)) =
            definition(via)?.run_notes.instead.as_ref()?
        else {
            return None;
        };
        let counts = trace7_rules::run::instructions::matching_costs(
            self.rig().filter_map(|p| p.id),
            self.view.corp.deck.max(0) as usize,
            *limit,
        );
        Some(i64::from(
            counts
                .into_iter()
                .filter(|&(p, _)| price.is_none_or(|n| n == i64::from(p)))
                .map(|(_, n)| n)
                .max()
                .unwrap_or(0),
        ))
    }

    pub(super) fn pass_tag_lethal(&self, site: &Server, grip: i64, cash: i64, clicks: i64) -> bool {
        !self.can_clear_tag_after(clicks, cash)
            && site.ice.iter().any(|p| {
                !p.suppressed
                    && p.print().is_some_and(|id| {
                        effects(id, Event::PassedWithoutDecoder)
                            .any(|e| matches!(e, Effect::Tag(1..)))
                    })
                    && !self.rig().any(|tool| {
                        tool.id.is_some_and(|id| id.card().has_subtype("decoder"))
                            && self.breaker_price(tool, p).is_some_and(|c| c <= cash)
                    })
            })
            && (self.lethal_tag_follow_up(grip, self.view.corp.credits, self.view.runner.tags + 1)
                || self.fatal_tag_swap(self.view.runner.tags + 1))
    }

    pub(super) fn menu_score(&self, offer: &Offer) -> i64 {
        self.run_offer(offer, None)
            .unwrap_or_else(|| self.rank(offer) * 10)
    }

    pub(crate) fn menu_scores<'m>(&self, menu: &'m crate::Menu) -> &'m [i64] {
        let scores = &menu.runner;
        &scores
            .precise
            .get_or_init(|| {
                let ranks = scores.ranks.get();
                let mut routes = Vec::new();
                let mut visits = Vec::new();
                let compare = self.view.phase == "action"
                    && self.level == ARCHITECT
                    && self.practice
                    && self.opponent.is_some();
                let cents = self
                    .view
                    .offers
                    .iter()
                    .enumerate()
                    .map(|(i, a)| {
                        if let Some(quote) = self.run_offer(a, compare.then_some((i, &mut visits)))
                        {
                            routes.push(i);
                            quote
                        } else {
                            ranks.map_or_else(|| self.rank(a), |values| values[i]) * 10
                        }
                    })
                    .collect();
                Precise {
                    cents,
                    routes,
                    visits,
                }
            })
            .cents
    }

    pub(super) fn menu_ranks<'m>(&self, menu: &'m crate::Menu) -> &'m [i64] {
        let scores = &menu.runner;
        scores.ranks.get_or_init(|| {
            let offers = &self.view.offers;
            let Some(precise) = scores.precise.get() else {
                return offers.iter().map(|a| self.rank(a)).collect();
            };
            let mut ranks: Vec<_> = precise.cents.iter().map(|c| c / 10).collect();
            for &i in &precise.routes {
                let offer = &offers[i];
                // Basic runs use the identical quote, but may still receive
                // an overriding action priority. Events and paid abilities
                // have their own play and activation rules.
                ranks[i] = if offer.kind == "run" && offer.id.is_none() {
                    self.rank_with_run(offer, || route_rank(precise.cents[i]))
                } else {
                    self.rank(offer)
                };
            }
            ranks
        })
    }

    pub(super) fn route_menu(&self, menu: &crate::Menu) -> Option<usize> {
        let v = self.view;
        let choosing = v
            .offers
            .iter()
            .any(|a| a.pick_purpose == Some("run") && a.mode.is_some());
        if v.phase != "action" && !choosing {
            return None;
        }
        let scores = self.menu_scores(menu);
        let best = (0..scores.len()).rev().max_by_key(|&i| scores[i])?;
        // Hard has already compared multi-click preparations with the menu.
        if self.level != ARCHITECT
            && let Some(step) = self.prepare_run(scores[best])
        {
            return Some(step);
        }
        Some(self.vary_scored(best, |i| scores[i] as f64 / 100.0))
    }

    fn run_offer(&self, a: &Offer, mut collect: Option<(usize, &mut Vec<RunBid>)>) -> Option<i64> {
        if a.early_answer || a.secondary || a.play_warning {
            return None;
        }
        let mut quote = |site: &str| {
            let mut result = None;
            let out = collect.is_some().then_some(&mut result);
            let cents = if a.kind == "run" {
                self.quote_route(site, None, cost(a), a.click_cost, None, Launch::Now, out)
            } else {
                self.quote_offer(a, site, 0, Launch::Now, out)
            };
            if let Some((action, visits)) = &mut collect
                && let Some(arrival) = result
                && let Some(destination) = self.view.servers.iter().position(|s| s.id == site)
            {
                visits.push(RunBid {
                    action: *action,
                    destination,
                    cents,
                    arrival,
                });
            }
            cents
        };
        if a.kind == "run" {
            return Some(quote(a.server.as_deref()?));
        }
        if a.pick_purpose == Some("run") {
            let name = a.mode.as_deref()?;
            if self.server(name).id != name {
                return None;
            }
            let via = self.memory.runs.pending_source(self.view);
            // After choosing an event or ability, the destination is a
            // separate decision. Reuse its effect but not its entry cost.
            let plan = self.view.pending_run.as_ref();
            return Some(self.route_cents(name, via, cost(a), 0, plan, Launch::Now));
        }
        if let Some(score) = self.revealed_run(a) {
            return Some(score);
        }
        let plan = runs::run_plan(a)?;
        runs::destinations(a, plan.target).map(quote).max()
    }

    /// A blind card can reveal information. A known non-agenda
    /// contributes only if access can change that installation. Spend
    /// the *arrival* balances, with the same restrictions as a breach.
    pub(super) fn root_investment(&self, card: &Seen, mut funds: access::Funding) -> Option<i64> {
        let Some(id) = card.print() else {
            return Some(0);
        };
        if !matches!(id.card().kind, Kind::Asset | Kind::Upgrade) {
            return Some(0);
        }
        if !card.suppressed {
            funds.cards -=
                self.single_access_damage(id, AccessSite::Installed, card.counters.advancement);
        }
        let mandatory = access::Breach::start(self, funds, 0).must_trash(self, card, true);
        let special = self.view.heist.is_some() || self.view.mission.is_some();
        let fee = if let Some(after) = self.tool_trash(card, funds) {
            funds.cash - after.cash
        } else if !mandatory
            && !special
            && let Some(fee) = self.host_investment_fee(id, funds)
        {
            fee
        } else {
            let after = self.purchase(card, true, mandatory || special, funds)?;
            funds.cash - after.cash
        };
        // In an ordinary match denial partly offsets a trash payment.
        // During a raid the full fee competes with the next run.
        let rate = if self.level == ARCHITECT { 58 } else { 36 };
        Some(if self.view.heist.is_some() {
            rate * fee
        } else {
            (rate * 15 * fee + 50) / 100
        })
    }

    pub(super) fn route_access_value(
        &self,
        site: &Server,
        plan: Option<&Run>,
        via: Option<PrintId>,
        passage: i64,
        mut reward: i64,
        sampled: bool,
    ) -> i64 {
        let repeated = site.id == "rd"
            && self.memory.runs.repeated(
                self.view,
                "rd",
                self.level,
                self.opponent.is_some(),
                false,
            );
        // A permanent interface adds fresh cards to one R&D breach and
        // to every HQ sample. Count only cards that actually exist. The
        // first-HQ-breach modifier is already in the opening reward.
        let size = match site.id.as_str() {
            "rd" if !repeated => self.view.corp.deck,
            "hq" => self.view.corp.hand_size as i64,
            _ => 0,
        };
        // The first-HQ allowance is already priced in the opening.
        let first = if site.id == "hq" {
            self.breach_bonus("hq", true) - self.breach_bonus("hq", false)
        } else {
            0
        };
        let remaining = (size - 1 - first).max(0);
        let width = if remaining > 0 {
            let rd = site.id == "rd";
            (self.installed_multiaccess(rd, false) + self.width_from_viruses(rd)).min(remaining)
        } else {
            0
        };
        let hard = self.level == ARCHITECT;
        let access_value = if sampled {
            0
        } else if hard {
            145
        } else {
            190
        };
        let Some(p) = plan else {
            return reward + access_value * width.min(3);
        };
        // Clearing a known layer now also opens later trips.
        if let Some(class) = via
            .and_then(definition)
            .and_then(|d| d.run_notes.first_matching_break)
            && site
                .ice
                .iter()
                .rev()
                .any(|p| p.rezzed && removable_match(p, class) && self.row_price(p).is_some())
        {
            reward += 580;
        }
        // Moving a prize to Archives denies a Corp draw and prepares
        // a later theft. The replacement samples fresh cards each run.
        // Ordinary multiaccess doesn't widen this selection.
        if let Some(n) = via.and_then(definition).and_then(rd_trash_width) {
            let extra = if self.known_rd_width(Access::None, None).is_some() {
                0
            } else {
                (n.min(self.view.corp.deck) - 1).clamp(0, 3)
            };
            return reward + 2 * access_value * extra;
        }
        let grows = p.extra_access == Access::Virus && self.arrival_succeeds(&site.id);
        let extra = width + self.source_access(p.extra_access, via);
        let fresh = extra.min(remaining);
        reward += access_value * fresh.min(3) + i64::from(grows) * 80;
        // When a wide run can choose either pile, seeing most of HQ
        // can remove a prize the Corp could score from hand next turn.
        // Scale the premium by the fraction sampled, up to one access.
        if hard
            && site.id == "hq"
            && fresh > 0
            && matches!(p.target, trace7_rules::cards::Target::HqOrRd)
            && matches!(p.extra_access, Access::Extra(n) if n > 0)
        {
            reward += access_value * (extra + 1).min(size) / size;
        }
        if !sampled && repeated && extra > 0 {
            // A deeper repeat reveals fresh cards but the prefix has
            // already paid out. Do not award it all over again.
            reward = 420;
        }
        // A cheap multiaccess engine can deepen the next breach before
        // the Corp gets to purge. A repeat is worth one fresh card only.
        if hard && grows && extra < self.view.corp.deck {
            let threshold = if repeated { 6 } else { 3 };
            reward += 100 * (threshold - passage).clamp(0, 3);
        }
        let value = reward + self.contingent_income_bid(p, via, site.ice.len());
        // An unguarded Archives can be an income click even when
        // the archived cards themselves have no agenda value.
        if hard
            && site.id == "archives"
            && site.ice.is_empty()
            && self.credits < 7
            && p.take_on_success > 0
        {
            value.max(580)
        } else {
            value
        }
    }

    pub(super) fn contingent_income_bid(
        &self,
        plan: &Run,
        via: Option<PrintId>,
        layers: usize,
    ) -> i64 {
        if plan.take_on_success > 0 {
            290
        } else {
            (i64::from(plan.gain_after_success) + success_income_at(via, layers))
                * if self.credits < 10 { 135 } else { 65 }
        }
    }
}
