//! The acting seat may know a title, a trackable copy, or only the
//! position occupied by a facedown card when the choice was made.
use super::{CardRef, Faces};
use serde::Serialize;
use serde_json::{Value, json};
use trace7_live::manual::{PrintId, view};

#[derive(Clone, Serialize)]
#[serde(untagged)]
pub(in super::super) enum Reference {
    Card(CardRef),
    Position {
        server: String,
        zone: &'static str,
        position: usize,
    },
    Hidden {
        hidden: bool,
    },
}

impl Reference {
    pub(super) fn print(id: PrintId) -> Self {
        Self::Card(CardRef {
            id,
            uid: None,
            face: None,
        })
    }

    pub(super) fn at(faces: &Faces<'_>, board: &Value, key: &Value, print: &Value) -> Option<Self> {
        if let Some(card) = faces.reference(key, print) {
            return Some(Self::Card(card));
        }
        let uid = key.as_str()?;
        for site in board["servers"].as_array()? {
            for zone in ["root", "ice"] {
                if let Some(i) = site[zone]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .position(|p| p["uid"] == uid)
                {
                    return Some(Self::Position {
                        server: site["id"].as_str()?.to_owned(),
                        zone,
                        position: i + 1,
                    });
                }
            }
        }
        None
    }

    pub(super) fn title(&self) -> Value {
        match self {
            Self::Card(card) => view::printed_title(card.id),
            Self::Position {
                server,
                zone,
                position,
            } => json!({
                "key":"@join","args":{"0":view::server_message(server),
                  "1":{"key":if *zone=="ice" {"ice {0}"}else{"root {0}"},"args":{"0":position}},
                  "separator":" · "}
            }),
            Self::Hidden { .. } => json!({"key":"Facedown card"}),
        }
    }
}
