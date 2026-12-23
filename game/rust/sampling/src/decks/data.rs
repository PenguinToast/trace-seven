//! Static inputs for the training schedules. Keep insertion order even for
//! interchangeable cards because it breaks ties between legal substitutions.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct Template {
    pub key: String,
    pub name: String,
    pub format: String,
    pub identity: String,
    pub cards: Vec<(String, u8)>,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Library {
    pub presets: Vec<Template>,
    pub swiss: Vec<Template>,
}
