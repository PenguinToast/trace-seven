//! Named saves combine run history with active allowances. Suspended
//! encounters have always stored only their own allowances.
use super::{
    EncounterState, Run,
    breakers::{Allowances, History},
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Raw history is private to the storage boundary. The live encounter
/// owns its allowances, while all windows borrowing an attack share its
/// history. Never move that history when suspending an encounter.
#[derive(Clone, Debug, Default)]
pub(crate) struct ActiveEncounter {
    pub(super) current: EncounterState,
    history: History,
}

impl Run {
    pub(crate) fn break_history(&self) -> &History {
        &self.run_effects().active.history
    }

    pub(crate) fn break_history_mut(&mut self) -> &mut History {
        &mut self.run_effects_mut().active.history
    }

    pub(super) fn forget_breaker(&mut self, uid: crate::Uid) {
        self.active.history.forget_installation(uid);
    }

    pub(super) fn take_saved_history(&mut self) -> History {
        std::mem::take(&mut self.active.history)
    }

    pub(super) fn saved_history(&self) -> &History {
        &self.active.history
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Breaks<H, A> {
    #[serde(flatten)]
    history: H,
    #[serde(flatten)]
    allowances: A,
}

impl Serialize for ActiveEncounter {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Active<'a> {
            #[serde(flatten)]
            current: &'a EncounterState,
            #[serde(skip_serializing_if = "Option::is_none")]
            breaks: Option<Breaks<&'a History, &'a Allowances>>,
        }

        let allowances = &self.current.allowances;
        let history = &self.history;
        let breaks =
            (!crate::is_default(history) || !crate::is_default(allowances)).then_some(Breaks {
                history,
                allowances,
            });
        Active {
            current: &self.current,
            breaks,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ActiveEncounter {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Saved {
            #[serde(flatten)]
            current: EncounterState,
            #[serde(default)]
            breaks: Breaks<History, Allowances>,
        }

        let Saved {
            mut current,
            breaks,
        } = Saved::deserialize(deserializer)?;
        current.allowances = breaks.allowances;
        Ok(Self {
            current,
            history: breaks.history,
        })
    }
}
