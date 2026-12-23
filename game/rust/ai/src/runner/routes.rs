//! Easy and Medium compare the whole menu directly. Carry hundredths
//! through route comparisons: the 0.65 rez pressure and 0.36 entry tax
//! can put two plans only 0.01 apart, before seeded variation.
use super::*;
use trace7_rules::cards::{CorpEffect, Cost, Event, Run, ability::Requirement, effects};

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

impl Entry<'_> {
    pub(super) fn loss(&self, ice: &Seen, budget: i64) -> Option<i64> {
        let (loss, reserve) = pass_loss(ice)?;
        (self.cash.min(budget) >= loss + reserve).then_some(loss)
    }

    pub(super) fn unbroken(&mut self, seat: &Seat<'_>, ice: &Seen, grip: i64) -> Option<i64> {
        let consequences = || {
            ice.subs
                .iter()
                .filter(|r| !r.fired && !r.broken && !r.effect.safe_to_fire)
                .map(|r| &r.effect)
        };
        if odd_cost_stop(ice) {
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
            .filter(|fx| fx.end.is_some() || fx.no_steal)
            .count();
        if stops > 0 {
            let rule = rules(ice)?.ice?;
            if rule.break_clicks == 0 {
                return None;
            }
            let clicks = |count: usize| {
                count.div_ceil(usize::from(rule.break_count.max(1))) as i64
                    * i64::from(rule.break_clicks)
            };
            let spent = clicks(stops);
            if spent > self.clicks {
                return None;
            }
            // Include possible new inward defenses when there are
            // enough clicks. Otherwise cover only the mandatory stops.
            let install = consequences().any(|fx| {
                fx.install_from.is_some()
                    && (fx.ice_only != Some("inward") || seat.possible_inward_ice())
            });
            let all = clicks(stops + usize::from(install));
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

    /// An exposed or previously accessed root is priced using the
    /// current counters on the same opaque handle. Other roots still
    /// carry independent uncertainty.
    pub(crate) fn known_access_damage(&self, site: &Server) -> i64 {
        site.root
            .iter()
            .filter(|p| !p.suppressed)
            .filter_map(|p| {
                let id = p.id.or_else(|| self.memory.knowledge.known_root(&p.uid))?;
                if id.card().kind == Kind::Agenda {
                    return None;
                }
                definition(id)?.ai.iter().find_map(|h| match *h {
                    Hint::AccessDamage {
                        cost,
                        base,
                        per_advance,
                        ..
                    } if i64::from(cost) <= self.view.corp.credits => {
                        Some(i64::from(base) + i64::from(per_advance) * p.counters.advancement)
                    }
                    _ => None,
                })
            })
            .sum()
    }

    pub(super) fn menu_score(&self, offer: &Offer) -> i64 {
        self.run_offer(offer)
            .unwrap_or_else(|| self.rank(offer) * 10)
    }

    pub(super) fn route_menu(&self) -> Option<usize> {
        let v = self.view;
        let choosing = v
            .offers
            .iter()
            .any(|a| a.pick_purpose == Some("run") && a.mode.is_some());
        if v.phase != "action" && !choosing {
            return None;
        }
        let scores: Vec<_> = v.offers.iter().map(|a| self.menu_score(a)).collect();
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
    pub(super) fn trash_credits(&self, target: PrintId) -> i64 {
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
        let mut penalty = (87 * fee + 5) / 10;
        if fee > 0 && self.trash_score(value, fee, cash) < 75 {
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
        let Some(p) = plan else {
            return reward;
        };
        let extra = match p.extra_access {
            Access::Extra(n) => i64::from(n),
            Access::Virus => self
                .rig()
                .find(|t| t.id == via)
                .map_or(0, |t| t.counters.virus),
            _ => 0,
        };
        let hard = self.level == ARCHITECT;
        reward += (if hard { 145 } else { 190 }) * extra.min(3)
            + i64::from(p.extra_access == Access::Virus) * 80;
        let repeated = site.id == "rd"
            && self.memory.runs.repeated(
                self.view,
                "rd",
                self.level,
                self.opponent.is_some(),
                false,
            );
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
