//! The current window owns access, pending decisions and its encounter.
//! Effects that last for the run follow just the windows borrowing that
//! attack. The caller stack also contains unrelated work, so walking to
//! its bottom or choosing a frame by server or ice identity is incorrect.
use super::{Game, Run, RunOwner, Uid};

impl Game {
    /// A resolving event can still supply an ability during a borrowed
    /// access or at run end. An unrelated standalone window cannot.
    pub(crate) fn attack_source(&self) -> Option<Uid> {
        self.run.as_ref()?.attack_source()
    }
}

impl Run {
    pub(crate) fn breached_attacked_server(&self) -> bool {
        self.breached_target || self.run_effects().extra_breaches.contains(&self.server)
    }

    /// A breach during an attack borrows the attack's lasting effects.
    /// A standalone access or firing has a local lifetime of its own.
    /// A second real attack is a boundary, even on the same server.
    pub(super) fn borrows_attack(&self) -> bool {
        self.interrupted.is_some_and(|i| i.during_run) && self.suspended.is_some()
    }

    pub(super) fn shares_effects_with(&self, owner: RunOwner) -> bool {
        self.effect_windows().any(|r| r.owner == owner)
    }

    pub(super) fn effect_windows(&self) -> impl Iterator<Item = &Self> {
        std::iter::successors(Some(self), |r| {
            r.suspended.as_deref().filter(|_| r.borrows_attack())
        })
    }

    pub fn run_effects(&self) -> &Self {
        self.effect_windows().last().unwrap()
    }

    pub(crate) fn run_effects_mut(&mut self) -> &mut Self {
        let mut owner = self;
        while owner.borrows_attack() {
            owner = owner.suspended.as_deref_mut().unwrap();
        }
        owner
    }

    /// Costs and abilities requiring a real attack cannot use the local
    /// lifetime of an off-run encounter.
    pub(crate) fn attack(&self) -> Option<&Self> {
        let owner = self.run_effects();
        owner.interrupted.is_none().then_some(owner)
    }

    pub(crate) fn attack_source(&self) -> Option<Uid> {
        self.attack()?.source
    }

    pub(super) fn attack_mut(&mut self) -> Option<&mut Self> {
        let owner = self.run_effects_mut();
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

    /// Read compatibility only. A pre-owner access could save run effects
    /// locally. Drain those fields once, retaining the active window and
    /// its signed encounter/row IDs. New access frames save no local copy.
    pub(super) fn bind_borrowed_effects(&mut self) -> super::Result<()> {
        if let Some(caller) = self.suspended.as_deref_mut() {
            caller.bind_borrowed_effects()?;
        }
        self.bind_breach_penalty();
        if !self.borrows_attack() {
            return Ok(());
        }
        if self.encounters != 0 {
            // Previously both parent and child could be in encounter 1.
            // Translate only the ordinal used by effects. Never change a
            // signed encounter, a pending payment, or a row's stable ID.
            let base = self.run_effects().encounters;
            self.legacy_encounter_base = base;
            for ordinal in self.following.iter_mut().map(|item| &mut item.index).chain(
                self.grants.iter_mut().filter_map(|grant| match grant {
                    super::grants::Grant::Prefix(_, index, _) => Some(index),
                    _ => None,
                }),
            ) {
                *ordinal = ordinal.checked_add(base).ok_or("Too many encounters")?;
            }
        }
        let history = self.take_saved_history();
        // Old granted rows referred to slots in a window-local list.
        // Translate their lookup slots before appending, never their IDs.
        if !self.grants.is_empty() {
            let base = self.run_effects().grants.len();
            for frame in self.encounter_states_mut() {
                for row in &mut frame.subs {
                    if let super::RowOrigin::Grant(slot) = &mut row.origin {
                        *slot = slot.saturating_add(base);
                    }
                }
            }
        }
        let attack = self.suspended.as_deref_mut().unwrap().run_effects_mut();
        attack.break_history_mut().absorb(history)?;
        if let Some(limit) = self.access_limit.take() {
            attack.access_limit = Some(attack.access_limit.map_or(limit, |n| n.min(limit)));
        }
        attack.access_penalty = attack
            .access_penalty
            .saturating_add(std::mem::take(&mut self.access_penalty));
        attack.on_success.append(&mut self.on_success);
        attack.lingering.append(&mut self.lingering);
        attack.stolen |= std::mem::take(&mut self.stolen);
        attack.asset_trash_tax = attack
            .asset_trash_tax
            .saturating_add(std::mem::take(&mut self.asset_trash_tax));
        attack.breaker_tax = attack
            .breaker_tax
            .saturating_add(std::mem::take(&mut self.breaker_tax));
        attack.click_lost = attack
            .click_lost
            .saturating_add(std::mem::take(&mut self.click_lost));
        attack.derezzed_ice |= std::mem::take(&mut self.derezzed_ice);
        attack.clicks_to_break |= std::mem::take(&mut self.clicks_to_break);
        attack.tag_attempted |= std::mem::take(&mut self.tag_attempted);
        attack.no_install |= std::mem::take(&mut self.no_install);
        attack.stopped_once |= std::mem::take(&mut self.stopped_once);
        attack.jack_until_encounter |= std::mem::take(&mut self.jack_until_encounter);
        attack.rezzed_ice.append(&mut self.rezzed_ice);
        attack.no_jack_out |= std::mem::take(&mut self.no_jack_out);
        attack.disabled_programs |= std::mem::take(&mut self.disabled_programs);
        attack.resolved_subroutine |= std::mem::take(&mut self.resolved_subroutine);
        attack.broke_subroutine |= std::mem::take(&mut self.broke_subroutine);
        attack.activated.append(&mut self.activated);
        attack.used_breakers.append(&mut self.used_breakers);
        attack.disabled.append(&mut self.disabled);
        attack.break_locks.append(&mut self.break_locks);
        attack.printed_limits.append(&mut self.printed_limits);
        attack.retained_boosts.append(&mut self.retained_boosts);
        for (server, amount) in self.server_strength.drain(..) {
            if let Some((_, total)) = attack
                .server_strength
                .iter_mut()
                .find(|(id, _)| *id == server)
            {
                *total = total.saturating_add(amount);
            } else {
                attack.server_strength.push((server, amount));
            }
        }
        attack.ice_strength.append(&mut self.ice_strength);
        attack.ice_boosts.append(&mut self.ice_boosts);
        attack.lasting_strength.append(&mut self.lasting_strength);
        attack.run_types.append(&mut self.run_types);
        attack.grants.append(&mut self.grants);
        attack.next_copies = attack
            .next_copies
            .saturating_add(std::mem::take(&mut self.next_copies));
        attack.successful_end.append(&mut self.successful_end);
        attack.following.append(&mut self.following);
        attack.trash_on_end.append(&mut self.trash_on_end);
        if self.encounters != 0 {
            attack.encounters = attack
                .encounters
                .checked_add(std::mem::take(&mut self.encounters))
                .ok_or("Too many encounters")?;
            if let Some(last) = self.last_encountered.take() {
                attack.last_encountered = Some(last);
            }
        }
        Ok(())
    }
}
