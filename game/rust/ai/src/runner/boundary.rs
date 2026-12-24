//! Follow a first-success replacement through retries. The chosen server is
//! public. Success consumes the assignment, even if a jack-out preceded it.
use super::*;
use trace7_rules::cards::{AlternativeBreach, Event, effects};

pub(super) fn denies_success(site: &Server) -> bool {
    site.root
        .iter()
        .any(|p| p.rezzed && !p.suppressed && crate::tolls::suppresses_success(p))
}

pub(super) fn virus_on_success(piece: &Seen, central: bool) -> i64 {
    piece
        .id
        .into_iter()
        .flat_map(|id| {
            effects(id, Event::SuccessfulRun)
                .chain(effects(id, Event::SuccessfulCentral).filter(move |_| central))
        })
        .filter_map(|e| match e {
            Effect::AddVirus(n) | Effect::OptionalVirus(n) => Some(i64::from(n)),
            _ => None,
        })
        .sum()
}

pub(super) fn virus_on_central(piece: &Seen) -> i64 {
    virus_on_success(piece, true)
}

impl Seat<'_> {
    pub(crate) fn success_blocked(&self, server: &str) -> bool {
        denies_success(self.server(server))
    }

    /// A pending run can carry a neutral outcome after its original
    /// blocker leaves. Forecasts of other approaches use the visible root.
    pub(crate) fn arrival_succeeds(&self, site: &str) -> bool {
        if self.view.run.as_ref().is_some_and(|r| r.server == site) {
            self.projected_success().is_some()
        } else {
            !self.success_blocked(site)
        }
    }

    /// The reached root can prevent a redirect. After a redirect, the
    /// destination decides success. Both neutral outcomes still allow access.
    pub(crate) fn projected_success(&self) -> Option<&str> {
        let run = self.view.run.as_ref()?;
        if run.prevent_success || self.success_blocked(&run.server) {
            return None;
        }
        if let Some(target) = run.instruction.and_then(|r| r.success_server) {
            return (!self.success_blocked(target.id())).then_some(target.id());
        }
        Some(&run.server)
    }

    pub(super) fn mark_breach(&self) -> Option<usize> {
        let f = self.view.focus.as_ref()?;
        if self.view.phase != "choice" || self.view.run.is_some() {
            return None;
        }
        let AlternativeBreach::GainFirstChosen(gain) = rules(f)?.alternative_breach? else {
            return None;
        };
        let mode = if self.profitable_assignment(i64::from(gain)) {
            "archives"
        } else {
            "skip"
        };
        self.view
            .offers
            .iter()
            .position(|a| a.kind == "choice" && a.mode.as_deref() == Some(mode))
    }

    /// Use the same route at install and assignment. A visible agenda
    /// needs a real breach and an uncertain layer can use up the payout.
    pub(super) fn profitable_assignment(&self, gain: i64) -> bool {
        !self.success_blocked("archives")
            && !self.view.corp.discard.iter().any(agenda)
            && self
                .server("archives")
                .ice
                .iter()
                .try_fold(0i64, |fee, ice| {
                    Some(
                        fee + if ice.rezzed {
                            self.layer_cost(ice).map(|q| q.ordinary(0))?
                        } else {
                            2
                        },
                    )
                })
                .is_some_and(|fee| fee < gain)
    }

    pub(crate) fn breach_reward(&self, server: &str) -> Option<i64> {
        if !self.arrival_succeeds(server)
            || self.memory.runs.reached_server(server)
            || self.view.central_runs.iter().any(|s| s == server)
        {
            return None;
        }
        self.rig()
            .filter(|p| !p.suppressed && p.marked_server.as_deref() == Some(server))
            .filter_map(|p| match rules(p)?.alternative_breach? {
                AlternativeBreach::GainFirstChosen(amount) => Some(i64::from(amount)),
                _ => None,
            })
            .max()
    }

    /// Replacing access doesn't prevent a successful run. Keep the same
    /// benefits as a central with no prizes, including the value of adding
    /// virus counters and the higher value of income when short on cash.
    pub(super) fn replacement_value(&self, server: &str, gain: i64) -> i64 {
        let income = self.successful_run_income(server) + self.designated_income(server);
        let virus = matches!(server, "hq" | "rd" | "archives")
            && self.rig().any(|p| !p.suppressed && virus_on_central(p) > 0);
        240 * gain
            + 40 * i64::from(server == "archives")
            + 55 * i64::from(virus)
            + income * if self.credits < 10 { 135 } else { 65 }
    }

    pub(super) fn designated_income(&self, server: &str) -> i64 {
        if !self.arrival_succeeds(server) {
            return 0;
        }
        self.rig()
            .filter(|p| !p.suppressed && self.memory.runs.marked(&p.uid) == Some(server))
            .filter_map(|p| {
                effects(p.id?, Event::SuccessfulRun).find_map(|effect| match effect {
                    Effect::Take(amount) => Some(p.counters.credit.min(i64::from(amount))),
                    _ => None,
                })
            })
            .sum()
    }
}
