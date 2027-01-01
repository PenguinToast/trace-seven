//! Named saves combine run history with active allowances. Suspended
//! encounters have always stored only their own allowances.
use super::{
    EncounterState, Run, RunEffects,
    breakers::{Allowances, History},
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An access borrows either the suspended attack's effects or none of
/// them. Only a lifetime owner allocates storage. The old flat shape
/// (including the combined breaks map) exists only at the save boundary.
#[derive(Clone, Debug)]
pub(crate) struct Frame {
    pub(super) current: EncounterState,
    effects: Option<Box<RunEffects>>,
}

impl Frame {
    pub(super) fn new(effects: Option<RunEffects>) -> Self {
        Self {
            current: EncounterState::default(),
            effects: effects.map(Box::new),
        }
    }

    pub(super) fn owned(&self) -> Option<&RunEffects> {
        self.effects.as_deref()
    }

    pub(super) fn owned_mut(&mut self) -> Option<&mut RunEffects> {
        self.effects.as_deref_mut()
    }
}

impl Run {
    pub(crate) fn break_history(&self) -> &History {
        &self.run_effects().history
    }

    pub(crate) fn break_history_mut(&mut self) -> &mut History {
        &mut self.run_effects_mut().history
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Breaks<H, A> {
    #[serde(flatten)]
    history: H,
    #[serde(flatten)]
    allowances: A,
}

impl Serialize for Frame {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Active<'a> {
            #[serde(flatten)]
            current: &'a EncounterState,
            #[serde(flatten)]
            effects: &'a RunEffects,
            #[serde(skip_serializing_if = "Option::is_none")]
            breaks: Option<Breaks<&'a History, &'a Allowances>>,
        }

        let allowances = &self.current.allowances;
        let empty;
        let effects = if let Some(owner) = self.owned() {
            owner
        } else {
            empty = RunEffects::default();
            &empty
        };
        let history = &effects.history;
        let breaks =
            (!crate::is_default(history) || !crate::is_default(allowances)).then_some(Breaks {
                history,
                allowances,
            });
        Active {
            current: &self.current,
            effects,
            breaks,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Frame {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Saved {
            #[serde(flatten)]
            current: EncounterState,
            #[serde(flatten)]
            effects: RunEffects,
            #[serde(default)]
            breaks: Breaks<History, Allowances>,
        }

        let Saved {
            mut current,
            mut effects,
            breaks,
        } = Saved::deserialize(deserializer)?;
        current.allowances = breaks.allowances;
        effects.history = breaks.history;
        Ok(Self {
            current,
            effects: Some(Box::new(effects)),
        })
    }
}

impl Run {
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
        // An earlier writer could pause inside a borrowed breach before
        // the attack recorded the destination. The open cursor proves
        // this breach occurred. A direct access provides no such proof.
        if self.breach.active.is_some() {
            self.note_breach();
        }
        let Some(mut local) = self.active.effects.take() else {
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
        self.run_effects_mut().absorb_legacy(*local)
    }
}

impl RunEffects {
    // Only earlier saved games can have two sets of effects on one
    // attack. A live return has nothing to merge. Keep the owner's own
    // passage and full-break results, rez limit, initial Archives copies
    // and sole-upgrade exception. These were already attack-owned.
    fn absorb_legacy(&mut self, mut local: Self) -> super::Result<()> {
        self.history.absorb(local.history)?;
        self.extra_breaches.append(&mut local.extra_breaches);
        if local.prevent_success {
            self.prevent_success = true;
            self.suppressor = local.suppressor;
        }
        self.locked |= local.locked;
        self.lock_source = local.lock_source.or(self.lock_source);
        self.hq_selector = local.hq_selector.or(self.hq_selector);
        self.protected_prints.append(&mut local.protected_prints);
        self.free_steals.append(&mut local.free_steals);
        for (total, added) in self.central_access.iter_mut().zip(local.central_access) {
            *total = total.checked_add(added).ok_or("Access limit")?;
        }
        self.leased.append(&mut local.leased);
        self.deferred_rd.append(&mut local.deferred_rd);
        self.predictions.append(&mut local.predictions);
        self.trash_next_access = local.trash_next_access.or(self.trash_next_access);
        self.stack_exit.append(&mut local.stack_exit);
        if let Some((source, amount)) = local.grip_fee {
            let (_, due) = self.grip_fee.get_or_insert((source, 0));
            *due = due.checked_add(amount).ok_or("Grip toll limit")?;
        }
        self.prevent_breach |= local.prevent_breach;
        self.spent_stealth |= local.spent_stealth;
        self.no_spend |= local.no_spend;
        self.first_corp_net |= local.first_corp_net;
        self.claimed_nonagenda |= local.claimed_nonagenda;
        self.marked_programs.append(&mut local.marked_programs);
        // Actual access counts were mirrored in each ancestor, so the
        // owner's existing counts are already complete.
        if let Some(limit) = local.access_limit.take() {
            self.access_limit = Some(self.access_limit.map_or(limit, |n| n.min(limit)));
        }
        self.access_penalty = self.access_penalty.saturating_add(local.access_penalty);
        self.on_success.append(&mut local.on_success);
        self.lingering.append(&mut local.lingering);
        self.stolen |= local.stolen;
        self.asset_trash_tax = self.asset_trash_tax.saturating_add(local.asset_trash_tax);
        self.breaker_tax = self.breaker_tax.saturating_add(local.breaker_tax);
        self.click_lost = self.click_lost.saturating_add(local.click_lost);
        self.derezzed_ice |= local.derezzed_ice;
        self.clicks_to_break |= local.clicks_to_break;
        self.tag_attempted |= local.tag_attempted;
        self.no_install |= local.no_install;
        self.stopped_once |= local.stopped_once;
        self.jack_until_encounter |= local.jack_until_encounter;
        self.rezzed_ice.append(&mut local.rezzed_ice);
        self.no_jack_out |= local.no_jack_out;
        self.disabled_programs |= local.disabled_programs;
        self.resolved_subroutine |= local.resolved_subroutine;
        self.broke_subroutine |= local.broke_subroutine;
        self.activated.append(&mut local.activated);
        self.used_breakers.append(&mut local.used_breakers);
        self.disabled.append(&mut local.disabled);
        self.break_locks.append(&mut local.break_locks);
        self.printed_limits.append(&mut local.printed_limits);
        self.retained_boosts.append(&mut local.retained_boosts);
        for (server, amount) in local.server_strength.drain(..) {
            if let Some((_, total)) = self
                .server_strength
                .iter_mut()
                .find(|(id, _)| *id == server)
            {
                *total = total.saturating_add(amount);
            } else {
                self.server_strength.push((server, amount));
            }
        }
        self.ice_strength.append(&mut local.ice_strength);
        self.ice_boosts.append(&mut local.ice_boosts);
        self.lasting_strength.append(&mut local.lasting_strength);
        self.run_types.append(&mut local.run_types);
        self.grants.append(&mut local.grants);
        self.next_copies = self.next_copies.saturating_add(local.next_copies);
        self.successful_end.append(&mut local.successful_end);
        self.following.append(&mut local.following);
        self.trash_on_end.append(&mut local.trash_on_end);
        if local.encounters != 0 {
            self.encounters = self
                .encounters
                .checked_add(local.encounters)
                .ok_or("Too many encounters")?;
            if let Some(last) = local.last_encountered.take() {
                self.last_encountered = Some(last);
            }
        }
        Ok(())
    }
}
