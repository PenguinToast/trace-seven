//! Prepare for the first breach using public job rules or earned intel.
//! A successful breach can turn a search into a free installation, so keep
//! a tutor until after the first covered lane of a paired job.
use super::*;
use trace7_rules::cards::{Cost, Event, RunnerEffect, ai::Setup, effects};

pub(super) fn search(p: &impl Visible) -> bool {
    rules(p).is_some_and(|d| {
        d.ai.iter()
            .any(|h| matches!(h, Hint::Setup(Setup::BreakerSearch)))
    })
}

fn refill(p: &impl Visible) -> Option<(i64, i64)> {
    rules(p)?.ai.iter().find_map(|h| match h {
        Hint::ClearOrDraw { tags, cards } => Some((i64::from(*tags), i64::from(*cards))),
        _ => None,
    })
}

fn opening_payout(offer: &Offer) -> bool {
    if offer.kind != "play" || offer.early_answer || cost(offer) < 5 {
        return false;
    }
    rules(offer).is_some_and(|d| {
        d.ai.iter().any(|hint| match hint {
            Hint::Refill {
                credits,
                draw: 0,
                lose_click: false,
            } => i64::from(*credits) >= cost(offer) + 4,
            _ => false,
        })
    })
}

fn power_account(p: &impl Visible) -> bool {
    rules(p).is_some_and(|d| {
        d.abilities.iter().any(|a| matches!(a.cost, Cost::Power(1)))
            && d.ai.iter().any(|h| {
                matches!(
                    h,
                    Hint::EconomyAction {
                        mode: None,
                        payout: Payout::Fixed(2..)
                    }
                )
            })
    })
}

impl Seat<'_> {
    pub(super) fn opening_breaker(&self, h: &Raid) -> Option<Ice> {
        if h.pushing || h.job == Job::Hq {
            return None;
        }
        let need = match h.job {
            Job::Warehouse if h.progress > 0 && h.edition >= 14 => {
                if self.server("hq").ice.is_empty() {
                    return None;
                }
                self.warehouse_guard(h)
            }
            Job::Warehouse
                if h.edition >= 14
                    && self
                        .server("archives")
                        .ice
                        .first()
                        .and_then(Visible::print)
                        .is_none()
                    && self
                        .view
                        .corp
                        .identity
                        .is_none_or(|p| p.card().faction != "jinteki") =>
            {
                return None;
            }
            Job::Warehouse if self.view.turn == 1 => {
                if h.progress == 0 {
                    Ice::Sentry
                } else {
                    Ice::Barrier
                }
            }
            Job::Lab if self.view.turn == 1 => Ice::CodeGate,
            Job::Skyhook if self.view.turn == 1 => {
                if h.targets.iter().any(|id| id == "rd") {
                    Ice::CodeGate
                } else {
                    Ice::Barrier
                }
            }
            Job::Relay if self.view.turn == 1 => {
                let pair = relay_pair(h.ice?);
                let needed = ["hq", "rd"]
                    .into_iter()
                    .zip(pair)
                    .filter(|(id, _)| h.targets.iter().any(|t| t == id))
                    .map(|(_, lane)| lane);
                if needed.clone().any(|lane| self.equipped_for(lane)) {
                    return None;
                }
                needed
                    .clone()
                    .find(|&lane| self.hand.iter().any(|p| class(p) == Some(lane)))
                    .or_else(|| needed.into_iter().next())?
            }
            _ => return None,
        };
        (!self.equipped_for(need)).then_some(need)
    }

    pub(super) fn prepare_opening(&self, h: &Raid) -> Option<usize> {
        let offers = &self.view.offers;
        // Lock in a large upfront payout before a run or breaker
        // installation reduces the pool below the play cost.
        if self.view.turn == 1
            && let Some(i) = offers.iter().position(opening_payout)
        {
            return Some(i);
        }
        // Under tag pressure let the regular planner compare the immediate
        // breach against clearing tags before spending the bank on setup.
        if self.view.runner.tags > 0 {
            return None;
        }
        let need = self.opening_breaker(h)?;
        if self.hand.iter().any(|p| class(p) == Some(need)) {
            return offers
                .iter()
                .position(|a| a.kind == "play" && class(a) == Some(need));
        }
        offers.iter().position(|a| a.kind == "play" && search(a))
    }

    fn can_recharge(&self) -> bool {
        self.finale()
            && self.view.runner.active_identity.is_some_and(|id| {
                effects(id, Event::FirstRdRun)
                    .any(|e| matches!(e, Effect::Runner(RunnerEffect::Charge { .. })))
            })
    }

    pub(in crate::runner) fn first_run_charge(&self, lane: &str) -> i64 {
        if lane != "rd"
            || !self.can_recharge()
            || self.memory.runs.visits(lane) != 0
            || self.view.runner.identity_used.first() == Some(&true)
        {
            return 0;
        }
        self.rig()
            .filter(|p| !p.suppressed && p.counters.power > 0 && power_account(*p))
            .filter_map(rules)
            .flat_map(|d| d.ai)
            .filter_map(|hint| match hint {
                Hint::EconomyAction {
                    mode: None,
                    payout: Payout::Fixed(n),
                } => Some(i64::from(*n)),
                _ => None,
            })
            .max()
            .unwrap_or(0)
    }

    pub(crate) fn preserve_charge(&self, a: &Offer) -> bool {
        self.can_recharge()
            && power_account(a)
            && self
                .rig()
                .any(|p| Some(&p.uid) == a.card.as_ref() && p.counters.power == 1)
    }

    /// Leave a last counter in place so that it can be charged again.
    pub(super) fn raid_resources(&self, h: &Raid) -> Option<usize> {
        let r = &self.view.runner;
        let menu = &self.view.offers;
        if self.view.phase == "choice" {
            if let Some((count, _)) = self.view.focus.as_ref().and_then(refill) {
                let clear = r.tags >= count
                    || (r.tags > 0 && (r.deck == 0 || self.clicks == 0 || self.credits < 2));
                let mode = if clear { "remove-tags" } else { "draw" };
                if let Some(answer) = menu.iter().position(|a| a.mode.as_deref() == Some(mode)) {
                    return Some(answer);
                }
            }
            if r.other.iter().any(|p| refill(p).is_some()) {
                return menu
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| a.amount.is_some())
                    .max_by_key(|(_, a)| a.amount)
                    .map(|(i, _)| i);
            }
        }
        if h.job == Job::Hq && self.can_recharge() {
            let account = |a: &Offer| {
                self.rig()
                    .find(|p| Some(&p.uid) == a.card.as_ref() && power_account(*p) && !p.suppressed)
            };
            if let Some(i) = menu.iter().position(|a| {
                !a.early_answer
                    && account(a).is_some_and(|p| {
                        a.kind == "ability" && p.counters.power > 1
                            || a.kind == "select" && p.counters.power > 0
                    })
            }) {
                return Some(i);
            }
        }
        if self.view.phase != "action" || self.view.run.is_some() {
            return None;
        }
        let (i, (tags, cards)) = menu.iter().enumerate().find_map(|(i, a)| {
            (a.kind == "play" && !a.early_answer)
                .then(|| refill(a))
                .flatten()
                .map(|terms| (i, terms))
        })?;
        if r.tags >= tags
            || (r.tags == 0 && r.deck >= cards && self.hand.len() as i64 <= r.limit - 2)
        {
            return Some(i);
        }
        if r.tags > 0 {
            return menu.iter().position(|a| a.kind == "remove-tag");
        }
        None
    }
}
