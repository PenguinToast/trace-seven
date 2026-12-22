//! Scenario-only cards from heist/physical.ts. systems.json holds the
//! English name, boon and threat from heist/systems.ts, once per design.
use super::{Card, Kind, Side};
use serde::Deserialize;
use std::{collections::HashSet, sync::LazyLock};

impl super::PrintId {
    /// Heist forms can share a title with another design. Replay messages
    /// also have to distinguish systems whose names have since changed.
    pub fn requires_card_id(self) -> bool {
        static REQUIRED: LazyLock<Vec<bool>> = LazyLock::new(|| {
            let old = ["Capacitor", "Afterimage", "Slipstream", "Salvage"];
            let titles: HashSet<_> = super::all()
                .iter()
                .filter(|c| c.set == "heist")
                .map(|c| c.title.as_str())
                .chain(old)
                .collect();
            super::all()
                .iter()
                .map(|c| titles.contains(c.title.as_str()))
                .collect()
        });
        REQUIRED[self.index()]
    }
}

#[derive(Deserialize)]
struct System<'a> {
    id: &'a str,
    name: &'a str,
    boon: &'a str,
    threat: &'a str,
}

impl System<'_> {
    fn print(&self, form: &str) -> Card {
        let id = format!("heist_{form}_{}", self.id);
        let (kind, text, cost, trash) = match form {
            "agenda" => (
                Kind::Agenda,
                format!(
                    "Steal this agenda and finish the raid to gain its hardware. If scored, it becomes a finale upgrade.\nHardware — {}",
                    self.boon
                ),
                None,
                None,
            ),
            "hardware" => (Kind::Hardware, self.boon.to_owned(), Some(2), None),
            "contract" => (
                Kind::Upgrade,
                format!(
                    "Trash this upgrade and finish the raid to gain its hardware.\nHardware — {}",
                    self.boon
                ),
                Some(1),
                Some(3),
            ),
            "upgrade" => (
                Kind::Upgrade,
                self.threat.to_owned(),
                Some(1),
                Some(if matches!(self.id, "salvage" | "express") {
                    2
                } else {
                    3
                }),
            ),
            _ => unreachable!("fixed system forms"),
        };
        Card {
            code: id.clone(),
            title: self.name.into(),
            text,
            art: format!("/heist-art/{id}.svg"),
            id,
            faces: vec![],
            designer: "Trace Seven".into(),
            artist: "Trace Seven".into(),
            kind,
            side: if kind == Kind::Hardware {
                Side::Runner
            } else {
                Side::Corp
            },
            subtypes: vec!["system".into()],
            set: "heist".into(),
            faction: "neutral".into(),
            collaboration: None,
            formats: vec![],
            cost,
            trash,
            strength: None,
            memory: None,
            link: 0,
            advancement: (kind == Kind::Agenda).then_some(4),
            points: (kind == Kind::Agenda).then_some(1),
            unique: true,
            copies: 1,
            min_size: 0,
            limit: None,
            influence: Some(0),
        }
    }
}

pub(super) fn prints() -> impl Iterator<Item = Card> {
    let data: Vec<System> =
        serde_json::from_slice(include_bytes!("systems.json")).expect("system descriptions");
    data.into_iter()
        .flat_map(|s| ["agenda", "hardware", "upgrade", "contract"].map(|form| s.print(form)))
}
