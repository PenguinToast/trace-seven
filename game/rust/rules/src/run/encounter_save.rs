//! Named saves combine run history with active allowances. Suspended
//! encounters have always stored only their own allowances.
use super::{
    ActiveEncounter, EncounterState,
    breakers::{Allowances, History},
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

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
