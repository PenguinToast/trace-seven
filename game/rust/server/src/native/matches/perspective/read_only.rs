//! An audience grant selects the visible facts. Following that perspective
//! does not include the player's controls, preferences or unfinished orders.
use super::{INVALID, Map, Value};
use crate::native::matches::playback;
use trace7_archive::board_fields::{
    BOARD_FIELDS, PLAYER_FIELDS, SERVER_FIELDS, filter_face, filter_run,
};

#[derive(Clone, Copy, PartialEq)]
pub(in crate::native::matches) enum ReadOnly {
    Observer,
    Recording,
}

type Fields = Map<String, Value>;

fn object(value: &mut Value) -> Result<&mut Fields, &'static str> {
    value.as_object_mut().ok_or(INVALID)
}

fn rows(value: Option<&mut Value>) -> Result<&mut [Value], &'static str> {
    match value {
        None => Ok(&mut []),
        Some(Value::Array(items)) => Ok(items),
        _ => Err(INVALID),
    }
}

impl ReadOnly {
    fn allows(self, field: &str) -> bool {
        match field {
            "window" | "promptMessage" | "responding" | "reaction" | "log" => {
                self == Self::Observer
            }
            // Native compact history has a narrower schema than legacy tapes.
            "heist" | "puzzleCount" | "choices" | "priorAccess" | "psiBid" | "traceBid" => {
                self == Self::Observer
            }
            // A watch gets a separate, authorized list in the snapshot.
            "decklist" => self == Self::Recording,
            _ => BOARD_FIELDS.contains(&field),
        }
    }

    pub(in crate::native::matches) fn filter(self, view: &mut Value) -> Result<(), &'static str> {
        let board = object(view)?;
        board.retain(|name, value| !value.is_null() && self.allows(name));
        if self == Self::Observer {
            board.insert("actions".into(), Value::Array(Vec::new()));
            if let Some(reaction) = board.get_mut("reaction") {
                let reaction = object(reaction)?;
                reaction.retain(|key, value| match key.as_str() {
                    "ordering" => value.is_boolean(),
                    "source" | "parent" => value.is_string(),
                    _ => false,
                });
                if reaction.is_empty() {
                    board.remove("reaction");
                }
            }
        }
        for reveal in rows(board.get_mut("archivesRevealed"))? {
            object(reveal)?.retain(|k, _| matches!(k.as_str(), "id" | "uid"));
        }
        if let Some(access) = board.get_mut("accessing") {
            object(access)?.retain(|k, _| matches!(k.as_str(), "id" | "from" | "index" | "total"));
        }
        if let Some(source) = board.get_mut("runSource") {
            trace7_archive::board_fields::filter_run_source(source).map_err(|_| INVALID)?;
        }
        for seat in ["corp", "runner"] {
            let player = object(board.get_mut(seat).ok_or(INVALID)?)?;
            // Playback validates deck order against the requested perspective.
            // An omni watch adds it from the checkpoint only after filtering.
            player.retain(|name, _| {
                PLAYER_FIELDS.contains(&name.as_str())
                    || (self == Self::Recording && name == "deckOrder")
            });
            if let Some(card) = player.get_mut("identity") {
                self.face(card)?;
            }
            for zone in ["hand", "discard", "scored", "other"] {
                self.pile(player.get_mut(zone))?;
            }
        }
        for server in rows(board.get_mut("servers"))? {
            let site = object(server)?;
            site.retain(|name, _| SERVER_FIELDS.contains(&name.as_str()));
            for zone in ["ice", "root"] {
                self.pile(site.get_mut(zone))?;
            }
        }
        self.pile(board.get_mut("rig"))?;
        if let Some(card) = board.get_mut("focus") {
            self.face(card)?;
        }
        if let Some(run) = board.get_mut("run")
            && let Some(ice) = filter_run(run).map_err(|_| INVALID)?
        {
            self.face(ice)?;
        }
        Ok(())
    }

    fn pile(self, cards: Option<&mut Value>) -> Result<(), &'static str> {
        for card in rows(cards)? {
            self.face(card)?;
        }
        Ok(())
    }

    fn face(self, value: &mut Value) -> Result<(), &'static str> {
        filter_face(value).map_err(|_| INVALID)?;
        let face = object(value)?;
        for sub in rows(face.get_mut("subs"))? {
            let row = object(sub)?;
            if self == Self::Recording
                && let Some(Value::String(label)) = row.remove("label")
                && !row.contains_key("labelMessage")
            {
                row.insert("labelMessage".into(), playback::literal(&label));
            }
        }
        self.pile(face.get_mut("hosted"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn read_only_faces_keep_encounter_identity_but_not_selection_or_private_hints() {
        let face = json!({
            "uid":"host", "id":"eli_1_0", "overadvanceBenefit":true, "selected":true,
            "hosted":[{"uid":"child","hostedState":"held","selected":true,"futureControl":1}],
            "subs":[{"rowId":"row","broken":true,"fired":false,"selected":true,
                "labelMessage":{"key":"End the run."}}]
        });
        let mut watch = json!({
            "log":[], "manualFunding":true, "holding":true,
            "corp":{"hand":[],"futureControl":1},"runner":{"rigControl":1},
            "accessing":{"id":"eli_1_0","from":"rd","index":1,"uid":"private"},
            "focus":face, "run":{"temporaryIce":face,"futureControl":1},
            "servers":[{"id":"hq","ice":[face],"futureControl":1}],
            "rig":[face],"reaction":{"queued":[{"uid":"private"}]},
            "promptMessage":{"key":"Choose a card"},"choices":[{"id":"example"}],
        });
        let recording = playback::compact(watch.clone()).unwrap();
        ReadOnly::Observer.filter(&mut watch).unwrap();
        assert!(watch.get("reaction").is_none());
        assert!(watch.get("promptMessage").is_some() && watch.get("choices").is_some());
        assert!(recording.get("promptMessage").is_none() && recording.get("choices").is_none());
        for board in [&watch, &recording] {
            assert_eq!(board["corp"], json!({"hand":[]}));
            assert_eq!(board["runner"], json!({}));
            assert_eq!(
                board["accessing"],
                json!({"id":"eli_1_0","from":"rd","index":1})
            );
            assert!(board["servers"][0].get("futureControl").is_none());
            assert!(board["run"].get("futureControl").is_none());
            for copy in [
                &board["focus"],
                &board["rig"][0],
                &board["run"]["temporaryIce"],
                &board["servers"][0]["ice"][0],
            ] {
                assert_eq!(
                    copy,
                    &json!({
                        "uid":"host","id":"eli_1_0",
                        "hosted":[{"uid":"child","hostedState":"held"}],
                        "subs":[{"rowId":"row","broken":true,"fired":false,
                            "labelMessage":{"key":"End the run."}}]
                    })
                );
            }
        }
    }
}
