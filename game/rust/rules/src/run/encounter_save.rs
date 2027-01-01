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

    pub(super) fn take_legacy_effects(&mut self) -> Option<Box<RunEffects>> {
        self.effects.take()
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
