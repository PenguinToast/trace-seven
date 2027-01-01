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
    pub(crate) fn breached_attacked_server(&self) -> bool {
        self.breached_target || self.run_effects().extra_breaches.contains(&self.server)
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

    /// Read compatibility only. A pre-owner access could save run effects
    /// locally. Drain those fields once, retaining the active window and
    /// its signed encounter/row IDs. New access frames save no local copy.
    pub(super) fn bind_borrowed_effects(&mut self) -> super::Result<()> {
        if let Some(caller) = self.suspended.as_deref_mut() {
            caller.bind_borrowed_effects()?;
        }
        // A previous writer overloaded the run lock for an individual
        // other-root access. Preserve the prohibition only on that card.
        if self.breach.single_access
            && let Some(local) = self.active.owned_mut()
            && local.locked
            && local.lock_source.is_none()
        {
            self.breach.prevent_steal = true;
            local.locked = false;
        }
        self.bind_breach_penalty();
        if !self.borrows_attack() {
            return Ok(());
        }
        let Some(mut local) = self.active.take_legacy_effects() else {
            return Ok(());
        };
        if local.encounters != 0 {
            // Previously both parent and child could be in encounter 1.
            // Translate only the ordinal used by effects. Never change a
            // signed encounter, a pending payment, or a row's stable ID.
            let base = self.run_effects().encounters;
            self.legacy_encounter_base = base;
            for ordinal in local
                .following
                .iter_mut()
                .map(|item| &mut item.index)
                .chain(local.grants.iter_mut().filter_map(|grant| match grant {
                    super::grants::Grant::Prefix(_, index, _) => Some(index),
                    _ => None,
                }))
            {
                *ordinal = ordinal.checked_add(base).ok_or("Too many encounters")?;
            }
        }
        // Old granted rows referred to slots in a window-local list.
        // Translate their lookup slots before appending, never their IDs.
        if !local.grants.is_empty() {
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
        attack.history.absorb(local.history)?;
        attack.extra_breaches.append(&mut local.extra_breaches);
        if local.prevent_success {
            attack.prevent_success = true;
            attack.suppressor = local.suppressor;
        }
        attack.locked |= local.locked;
        attack.lock_source = local.lock_source.or(attack.lock_source);
        attack.hq_selector = local.hq_selector.or(attack.hq_selector);
        attack.protected_prints.append(&mut local.protected_prints);
        attack.free_steals.append(&mut local.free_steals);
        for (total, added) in attack.central_access.iter_mut().zip(local.central_access) {
            *total = total.checked_add(added).ok_or("Access limit")?;
        }
        attack.leased.append(&mut local.leased);
        attack.deferred_rd.append(&mut local.deferred_rd);
        attack.predictions.append(&mut local.predictions);
        attack.trash_next_access = local.trash_next_access.or(attack.trash_next_access);
        attack.stack_exit.append(&mut local.stack_exit);
        if let Some((source, amount)) = local.grip_fee {
            let (_, due) = attack.grip_fee.get_or_insert((source, 0));
            *due = due.checked_add(amount).ok_or("Grip toll limit")?;
        }
        attack.prevent_breach |= local.prevent_breach;
        attack.spent_stealth |= local.spent_stealth;
        attack.no_spend |= local.no_spend;
        attack.first_corp_net |= local.first_corp_net;
        attack.claimed_nonagenda |= local.claimed_nonagenda;
        attack.marked_programs.append(&mut local.marked_programs);
        // Actual access counts were mirrored in each ancestor, so the
        // owner's existing counts are already complete.
        if let Some(limit) = local.access_limit.take() {
            attack.access_limit = Some(attack.access_limit.map_or(limit, |n| n.min(limit)));
        }
        attack.access_penalty = attack.access_penalty.saturating_add(local.access_penalty);
        attack.on_success.append(&mut local.on_success);
        attack.lingering.append(&mut local.lingering);
        attack.stolen |= local.stolen;
        attack.asset_trash_tax = attack.asset_trash_tax.saturating_add(local.asset_trash_tax);
        attack.breaker_tax = attack.breaker_tax.saturating_add(local.breaker_tax);
        attack.click_lost = attack.click_lost.saturating_add(local.click_lost);
        attack.derezzed_ice |= local.derezzed_ice;
        attack.clicks_to_break |= local.clicks_to_break;
        attack.tag_attempted |= local.tag_attempted;
        attack.no_install |= local.no_install;
        attack.stopped_once |= local.stopped_once;
        attack.jack_until_encounter |= local.jack_until_encounter;
        attack.rezzed_ice.append(&mut local.rezzed_ice);
        attack.no_jack_out |= local.no_jack_out;
        attack.disabled_programs |= local.disabled_programs;
        attack.resolved_subroutine |= local.resolved_subroutine;
        attack.broke_subroutine |= local.broke_subroutine;
        attack.activated.append(&mut local.activated);
        attack.used_breakers.append(&mut local.used_breakers);
        attack.disabled.append(&mut local.disabled);
        attack.break_locks.append(&mut local.break_locks);
        attack.printed_limits.append(&mut local.printed_limits);
        attack.retained_boosts.append(&mut local.retained_boosts);
        for (server, amount) in local.server_strength.drain(..) {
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
        attack.ice_strength.append(&mut local.ice_strength);
        attack.ice_boosts.append(&mut local.ice_boosts);
        attack.lasting_strength.append(&mut local.lasting_strength);
        attack.run_types.append(&mut local.run_types);
        attack.grants.append(&mut local.grants);
        attack.next_copies = attack.next_copies.saturating_add(local.next_copies);
        attack.successful_end.append(&mut local.successful_end);
        attack.following.append(&mut local.following);
        attack.trash_on_end.append(&mut local.trash_on_end);
        if local.encounters != 0 {
            attack.encounters = attack
                .encounters
                .checked_add(local.encounters)
                .ok_or("Too many encounters")?;
            if let Some(last) = local.last_encountered.take() {
                attack.last_encountered = Some(last);
            }
        }
        Ok(())
    }
}
