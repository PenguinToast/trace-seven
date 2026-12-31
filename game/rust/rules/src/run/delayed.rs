//! The firing earns the printed consequence. The run decides whether it
//! becomes due, including across redirects, nested encounters and saves.
use super::{CorpInstruction, Effect, Event, Game, Result, Run, Uid, current};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Firing {
    source: Uid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    effect: Option<Effect>,
}

impl Firing {
    fn capture(g: &Game, source: Uid, event: Event) -> Result<Self> {
        let print = g.instruction_print(source).ok_or("Missing firing ice")?;
        let mut effects = trace7_cards::effects(print, event);
        let effect = effects.next().ok_or("Missing delayed instruction")?;
        if effects.next().is_some() {
            return Err("Ambiguous delayed instruction");
        }
        Ok(Self {
            source,
            effect: Some(effect),
        })
    }

    fn due(self, event: Event) -> CorpInstruction {
        match self.effect {
            Some(effect) => CorpInstruction::bound(self.source, event, effect),
            // Older checkpoints only identified the physical ice.
            None => CorpInstruction::new(self.source, event),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(try_from = "SavedSuccesses", into = "SavedSuccesses")]
pub(super) struct Successes(Vec<Firing>);

impl Successes {
    pub(super) fn append(&mut self, other: &mut Self) {
        self.0.append(&mut other.0);
    }

    pub(super) fn take(&mut self) -> impl Iterator<Item = CorpInstruction> {
        std::mem::take(&mut self.0)
            .into_iter()
            .map(|f| f.due(Event::DelayedSuccess))
    }
}

pub(super) fn at_success(g: &mut Game, source: Uid) -> Result<()> {
    let firing = Firing::capture(g, source, Event::DelayedSuccess)?;
    current(g)?.run_effects_mut().on_success.0.push(firing);
    Ok(())
}

// Keep the original sequence of physical IDs readable during a rolling
// update. Only the wire format splits a firing into its two fields.
#[derive(Serialize, Deserialize)]
struct SavedSuccesses {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    on_success: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    success_effects: Vec<Option<Effect>>,
}

impl From<Successes> for SavedSuccesses {
    fn from(pending: Successes) -> Self {
        let (on_success, success_effects) =
            pending.0.into_iter().map(|f| (f.source, f.effect)).unzip();
        Self {
            on_success,
            success_effects,
        }
    }
}

impl TryFrom<SavedSuccesses> for Successes {
    type Error = &'static str;
    fn try_from(saved: SavedSuccesses) -> Result<Self> {
        let mut effects = saved.success_effects;
        if effects.is_empty() {
            effects.resize(saved.on_success.len(), None);
        } else if effects.len() != saved.on_success.len() {
            return Err("Invalid delayed instruction count");
        }
        Ok(Self(
            saved
                .on_success
                .into_iter()
                .zip(effects)
                .map(|(source, effect)| Firing { source, effect })
                .collect(),
        ))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Encounter {
    #[serde(flatten)]
    firing: Firing,
    pub(super) index: u16,
    strength: i16,
}

pub(super) fn mark_next(g: &mut Game, source: Uid, strength: i16) -> Result<()> {
    let firing = Firing::capture(g, source, Event::NextEncounterUnbroken)?;
    let run = current(g)?.run_effects_mut();
    run.following.push(Encounter {
        firing,
        index: run.encounters.checked_add(1).ok_or("Too many encounters")?,
        strength,
    });
    Ok(())
}

impl Run {
    pub(super) fn pending_strength(&self) -> i16 {
        self.run_effects()
            .following
            .iter()
            .filter(|effect| effect.index == self.effect_ordinal())
            .map(|effect| effect.strength)
            .fold(0, i16::saturating_add)
    }
}

pub(super) fn end_encounter(g: &mut Game) -> Result<()> {
    let run = current(g)?;
    let ice = run.ice;
    let native_broken = run.subs.iter().any(|s| s.broken && !s.granted);
    let fully_broken = run.fully_broken();
    let mut pending = Vec::new();
    let encounter = run.effect_ordinal();
    run.run_effects_mut().following.retain(|effect| {
        if !fully_broken && effect.index == encounter {
            pending.push(effect.firing.clone().due(Event::NextEncounterUnbroken));
        }
        effect.index != encounter
    });
    if let Some(uid) = ice
        && let Some(p) = g.piece(uid).filter(|p| p.rezzed)
    {
        if native_broken && g.matches_trigger(p, Event::NativeRowBrokenAtEnd) {
            pending.push(CorpInstruction::new(uid, Event::NativeRowBrokenAtEnd));
        }
        for event in [Event::EncounterEnded, Event::EncounterNotBroken] {
            if (event != Event::EncounterNotBroken || !fully_broken) && g.matches_trigger(p, event)
            {
                pending.push(CorpInstruction::new(uid, event));
            }
        }
    }
    g.queue_instructions(Event::NextEncounterUnbroken, None, pending);
    Ok(())
}
