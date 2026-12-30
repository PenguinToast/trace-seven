//! A forecast selects which rules still apply. The current access can lose
//! permission without affecting another copy of the same title. A new run
//! drops the earlier run's restrictions but keeps the turn's allowances.
use super::*;
use crate::{PrintId, prevention::DamageCosts};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StealScope {
    Access,
    Run,
    NextRun(Option<PrintId>),
    NextRunnerTurn,
}

/// Public facts, never physical addresses. As with Player, the v1 policy
/// output is a projection of the turn limits only. Native decisions receive
/// the complete observation, rebuilt from the game on every resume.
#[derive(Clone, Default, Debug, Hash, PartialEq, serde::Serialize)]
pub struct StealLimits {
    pub all: bool,
    pub outside_archives: bool,
    pub denied: Vec<PrintId>,
    #[serde(skip)]
    run_titles: Vec<PrintId>,
    #[serde(skip)]
    run_locked: bool,
    #[serde(skip)]
    access_locked: bool,
    #[serde(skip)]
    damage: DamageCosts,
}

fn allowance(identity: Option<PrintId>) -> Option<Modifier> {
    definition(identity?)?.modifiers.iter().copied().find(|m| {
        matches!(
            m,
            Modifier::OneStealPerTurn | Modifier::OneNonArchivesStealPerTurn
        )
    })
}

impl Game {
    fn steal_allowance(&self) -> Option<Modifier> {
        allowance((!self.suppressed(self.corp.identity.uid)).then_some(self.corp.identity.id))
    }

    pub(crate) fn steal_restricted(&self) -> bool {
        self.stolen_this_turn && self.steal_allowance() == Some(Modifier::OneStealPerTurn)
    }

    pub(crate) fn steal_restricted_outside_archives(&self) -> bool {
        self.stolen_outside_archives
            && self.steal_allowance() == Some(Modifier::OneNonArchivesStealPerTurn)
    }
}

impl StealLimits {
    /// A hidden source must not identify itself through a cost restriction.
    pub(crate) fn visible(g: &Game, access: Option<Uid>, source: Option<PrintId>) -> Self {
        let mut limits = Self::capture(g, access);
        if source.is_none() {
            limits.damage = limits.damage.next_run(None);
        }
        limits
    }

    pub(super) fn capture(g: &Game, candidate: Option<Uid>) -> Self {
        let mut denied = Vec::new();
        for &(id, turn) in &g.protected_titles {
            if turn == g.serial && !denied.contains(&id) {
                denied.push(id);
            }
        }
        let run = g.run.as_ref();
        let access_locked = candidate.is_some_and(|uid| {
            run.is_some_and(|r| {
                r.access == Some(uid) && (r.prevent_steal || r.single_access && r.locked)
            }) || g
                .runner_state
                .aside
                .as_ref()
                .is_some_and(|a| a.prevent_steal && a.current == Some(uid))
        });
        Self {
            all: g.steal_restricted(),
            outside_archives: g.steal_restricted_outside_archives(),
            denied,
            run_titles: run
                .into_iter()
                .flat_map(Run::copy_protections)
                .map(|(id, _)| *id)
                .collect(),
            run_locked: run.is_some_and(Run::steal_locked),
            access_locked,
            damage: DamageCosts::current(g),
        }
    }

    /// Whether two hypothetical steals would use the same allowance.
    pub fn limited(identity: Option<PrintId>, archives: bool) -> bool {
        match allowance(identity) {
            Some(Modifier::OneStealPerTurn) => true,
            Some(Modifier::OneNonArchivesStealPerTurn) => !archives,
            _ => false,
        }
    }

    /// Resolve the lifetime once. Both quotes and estimate reuse depend on
    /// exactly this set of surviving restrictions.
    pub fn at(&self, scope: StealScope) -> StealWindow<'_> {
        let mut window = StealWindow {
            locked: self.all,
            outside_archives: self.outside_archives,
            denied: &self.denied,
            protected: &self.run_titles,
            damage: self.damage,
        };
        match scope {
            StealScope::Access => window.locked |= self.run_locked || self.access_locked,
            StealScope::Run => window.locked |= self.run_locked,
            StealScope::NextRun(source) => {
                window.protected = &[];
                window.damage = self.damage.next_run(source);
            }
            StealScope::NextRunnerTurn => return StealWindow::default(),
        }
        window
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StealWindow<'a> {
    locked: bool,
    outside_archives: bool,
    denied: &'a [PrintId],
    protected: &'a [PrintId],
    damage: DamageCosts,
}

impl StealWindow<'_> {
    pub fn may_steal(self, archives: bool) -> bool {
        !self.locked && (archives || !self.outside_archives)
    }

    pub fn permits(
        self,
        id: PrintId,
        archives: bool,
        requires_copy: bool,
        mut scored: impl Iterator<Item = PrintId>,
    ) -> bool {
        self.may_steal(archives)
            && !self.denied.contains(&id)
            && !self.protects_copies(id)
            && (!requires_copy || scored.any(|p| p == id))
    }

    /// This protection also covers trashing a revealed card.
    pub fn protects_copies(self, id: PrintId) -> bool {
        self.protected.contains(&id)
    }

    pub fn net_cost_blocked(self, active: impl Iterator<Item = PrintId>) -> bool {
        self.damage.net_blocked(active)
    }
}
