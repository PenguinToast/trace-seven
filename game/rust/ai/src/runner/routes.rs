//! Easy and Medium compare the whole menu directly. Carry hundredths
//! through route comparisons: the 0.65 rez pressure and 0.36 entry tax
//! can put two plans only 0.01 apart, before seeded variation.
use super::*;
use trace7_rules::cards::{CorpEffect, Cost, Event, Run, ability::Requirement, effects};

/// Some ice offers its own paid break. Blanking removes that
/// permission without suppressing any of the printed subroutines.
pub(super) fn printed_price(ice: &Seen, count: usize) -> Option<(i64, i64)> {
    if ice.suppressed || count == 0 {
        return None;
    }
    let d = rules(ice)?;
    let printed = d.ice?;
    if printed.break_clicks > 0 {
        let uses = count.div_ceil(usize::from(printed.break_count.max(1)));
        return Some((uses as i64 * i64::from(printed.break_clicks), 0));
    }
    d.modifiers.iter().find_map(|m| match m {
        Modifier::BreakWithCredits(n) => Some((0, i64::from(*n) * count as i64)),
        _ => None,
    })
}

pub(crate) fn printed_break(ice: &Seen) -> Option<(i64, i64)> {
    printed_price(
        ice,
        ice.subs
            .iter()
            .filter(|row| !row.broken && !row.fired && !row.effect.safe_to_fire)
            .count(),
    )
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

/// Both the current run and a future route must have the full
/// threshold in the pool. Run-only credits cannot absorb a loss.
pub(super) fn pass_loss(ice: &Seen) -> Option<(i64, i64)> {
    if ice.suppressed {
        return None;
    }
    rules(ice)?.ai.iter().find_map(|hint| match *hint {
        Hint::PassWithLoss { loss, reserve } => Some((i64::from(loss), i64::from(reserve))),
        _ => None,
    })
}

/// Accepting a tag to continue the encounter leaves a tag-only layer
/// passable. Budget the cost of clearing the additional tag if that
/// is cheaper than breaking it. The first tag carries a separate risk.
pub(super) fn tag_passage(ice: &Seen) -> Option<i64> {
    if ice.suppressed || ice.subs.is_empty() || !ice.subs.iter().all(|s| s.effect.tag) {
        return None;
    }
    effects(ice.print()?, Event::Encountered)
        .any(|e| matches!(e, Effect::EndUnlessTagged(_)))
        .then_some(2)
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

/// Income paid on success is available for access, unlike an end-of-run
/// payout. Neither can pay for a preceding encounter.
pub(super) fn success_income(via: Option<PrintId>) -> i64 {
    gain_on(
        via.filter(|id| id.card().kind == Kind::Event),
        Event::SuccessfulRun,
    )
}

/// The same success projection applies before agreeing to a final
/// encounter toll and after passing the ice. End-of-run credits protect
/// the Runner from responses but cannot fund a steal in this breach.
pub(super) struct SuccessBudget {
    pub funds: access::Funding,
    pub bank: i64,
    pub drawn: i64,
}

/// Observations include the source copy but do not disambiguate several
/// different ways to initiate a run with it. Only price a unique plan.
pub(super) fn source_run(via: PrintId) -> Option<&'static Run> {
    let d = definition(via)?;
    let mut plans = d
        .play
        .iter()
        .chain(d.abilities.iter().flat_map(|a| a.effects()))
        .filter_map(|e| match e {
            Effect::StartRun(plan) => Some(plan),
            _ => None,
        });
    let plan = plans.next()?;
    plans.next().is_none().then_some(plan)
}

impl Seat<'_> {
    /// A successful-run draw only covers damage at the destination.
    /// Earlier costs still need real cards, including the toll to pass ice.
    pub(crate) fn access_cover(&self, setup_draws: i64) -> i64 {
        let remaining = (self.view.runner.deck - setup_draws).max(0);
        self.first_success_draw().min(remaining) + self.raid_access_cover()
    }

    fn first_success_draw(&self) -> i64 {
        if self.memory.runs.successful() || !self.view.central_runs.is_empty() {
            0
        } else {
            self.rig()
                .filter(|p| !p.suppressed)
                .filter_map(|p| p.id)
                .flat_map(|id| effects(id, Event::FirstSuccessfulRun))
                .map(|e| match e {
                    Effect::Draw(n) => i64::from(n),
                    _ => 0,
                })
                .sum()
        }
    }

    pub(super) fn success_budget(&self, grip: i64) -> Option<SuccessBudget> {
        use trace7_rules::cards::modes::Reward;
        let run = self.view.run.as_ref()?;
        let plan = run.source.and_then(source_run);
        let first_success = self.first_success_draw();
        let choice = run
            .source
            .filter(|id| {
                effects(*id, Event::SuccessfulRun)
                    .any(|e| matches!(e, Effect::Runner(RunnerEffect::ChooseModes)))
            })
            .and_then(definition)
            .and_then(|d| d.modes)
            .map_or(&[][..], |m| m.choices);
        let bonus = choice
            .iter()
            .filter_map(|o| match o.reward {
                Reward::Draw(n) => Some(i64::from(n)),
                _ => None,
            })
            .max()
            .unwrap_or(0);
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
            + self.successful_run_income()
            + self.designated_income(&run.server)
            + success_income(run.source)
            + stored;
        let after = plan.map_or(0, |p| {
            i64::from(p.gain_after) + i64::from(p.gain_after_success)
        });
        Some(SuccessBudget {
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
        let (loss, reserve) = pass_loss(ice)?;
        (self.cash.min(budget) >= loss + reserve).then_some(loss)
    }

    pub(super) fn unbroken(
        &mut self,
        seat: &Seat<'_>,
        ice: &Seen,
        grip: i64,
        break_cost: Option<i64>,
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
            if break_cost.is_some() {
                return None;
            }
            let mut played = self.event;
            // The reference planner treats a speculative draw as a
            // card with no printed cost. Never inspect the draw pile.
            let even = self.setup.draw > 0
                || seat.hand.iter().any(|face| {
                    if self.setup.consumes(face) {
                        return false;
                    }
                    if played.is_some() && face.id == played {
                        played = None;
                        return false;
                    }
                    even_cost(face)
                });
            return (grip >= 3 && even).then_some(20);
        }
        let stops = consequences()
            .filter(|fx| {
                (fx.end.is_some() && !(fx.end == Some("unless") && fx.damage.is_some()))
                    || fx.no_steal
            })
            .count();
        if stops > 0 {
            let (spent, _) = printed_price(ice, stops).filter(|(clicks, _)| *clicks > 0)?;
            if spent > self.clicks {
                return None;
            }
            // Include possible new inward defenses when there are
            // enough clicks. Otherwise cover only the mandatory stops.
            let install = consequences().any(|fx| {
                fx.install_from.is_some()
                    && (fx.ice_only != Some("inward") || seat.possible_inward_ice())
            });
            let (all, _) = printed_price(ice, stops + usize::from(install))?;
            if all <= self.clicks {
                self.clicks -= all;
                return Some(12 * all);
            }
            self.clicks -= spent;
            self.pending_install |= install;
            return Some(12 * spent + 10 * i64::from(install));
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
            .filter_map(|m| match *m {
                Modifier::LimitHqBreaks(n)
                    if self.view.servers.iter().any(|s| {
                        s.id == "hq" && s.ice.iter().any(|p| !p.uid.is_empty() && p.uid == ice.uid)
                    }) =>
                {
                    Some(usize::from(n))
                }
                Modifier::LimitPrintedBreaks { limit, advancement }
                    if ice.counters.advancement >= i64::from(advancement) =>
                {
                    Some(usize::from(limit))
                }
                _ => None,
            })
            .min()
            .map(|n| n.saturating_sub(ice.subs.iter().filter(|s| s.broken && !s.granted).count()))
    }

    pub(crate) fn breaks_needed(&self, ice: &Seen) -> usize {
        let mut limit = self.printed_break_limit(ice).unwrap_or(usize::MAX);
        ice.subs
            .iter()
            .filter(|s| {
                if s.broken || s.fired || s.effect.safe_to_fire || self.no_clicks_to_lose(s) {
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
            .map(|s| s.effect.credit_loss.unwrap_or(0))
            .sum()
    }

    /// Only unconditional installed income arrives before the breach.
    /// Event income and run-specific rewards are priced by their caller.
    pub(crate) fn successful_run_income(&self) -> i64 {
        self.rig()
            .filter(|p| !p.suppressed)
            .map(|p| gain_on(p.id, Event::SuccessfulRun))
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

    pub(crate) fn pass_without_decoder(ice: &Seen) -> bool {
        !ice.suppressed
            && ice.print().is_some_and(|id| {
                effects(id, Event::PassedWithoutDecoder).any(|e| matches!(e, Effect::Tag(1..)))
            })
    }

    /// Printed ice is observed before its encounter trigger grants extra
    /// rows. Once the encounter starts use its actual live row identities.
    pub(crate) fn project_tag_rows(&self, ice: &Seen, site: &str, counters: i64) -> Option<Seen> {
        use trace7_rules::observation::{Consequence, Row};
        let tags = self.view.runner.effective_tags_with(counters);
        if tags <= 0
            || ice.suppressed
            || self.view.run.as_ref().is_some_and(|r| {
                r.ice.as_ref().is_some_and(|p| p.uid == ice.uid) && r.phase != "approach-ice"
            })
        {
            return None;
        }
        let threat = self.view.runner.points.max(self.view.corp.points);
        if !rules(ice)?.ai.iter().any(|hint| {
            matches!(hint,
            trace7_rules::cards::ai::Hint::StopPerTagAtThreat(n) if threat >= i64::from(*n))
        }) {
            return None;
        }
        let mut projected = horizon::possible_layer(ice, ice.print()?, site);
        projected.rezzed = ice.rezzed;
        projected.strength = ice.strength;
        projected.subs.extend((0..tags).map(|_| Row {
            granted: true,
            effect: Consequence {
                end: Some("run"),
                ..Default::default()
            },
            ..Default::default()
        }));
        Some(projected)
    }

    /// An exposed or previously accessed root is priced using the
    /// current counters on the same opaque handle. Other roots still
    /// carry independent uncertainty.
    pub(crate) fn known_access_damage(&self, site: &Server) -> i64 {
        self.faceup_damage(site)
            + site
                .root
                .iter()
                .filter(|p| !p.suppressed)
                .filter_map(|p| {
                    let id = p.id.or_else(|| self.memory.knowledge.known_root(&p.uid))?;
                    if id.card().kind == Kind::Agenda {
                        return None;
                    }
                    Some(self.single_access_damage(id, p.counters.advancement))
                })
                .sum::<i64>()
    }

    pub(super) fn single_access_damage(&self, id: PrintId, advancement: i64) -> i64 {
        definition(id)
            .into_iter()
            .flat_map(|d| d.ai)
            .find_map(|h| match *h {
                Hint::AccessDamage {
                    cost,
                    base,
                    per_advance,
                    ..
                } if i64::from(cost) <= self.view.corp.credits => {
                    Some(i64::from(base) + i64::from(per_advance) * advancement)
                }
                _ => None,
            })
            .unwrap_or_else(|| {
                effects(id, Event::Accessed)
                    .map(|e| match e {
                        Effect::Damage(_, n) => i64::from(n),
                        _ => 0,
                    })
                    .sum()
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
            && self.lethal_tag_follow_up(grip, self.view.corp.credits, self.view.runner.tags + 1)
    }

    pub(super) fn menu_score(&self, offer: &Offer) -> i64 {
        self.run_offer(offer)
            .unwrap_or_else(|| self.rank(offer) * 10)
    }

    pub(crate) fn menu_scores<'m>(&self, menu: &'m crate::Menu) -> &'m [i64] {
        let scores = &menu.runner;
        &scores
            .precise
            .get_or_init(|| {
                let ranks = scores.ranks.get();
                let mut routes = Vec::new();
                let cents = self
                    .view
                    .offers
                    .iter()
                    .enumerate()
                    .map(|(i, a)| {
                        if let Some(quote) = self.run_offer(a) {
                            routes.push(i);
                            quote
                        } else {
                            ranks.map_or_else(|| self.rank(a), |values| values[i]) * 10
                        }
                    })
                    .collect();
                Precise { cents, routes }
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
            && let Some(step) = self.prepare_remote(scores[best])
        {
            return Some(step);
        }
        Some(self.vary_scored(best, |i| scores[i] as f64 / 100.0))
    }

    fn run_offer(&self, a: &Offer) -> Option<i64> {
        if a.early_answer || a.secondary || a.play_warning {
            return None;
        }
        if a.kind == "run" {
            return Some(self.route_cents(
                a.server.as_deref()?,
                None,
                cost(a),
                a.click_cost,
                None,
                Launch::Now,
            ));
        }
        if a.pick_purpose == Some("run") {
            let name = a.mode.as_deref()?;
            if self.server(name).id != name {
                return None;
            }
            let via = self.memory.runs.pending_source(self.view);
            // After choosing an event or ability, the destination is a
            // separate decision. Reuse its effect but not its entry cost.
            let plan = via.and_then(definition).and_then(|d| {
                d.play
                    .iter()
                    .chain(d.abilities.iter().flat_map(|a| a.effects()))
                    .find_map(|e| match e {
                        Effect::StartRun(p) if runs::fixed(p.target).is_none_or(|s| s == name) => {
                            Some(p)
                        }
                        _ => None,
                    })
            });
            return Some(self.route_cents(name, via, cost(a), 0, plan, Launch::Now));
        }
        let plan = runs::run_plan(a)?;
        a.run_targets
            .iter()
            .map(String::as_str)
            .chain(runs::fixed(plan.target).filter(|_| a.run_targets.is_empty()))
            .map(|site| {
                self.route_cents(site, a.id, cost(a), a.click_cost, Some(plan), Launch::Now)
            })
            .max()
    }

    /// Only the current balance can be used here. A spent or suppressed
    /// source cannot pay for a later purchase on the same turn.
    pub(crate) fn trash_credits(&self, target: PrintId) -> i64 {
        use trace7_rules::cards::bonuses::Spend;
        let runner = &self.view.runner;
        let identity = runner
            .active_identity
            .map(|id| (id, runner.identity_counters.credit));
        let rig = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| Some((p.id?, p.counters.credit)));
        identity
            .into_iter()
            .chain(rig)
            .filter(|&(id, n)| {
                n > 0
                    && definition(id).is_some_and(|d| {
                        d.modifiers.iter().any(|m| {
                            matches!(
                                m,
                                Modifier::TrashCredits(_) | Modifier::ActualTrashCredits(_)
                            )
                        }) || d.bonuses.recurring.is_some_and(|b| {
                            (b.accepts)(Spend::Trash(target)) || (b.accepts)(Spend::InstalledTrash)
                        })
                    })
            })
            .map(|(_, n)| n)
            .sum()
    }

    /// A known, isolated asset only pays for a basic run if the Runner
    /// can afford to trash it. Value the purchase with the same reserve
    /// as the actual access decision, after all approach payments.
    pub(super) fn asset_investment(
        &self,
        site: &Server,
        via: Option<PrintId>,
        cash: i64,
        remaining: i64,
    ) -> Option<i64> {
        let [asset] = site.root.as_slice() else {
            return Some(0);
        };
        if matches!(site.id.as_str(), "hq" | "rd" | "archives")
            || !printed(asset).is_some_and(|p| p.kind == Kind::Asset)
            || self
                .rig()
                .filter_map(rules)
                .flat_map(|d| d.modifiers)
                .any(|m| {
                    matches!(
                        m,
                        Modifier::AccessTrashWithGrip(_) | Modifier::TrashToAccessTrashDraw(_)
                    )
                })
        {
            return Some(0);
        }
        let value = self.trash_value(asset, true);
        if value == 0 {
            return Some(0);
        }
        let price = i64::from(printed(asset)?.trash.unwrap_or_default());
        let fee = (price - self.trash_credits(asset.print()?) - (remaining - cash).max(0)).max(0);
        if fee > cash && via.is_none() {
            return None;
        }
        // During a raid the whole purchase competes with the next run.
        // In a normal match denial offsets most of the price (85%).
        let rate = if self.level == ARCHITECT { 58 } else { 36 };
        let mut penalty = if self.view.heist.is_some() {
            rate * fee
        } else {
            (rate * 15 * fee + 50) / 100
        };
        if self.opponent.is_some() && fee > 0 && self.trash_score(value, fee, cash) <= 75 {
            if via.is_none() && !self.trash_payoff() {
                return None;
            }
            penalty += value * if self.trash_payoff() { 95 } else { 75 } / 20;
        }
        Some(penalty)
    }

    pub(super) fn route_access_value(
        &self,
        site: &Server,
        plan: Option<&Run>,
        via: Option<PrintId>,
        passage: i64,
        mut reward: i64,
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
        let width = if size > 1 {
            self.installed_multiaccess(site.id == "rd", false)
                .min(size - 1)
        } else {
            0
        };
        let hard = self.level == ARCHITECT;
        let access_value = if hard { 145 } else { 190 };
        let Some(p) = plan else {
            return reward + access_value * width.min(3);
        };
        let extra = width
            + match p.extra_access {
                Access::Extra(n) => i64::from(n),
                Access::Virus => self
                    .rig()
                    .find(|t| t.id == via)
                    .map_or(0, |t| t.counters.virus),
                _ => 0,
            };
        reward += access_value * extra.min(3) + i64::from(p.extra_access == Access::Virus) * 80;
        if repeated && extra > 0 {
            // A deeper repeat reveals fresh cards but the prefix has
            // already paid out. Do not award it all over again.
            reward = 420;
        }
        // A cheap multiaccess engine can deepen the next breach before
        // the Corp gets to purge. A repeat is worth one fresh card only.
        if hard && p.extra_access == Access::Virus && extra < self.view.corp.deck {
            let threshold = if repeated { 6 } else { 3 };
            reward += 100 * (threshold - passage).clamp(0, 3);
        }
        let value = reward
            + if p.take_on_success > 0 {
                290
            } else {
                (i64::from(p.gain_after_success) + success_income(via))
                    * if self.credits < 10 { 135 } else { 65 }
            };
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
}
