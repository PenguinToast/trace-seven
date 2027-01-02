//! The current window owns access, pending decisions and its encounter.
//! Effects that last for the run follow just the windows borrowing that
//! attack. The caller stack also contains unrelated work, so walking to
//! its bottom or choosing a frame by server or ice identity is incorrect.
use super::{Game, Interrupted, Run, RunEffects, RunOwner, Uid};

impl Interrupted {
    pub(super) fn borrows(continuation: Option<Self>, caller: Option<&Run>) -> bool {
        continuation.is_some_and(|i| i.during_run) && caller.is_some()
    }
}

impl Game {
    /// A resolving event can still supply an ability during a borrowed
    /// access or at run end. An unrelated standalone window cannot.
    pub(crate) fn attack_source(&self) -> Option<Uid> {
        self.run.as_ref()?.attack_source()
    }
}

impl Run {
    /// A suspended caller can still distinguish two copies after this
    /// decision, even if the current window borrows none of its effects.
    /// Inspect each window with its own normal lifetime rules.
    pub(crate) fn distinguishes_copy(&self, p: &crate::Piece) -> bool {
        let uid = p.uid;
        std::iter::successors(Some(self), |r| r.suspended.as_deref()).any(|r| {
            let effects = r.run_effects();
            r.source == Some(uid)
                || r.trash_at_end().any(|(_, target)| target == uid)
                || r.used_this_run(uid)
                || effects.marked_programs.contains(&uid)
                || effects.disabled.contains(&uid)
                || effects.predictions.iter().any(|&(source, _)| source == uid)
                || effects
                    .leased
                    .iter()
                    .any(|(_, target)| target.uid == uid && target.handle == p.handle)
                || effects.deferred_rd.iter().any(|&(_, target)| target == uid)
                || effects.trash_next_access == Some(uid)
                || r.breach.archive_uses.contains(&p.installation_id().into())
                || r.has_break_state(uid)
        })
    }

    /// Only the attack's own arrival can close movement. A breach on
    /// the way in can still satisfy a later condition on that server.
    pub(super) fn note_breach(&mut self) {
        if self.borrows_attack() {
            let site = self.breach_server();
            if !self.run_effects().extra_breaches.iter().any(|s| s == site) {
                let site = site.to_owned();
                self.run_effects_mut().extra_breaches.push(site);
            }
        } else {
            self.reached_by_breach |= self.breach_server() == self.server;
        }
    }

    pub(crate) fn breached_attacked_server(&self) -> bool {
        self.reached_by_breach || self.run_effects().extra_breaches.contains(&self.server)
    }

    /// A breach during an attack borrows the attack's lasting effects.
    /// A standalone access or firing has a local lifetime of its own.
    /// A second real attack is a boundary, even on the same server.
    pub(super) fn borrows_attack(&self) -> bool {
        Interrupted::borrows(self.interrupted, self.suspended.as_deref())
    }

    pub(super) fn shares_effects_with(&self, owner: RunOwner) -> bool {
        self.effect_windows().any(|r| r.owner == owner)
    }

    pub(super) fn effect_windows(&self) -> impl Iterator<Item = &Self> {
        std::iter::successors(Some(self), |r| {
            r.suspended.as_deref().filter(|_| r.borrows_attack())
        })
    }

    pub(crate) fn effect_owner(&self) -> &Self {
        self.effect_windows().last().unwrap()
    }

    fn effect_owner_mut(&mut self) -> &mut Self {
        let mut owner = self;
        while owner.borrows_attack() {
            owner = owner.suspended.as_deref_mut().unwrap();
        }
        owner
    }

    pub fn run_effects(&self) -> &RunEffects {
        self.effect_owner().active.owned().expect("lifetime owner")
    }

    pub(crate) fn run_effects_mut(&mut self) -> &mut RunEffects {
        self.effect_owner_mut()
            .active
            .owned_mut()
            .expect("lifetime owner")
    }

    /// Reconstruct a recorded test position without exposing mutable
    /// effects to production observers or simulations.
    #[cfg(feature = "test-fixtures")]
    pub fn fixture_effects(&mut self) -> &mut RunEffects {
        self.run_effects_mut()
    }

    /// Costs and abilities requiring a real attack cannot use the local
    /// lifetime of an off-run encounter.
    pub(crate) fn attack(&self) -> Option<&Self> {
        let owner = self.effect_owner();
        owner.interrupted.is_none().then_some(owner)
    }

    pub(crate) fn attack_source(&self) -> Option<Uid> {
        self.attack()?.source
    }

    pub(super) fn attack_mut(&mut self) -> Option<&mut Self> {
        let owner = self.effect_owner_mut();
        owner.interrupted.is_none().then_some(owner)
    }

    pub(super) fn record_broken_rows(&mut self) {
        if self.subs.iter().any(|row| row.broken) {
            self.run_effects_mut().broke_subroutine = true;
        }
    }

    /// The encounter address on a pending payment is local to a window.
    /// Delays such as Chum count encounters across the whole attack.
    pub(super) fn effect_ordinal(&self) -> u16 {
        self.legacy_encounter_base
            .saturating_add(self.active_encounter())
    }
}
