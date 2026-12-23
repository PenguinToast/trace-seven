//! A modifier for the next encounter follows the run, including redirects.
//! Count encounters, not ice passes. Unrezzed ice must not consume it.
use super::{Event, Game, Result, Run, Uid, current};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Encounter {
    source: Uid,
    index: u16,
    strength: i16,
}

impl Run {
    pub(super) fn mark_next(&mut self, source: Uid, strength: i16) -> Result<()> {
        self.following.push(Encounter {
            source,
            index: self
                .encounters
                .checked_add(1)
                .ok_or("Too many encounters")?,
            strength,
        });
        Ok(())
    }

    pub(super) fn pending_strength(&self) -> i16 {
        self.following
            .iter()
            .filter(|effect| effect.index == self.active_encounter())
            .map(|effect| effect.strength)
            .fold(0, i16::saturating_add)
    }
}

pub(super) fn end_encounter(g: &mut Game) -> Result<()> {
    let run = current(g)?;
    let ice = run.ice;
    let native_broken = run.subs.iter().any(|s| s.broken && !s.granted);
    let fully_broken = !run.subs.is_empty() && run.subs.iter().all(|s| s.broken);
    let mut sources = Vec::new();
    let encounter = run.active_encounter();
    run.following.retain(|effect| {
        if !fully_broken && effect.index == encounter {
            sources.push(effect.source);
        }
        effect.index != encounter
    });
    let mut observers = Vec::new();
    if let Some(uid) = ice
        && let Some(p) = g.piece(uid).filter(|p| p.rezzed)
    {
        if native_broken && g.matches_trigger(p, Event::NativeRowBrokenAtEnd) {
            sources.push(uid);
            observers.push((uid, Event::NativeRowBrokenAtEnd));
        }
        for event in [Event::EncounterEnded, Event::EncounterNotBroken] {
            if (event != Event::EncounterNotBroken || !fully_broken) && g.matches_trigger(p, event)
            {
                sources.push(uid);
                observers.push((uid, event));
            }
        }
    }
    g.order_triggers(Event::NextEncounterUnbroken, sources, observers)
}
