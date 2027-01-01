//! Job decisions use the Runner's known reports and current menu only.
//! Ice order and unscouted plan information never enter these estimates.
mod opening;
use super::*;
use trace7_rules::observation::{HeistIce as Ice, HeistJob as Job, HeistPlan as Plan, Raid};

pub(super) fn class(p: &impl Visible) -> Option<Ice> {
    match rules(p)?.breaker?.class {
        Class::Barrier => Some(Ice::Barrier),
        Class::CodeGate => Some(Ice::CodeGate),
        Class::Sentry => Some(Ice::Sentry),
        _ => None,
    }
}

pub(super) fn relay_pair(hq: Ice) -> [Ice; 2] {
    [
        hq,
        match hq {
            Ice::Barrier => Ice::CodeGate,
            Ice::CodeGate => Ice::Sentry,
            Ice::Sentry => Ice::Barrier,
        },
    ]
}

impl Seat<'_> {
    pub(super) fn warehouse_guard(&self, raid: &Raid) -> Ice {
        if raid.edition >= 15
            && self
                .view
                .corp
                .identity
                .is_some_and(|p| matches!(p.card().faction.as_str(), "haas_bioroid" | "nbn"))
        {
            Ice::CodeGate
        } else {
            Ice::Barrier
        }
    }
    fn anchored_redraw(&self, raid: &Raid) -> Option<bool> {
        if !matches!(raid.job, Job::Relay | Job::Warehouse) || self.hand.len() < 3 {
            return None;
        }
        let (fixed, loose) = self.hand.split_at(2);
        let needed = |ice| match raid.job {
            Job::Relay => raid
                .ice
                .map_or(ice == Ice::CodeGate, |hq| relay_pair(hq).contains(&ice)),
            _ => {
                ice == self.warehouse_guard(raid)
                    || (ice == Ice::Sentry
                        && self
                            .view
                            .corp
                            .identity
                            .is_some_and(|p| p.card().faction == "jinteki"))
            }
        };
        let funded = fixed
            .iter()
            .any(|p| matches!(p.id.map(|p| p.name()), Some("overclock" | "tread_lightly")));
        Some(!loose.iter().any(|p| {
            match p.id.map(|p| p.name()) {
                Some("mutual_favor" | "sure_gamble" | "creative_commission" | "overclock") => true,
                Some("clean_getaway" | "tread_lightly" | "bravado")
                    if raid.job == Job::Warehouse && !funded =>
                {
                    true
                }
                _ => class(p)
                    .is_some_and(|ice| needed(ice) && !fixed.iter().any(|q| class(q) == Some(ice))),
            }
        }))
    }

    // Relay and timed jobs have an absolute clock. In an agenda race
    // committing to the bonus gives the Runner one more complete turn.
    pub(super) fn bonus_deadline(&self, raid: &Raid) -> u32 {
        match raid.job {
            Job::Relay if raid.edition >= 13 => 3,
            Job::Relay => 2,
            _ if raid.edition >= 10 => self.view.turn + 1,
            Job::Evidence => 3,
            _ => 4,
        }
    }

    fn cache_viable(&self, raid: &Raid) -> bool {
        let remote = self.server("remote1");
        let clicks =
            (i64::from(self.bonus_deadline(raid)) - i64::from(self.view.turn)) * 4 + self.clicks;
        if clicks < 5
            || self.view.runner.tags > 0
            || self.hand.len() < 2
            || remote.root_slots().is_empty()
            || remote
                .root_contents()
                .any(|p| p.id.is_none() && p.counters.advancement > 0)
        {
            return false;
        }
        let mut budget = self.credits + clicks - 3;
        for ice in &remote.ice {
            if ice.id.is_none() {
                if remote.ice.len() > 1
                    || !raid
                        .ice
                        .is_some_and(|need| self.rig().any(|p| class(p) == Some(need)))
                {
                    return false;
                }
                budget -= 4;
            } else if let Some(price) = self.layer_cost(ice).map(|q| q.total()) {
                budget -= price;
            } else {
                return false;
            }
        }
        budget >= 0
    }

    pub(super) fn job_decision(&self) -> Option<usize> {
        let raid = self.view.heist.as_ref()?;
        if let Some(i) = self.raid_resources(raid) {
            return Some(i);
        }
        let find = |kind| {
            self.view
                .offers
                .iter()
                .position(|a| a.kind == kind && !a.early_answer && !a.secondary)
        };
        let runner = &self.view.runner;
        match self.view.phase {
            "mulligan" => {
                return find(if self.anchored_redraw(raid)? {
                    OfferKind::Mulligan
                } else {
                    OfferKind::Keep
                });
            }
            "choice"
                if self
                    .view
                    .offers
                    .iter()
                    .any(|a| a.mode.as_deref() == Some("extract")) =>
            {
                let wanted = if self.cache_viable(raid) {
                    "push"
                } else {
                    "extract"
                };
                return self
                    .view
                    .offers
                    .iter()
                    .position(|a| a.mode.as_deref() == Some(wanted));
            }
            "choice" if self.view.focus.as_ref().is_some_and(opening::search) => {
                let need = self.opening_breaker(raid)?;
                // Both answers to the later installation question refer to
                // the tutored print. Only the selection asks for a class.
                return self.view.offers.iter().position(|a| {
                    matches!(a.kind, OfferKind::Select | OfferKind::Choice)
                        && a.answer.is_none()
                        && !a.unselect
                        && class(a) == Some(need)
                });
            }
            "action" if self.view.run.is_none() && self.level == ARCHITECT => (),
            _ => return None,
        }
        if raid.job == Job::Hq {
            // Protection usable during a run cannot absorb scoring damage.
            if raid.plan == Some(Plan::Damage) && self.clicks == 1 && self.hand.len() < 3 {
                if runner.deck == 0 {
                    return self.view.offers.iter().position(|a| {
                        a.kind == OfferKind::Play
                            && a.id.is_some_and(|id| id.name() == "ashen_epilogue")
                    });
                }
                return find(OfferKind::Draw);
            }
            return None;
        }
        let threat = raid.plan == Some(Plan::Blackout)
            || (raid.plan.is_none()
                && self
                    .view
                    .corp
                    .identity
                    .is_some_and(|id| id.card().faction == "nbn"));
        let drago = self
            .view
            .servers
            .iter()
            .flat_map(|s| s.root_contents())
            .any(|p| {
                p.rezzed && !p.suppressed && p.id.is_some_and(|id| id.name() == "drago_ivanov")
            });
        if self.clicks == 1
            && threat
            && (runner.tags > 0 || drago)
            && self.hand.len() <= 4
            && self.view.turn < self.bonus_deadline(raid)
        {
            if raid.progress > 0
                && let [target] = raid.targets.as_slice()
                && let Some(price) = self.server(target).ice.iter().try_fold(0, |n, p| {
                    p.rezzed.then_some(())?;
                    Some(n + self.layer_cost(p).map(|q| q.total())?)
                })
                && price <= self.credits
            {
                return self
                    .view
                    .offers
                    .iter()
                    .position(|a| a.kind == OfferKind::Run && a.server.as_ref() == Some(target));
            }
            if runner.tags == 1
                && !drago
                && let Some(i) = find(OfferKind::RemoveTag)
            {
                return Some(i);
            }
            if self.hand.len() == 3 && runner.limit >= 4 && runner.deck > 0 {
                return find(OfferKind::Draw);
            }
        }
        if raid.plan == Some(Plan::Blackout)
            && runner.tags > 0
            && self.hand.len() < 4
            && runner.deck > 0
            && self.clicks_to_clear_tags(runner.tags, self.credits) > self.clicks
        {
            return find(OfferKind::Draw);
        }
        self.prepare_opening(raid)
    }

    pub(super) fn raid_access_cover(&self) -> i64 {
        if !self.finale() {
            return 0;
        }
        self.rig()
            .filter(|p| !p.suppressed && p.id.is_some_and(|id| id.name() == "airbladex_jsrf_ed"))
            .map(|p| p.counters.power)
            .sum()
    }
}
