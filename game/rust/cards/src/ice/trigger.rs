//! Public terms of subroutines gained on encounter or fired on rez.
//! The encounter snapshots its quantity only when the instruction resolves.
use super::{Row, Subroutine};
use crate::behavior::Immediate;
use crate::behavior::{Actions, Count, Result};
use crate::{Definition, Effect, Event, Trigger, TriggerCallback};

#[derive(Clone, Copy, Debug)]
pub enum EncounterRows {
    PerGripCard,
    PerTag { threat: i16 },
}

impl EncounterRows {
    pub(crate) const fn trigger(self) -> Trigger {
        Trigger::bound(
            Event::Encountered,
            TriggerCallback::Ice(Instruction::Grant(self)),
        )
    }

    pub fn active(self, threat: i16) -> bool {
        match self {
            Self::PerGripCard => true,
            Self::PerTag { threat: minimum } => threat >= minimum,
        }
    }

    /// A projection can supply just the quantity it is forecasting.
    pub fn count(self, grip: Option<usize>, tags: Option<u16>) -> Option<usize> {
        match self {
            Self::PerGripCard => grip,
            Self::PerTag { .. } => tags.map(usize::from),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Instruction {
    Grant(EncounterRows),
    FireUnless {
        subtype: &'static str,
        steps: &'static [Effect],
    },
}

impl Instruction {
    pub(crate) const fn fire_on_rez_unless(
        subtype: &'static str,
        steps: &'static [Effect],
    ) -> Trigger {
        Trigger::bound(
            Event::Rezzed,
            TriggerCallback::Ice(Self::FireUnless { subtype, steps }),
        )
    }

    fn fires(self, installed: impl FnOnce(&'static str) -> bool) -> Option<&'static [Effect]> {
        let Self::FireUnless { subtype, steps } = self else {
            return None;
        };
        (!installed(subtype)).then_some(steps)
    }

    pub fn apply(self, game: &mut dyn Actions) -> Result {
        match self {
            Self::Grant(rows) => {
                let stats = game.context().stats;
                let count = rows
                    .count(Some(stats.grip), Some(stats.effective_tags))
                    .ok_or("Missing encounter facts")?;
                game.grant_self_rows(count)
            }
            Self::FireUnless { .. } => {
                if let Some(steps) =
                    self.fires(|s| game.count(Count::InstalledRunnerSubtype(s)) > 0)
                {
                    game.queue(steps)?;
                }
                Ok(())
            }
        }
    }
}

impl Definition {
    fn ice_instruction(&self, event: Event) -> Option<Instruction> {
        match self.binding(event) {
            Some(TriggerCallback::Ice(rule)) => Some(rule),
            _ => None,
        }
    }

    pub fn encounter_grant(&self) -> Option<(EncounterRows, Row)> {
        let Instruction::Grant(count) = self.ice_instruction(Event::Encountered)? else {
            return None;
        };
        Some((count, self.granted?))
    }

    /// A bypass cannot skip an unconditional stop that fires on rez.
    pub fn stops_on_rez(&self, installed: impl FnOnce(&'static str) -> bool) -> bool {
        let Some(steps) = self
            .ice_instruction(Event::Rezzed)
            .and_then(|i| i.fires(installed))
        else {
            return false;
        };
        steps.iter().any(|step| match *step {
            Effect::FirePrinted(i) => matches!(
                self.ice.and_then(|ice| ice.subs.get(usize::from(i))),
                Some(Subroutine::EndRun)
            ),
            _ => false,
        })
    }
}

impl Trigger {
    /// After breaking any number of rows in an encounter, spend
    /// one virus counter from this copy or lose the breaker.
    pub(crate) const fn retain_for_virus() -> Self {
        use crate::ability::Text::{Key, Source};
        use crate::behavior::{Branch, Choice, Decision, Prompt};
        use trace7_catalog::Side;

        Self::bound(
            Event::EncounterEndedAfterBreak,
            TriggerCallback::RetainForVirus(|p| {
                if p.viruses == 0 {
                    return Decision::Apply(|g| g.trash_source());
                }
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Source,
                    yes: Branch::immediate(
                        crate::behavior::BranchChoice::Mode {
                            id: "virus",
                            label: Key("Spend virus counter"),
                            terms: None,
                        },
                        Immediate::ChangeVirus(-1),
                    ),
                    no: Branch::immediate(
                        crate::behavior::BranchChoice::Mode {
                            id: "trash",
                            label: Source("Trash {0}"),
                            terms: None,
                        },
                        Immediate::TrashSelf,
                    ),
                })
            }),
        )
    }
}

impl Definition {
    pub fn retains_for_virus(&self) -> bool {
        matches!(
            self.binding(Event::EncounterEndedAfterBreak),
            Some(TriggerCallback::RetainForVirus(_))
        )
    }
}
