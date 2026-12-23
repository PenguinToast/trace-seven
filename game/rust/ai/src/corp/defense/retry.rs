//! Estimate mandatory clicks independently for the first pass and a
//! second run after a stop. The first pass can ignore access locks.
//! Only visible programs and possible registered searches are considered.
use super::*;
use trace7_rules::cards::{Pump, RunnerEffect};

#[derive(Default)]
struct Clicks {
    single: i64,
    first: i64,
    repeat: i64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Installation {
    None,
    Once,
    Both,
}

pub(super) use crate::runner::search_fee;

impl Seat<'_> {
    /// A single-use heap swap can open the encounter once. On the
    /// return visit the installed program only has its remaining pumps.
    fn install_for_retry(&self, ice: &Seen, strength: i64, rows: usize, bank: i64) -> Installation {
        let installed = || self.rig().filter(|p| !p.suppressed && p.id.is_some());
        let runner = &self.view.runner;
        let answer = |id: PrintId, reduction: i64| {
            let base = i64::from(id.card().cost.unwrap_or_default());
            let setup = (base - reduction).max(0);
            if setup > bank {
                return Installation::None;
            }
            let Some(d) = definition(id) else {
                return Installation::None;
            };
            let mut tool = Seen {
                id: Some(id),
                installed_this_turn: true,
                ..Default::default()
            };
            for e in effects(id, Event::Installed) {
                if let Effect::Runner(RunnerEffect::Power(n)) = e {
                    tool.counters.power += i64::from(n);
                }
            }
            if self
                .breaker_price_at(&tool, ice, strength, rows)
                .is_none_or(|p| p + setup > bank)
            {
                return Installation::None;
            }
            if let Some(breaker) = d.breaker
                && let Pump::Power(n) = breaker.pump
            {
                let peak = i64::from(id.card().strength.unwrap_or(0))
                    + i64::from(n) * (tool.counters.power / 2);
                if peak < strength {
                    return Installation::Once;
                }
            }
            Installation::Both
        };
        if runner.deck > 0
            && let Some(list) = self.opponent
            && let Some(fee) = installed().filter_map(rules).filter_map(search_fee).min()
            && list.keys().any(|&id| {
                id.card().kind == Kind::Program
                    && self.memory.knowledge.possible(self.opponent, id.name()) > 0
                    && answer(id, -fee) != Installation::None
            })
        {
            return Installation::Both;
        }
        if !installed().any(|p| printed(p).is_some_and(|c| c.kind == Kind::Program)) {
            return Installation::None;
        }
        let mut reload = false;
        for swap in installed()
            .filter_map(rules)
            .filter_map(|d| d.heap_install)
            .filter(|swap| swap.trade_hint.is_some())
        {
            let mut single = false;
            for id in runner
                .discard
                .iter()
                .chain(installed())
                .filter_map(|p| p.id)
                .filter(|id| (swap.accepts)(*id))
            {
                match answer(id, i64::from(swap.discount)) {
                    Installation::Both => return Installation::Both,
                    Installation::Once => single = true,
                    Installation::None => {}
                }
            }
            if single && reload {
                return Installation::Both;
            }
            reload |= single;
        }
        if reload {
            Installation::Once
        } else {
            Installation::None
        }
    }

    fn bioroid_clicks(&self, site: &Server, ice: &Seen, bank: i64) -> Clicks {
        let Some(text) = rules(ice).and_then(|d| d.ice) else {
            return Clicks::default();
        };
        if text.break_clicks == 0
            || self.can_bypass(ice)
            || hosted_bypass(ice, text.subs.len()).is_some_and(|n| n <= bank)
        {
            return Clicks::default();
        }
        let stop = text
            .subs
            .iter()
            .filter(|row| matches!(row, Subroutine::EndRun))
            .count();
        let lock = text
            .subs
            .iter()
            .filter(|row| matches!(row, Subroutine::PreventStealTrash))
            .count();
        let rows = stop + lock;
        if rows == 0 {
            return Clicks::default();
        }
        let strength = ice
            .strength
            .or_else(|| crate::runner::projected_strength(ice.id?, &site.id, ice.suppressed))
            .unwrap_or_default();
        if self
            .rig()
            .any(|p| self.breaker_price_at(p, ice, strength, rows).is_some())
            || self.grip_answer_risk(ice, site) >= 0.5
        {
            return Clicks::default();
        }
        let cost = |n: usize| {
            n.div_ceil(usize::from(text.break_count.max(1))) as i64 * i64::from(text.break_clicks)
        };
        match self.install_for_retry(ice, strength, rows, bank) {
            Installation::Both => Clicks::default(),
            Installation::Once => Clicks {
                repeat: cost(stop),
                ..Clicks::default()
            },
            Installation::None => Clicks {
                single: cost(rows),
                first: cost(stop),
                repeat: cost(rows),
            },
        }
    }

    /// Reserve clicks for the steal as well as the approach. If this
    /// identity forces a retry, remove the sacrificed layer on that retry.
    pub(in crate::corp) fn stops_by_clicks(
        &self,
        site: &Server,
        change: Layer<'_>,
        agenda: PrintId,
        mut budget: i64,
    ) -> bool {
        if self.opponent.is_none() {
            return false;
        }
        let subtype = self.trash_to_stop();
        let steal = definition(agenda).map_or(0, |d| i64::from(d.steal_clicks));
        let available = 4 + self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(rules)
            .flat_map(|d| d.modifiers)
            .map(|m| {
                if let Modifier::RunnerClicks(n) = *m {
                    i64::from(n)
                } else {
                    0
                }
            })
            .sum::<i64>();
        let mut once = 1 + steal;
        let mut twice = 2 + steal;
        let mut remove = subtype
            .filter(|kind| {
                site.root.iter().any(|p| {
                    p.rezzed
                        && printed(p)
                            .is_some_and(|c| c.kind == Kind::Upgrade && c.has_subtype(kind))
                })
            })
            .map(|_| 0);
        let bank = self.view.runner.credits + available - 1;
        for ice in change.layers(site) {
            if ice.suppressed || fee(ice) > budget || !self.payable_layer(ice, 0) {
                continue;
            }
            budget -= fee(ice);
            let clicks = self.bioroid_clicks(site, ice, bank);
            once += clicks.single;
            twice += clicks.first + clicks.repeat;
            if subtype.is_some_and(|s| printed(ice).is_some_and(|c| c.has_subtype(s)))
                && (clicks.repeat > 0 || ice.rezzed || self.install_threat(ice, site) >= 2.)
            {
                remove = Some(clicks.repeat.min(remove.unwrap_or(i64::MAX)));
            }
        }
        once > available || remove.is_some_and(|n| twice - n > available)
    }

    fn trash_to_stop(&self) -> Option<&'static str> {
        self.view
            .corp
            .active_identity
            .and_then(definition)
            .and_then(|d| {
                d.ai.iter().find_map(|h| match *h {
                    Hint::TrashToStop(kind) => Some(kind),
                    _ => None,
                })
            })
    }

    pub(in crate::corp) fn sacrifice_cost(&self, site: &Server, p: &Seen) -> f64 {
        let Some(face) = printed(p) else {
            return f64::INFINITY;
        };
        let replacement = f64::from(face.cost.unwrap_or(0)) / 2.;
        if face.kind != Kind::Ice {
            return replacement + 1.;
        }
        let retry =
            self.opponent.is_some() && self.view.runner.clicks > 0 && site.root.iter().any(agenda);
        let clicks = if retry {
            self.bioroid_clicks(site, p, self.view.runner.credits + 3)
                .single
        } else {
            0
        };
        replacement + self.install_threat(p, site) + 10. * clicks as f64
    }

    fn save_breach(&self, site: &Server, subtype: &str) -> bool {
        let runner = &self.view.runner;
        let name = site.id.as_str();
        if site.root.iter().any(agenda)
            || name == "archives" && self.view.corp.discard.iter().any(agenda)
        {
            return true;
        }
        let width = self.installed_accesses(name) as usize;
        if self.opponent.is_some()
            && match name {
                "hq" => self.hq_risk(None, width).1 >= 1.,
                "rd" => self.rd_risk(width).is_some_and(|(_, win)| win >= 1.),
                _ => false,
            }
        {
            return true;
        }
        if runner.clicks > 0 && self.view.servers.iter().flat_map(|s| &s.root).any(agenda) {
            return false;
        }
        let remaining = runner.goal - runner.points;
        let multiple = match name {
            "hq" => {
                let goals = self.hand.iter().filter(agenda).count();
                let winning = self.hand.iter().any(|p| {
                    agenda(p)
                        && printed(p)
                            .and_then(|c| c.points)
                            .is_some_and(|n| i64::from(n) >= remaining)
                });
                if goals == 0 || !winning && (goals * 2 < self.hand.len() || width <= 1) {
                    return false;
                }
                width > 1
            }
            "rd" if remaining <= 2 && self.view.corp.deck > 0 => width >= 3,
            _ => return false,
        };
        runner.clicks == 0
            || multiple
                && site.ice.iter().chain(&site.root).any(|p| {
                    p.rezzed
                        && printed(p).is_some_and(|c| c.has_subtype(subtype))
                        && self.sacrifice_cost(site, p) <= 3.
                })
    }

    pub(crate) fn stop_by_trashing(&self, action: &Offer) -> Option<i64> {
        let run = self.view.run.as_ref()?;
        if action.kind == "ability"
            && let Some(stop) = rules(action)?.abilities.iter().find(|a| {
                matches!(a.cost, Cost::RemoveTag | Cost::TrashAndAdvance(0))
                    && matches!(
                        a.effects(),
                        [Effect::Corp(trace7_rules::cards::CorpEffect::EndRun)]
                    )
            })
        {
            let site = self.server(&run.server);
            let risk = match run.server.as_str() {
                "archives" => self.view.corp.discard.iter().any(agenda),
                "rd" => self.view.corp.deck > 0,
                "hq" => self.hand.iter().any(agenda),
                _ => site.root.iter().any(agenda),
            };
            // Let the attacking player pay for each layer. Decide
            // whether the threatened breach merits a sacrifice only
            // when all ordinary defenses have been passed.
            let worthwhile = match stop.cost {
                Cost::RemoveTag => risk,
                Cost::TrashAndAdvance(0) => {
                    site.root.iter().any(agenda) || risk && self.view.runner.clicks == 0
                }
                _ => return None,
            };
            return Some(if run.phase == "approach-server" && worthwhile {
                150
            } else {
                -10
            });
        }
        let identity = self.view.corp.active_identity?;
        if action.kind == "ability" && action.id == Some(identity) {
            let subtype = self.trash_to_stop()?;
            return Some(
                if run.phase == "approach-server"
                    && self.save_breach(self.server(&run.server), subtype)
                {
                    150
                } else {
                    -10
                },
            );
        }
        if action.kind == "select" && self.view.focus.as_ref()?.id == Some(identity) {
            self.trash_to_stop()?;
            let s = self.server(&run.server);
            let card = s
                .ice
                .iter()
                .chain(&s.root)
                .find(|p| Some(&p.uid) == action.card.as_ref())?;
            return Some(300 - (10. * self.sacrifice_cost(s, card)).round() as i64);
        }
        None
    }
}
