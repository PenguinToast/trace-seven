//! Validate the whole shortcut against one signed menu. Each subsequent
//! choice must still be legal after all intervening triggers. PostgreSQL
//! commits the resulting decision once, with no intermediate publication.
use super::{INVALID, ManualMatch, Match, Result, Side, board};
use serde_json::Value;
use trace7_command::board_move::{self, Discard};
use trace7_live::manual::Phase;

pub(super) struct Request<'a> {
    pub key: &'a str,
    discards: Vec<&'a str>,
}
impl<'a> Request<'a> {
    pub fn parse(side: Side, frame: &'a Value) -> Result<Self> {
        let key = board_move::selection(side == Side::Runner, frame).ok_or(INVALID)?;
        let wire = frame["key"].as_str().ok_or(INVALID)?;
        // Never turn a qualified payment, host, or install into an unrelated
        // bare move. Until the engine can quote a plan, use individual offers.
        if (wire != key && !wire.starts_with("discard/")) || frame.get("trashInstalled").is_some() {
            return Err(INVALID.into());
        }
        let discards = match frame["discards"].as_array() {
            None => Vec::new(),
            Some(ids) if !ids.is_empty() => ids
                .iter()
                .map(|s| s.as_str().ok_or(INVALID))
                .collect::<std::result::Result<_, _>>()?,
            _ => return Err(INVALID.into()),
        };
        Ok(Self { key, discards })
    }

    pub fn resolve(&self, m: &Match, game: &ManualMatch, side: Side) -> Result<Choice> {
        let index = board::authorize(m, game, side, self.key)?;
        let slots = self
            .discards
            .iter()
            .map(|id| {
                let prefix = if side == Side::Corp {
                    "corp_hand_"
                } else {
                    "runner_hand_"
                };
                let n = id
                    .strip_prefix(prefix)
                    .and_then(|s| s.parse::<usize>().ok())
                    .ok_or(INVALID)?;
                if n >= game.trusted_game().hand(side).len() || format!("{prefix}{n}") != *id {
                    return Err(INVALID);
                }
                Ok(n)
            })
            .collect::<std::result::Result<_, _>>()?;
        Ok(Choice { index, slots })
    }
}

pub(super) struct Choice {
    pub index: usize,
    slots: Vec<usize>,
}

impl From<usize> for Choice {
    fn from(index: usize) -> Self {
        Self {
            index,
            slots: Vec::new(),
        }
    }
}

impl Choice {
    pub fn apply(self, game: &mut ManualMatch, side: Side, offer: &Value) -> Result<()> {
        if self.slots.is_empty() {
            return Ok(game.apply(side, game.revision(), self.index)?);
        }
        let end = offer["kind"] == "end-turn";
        let name = |i: usize| format!("{}_hand_{i}", side.name());
        let ids = self.slots.iter().copied().map(name).collect::<Vec<_>>();
        let eligible: Vec<String> = if end {
            (0..game.trusted_game().hand(side).len())
                .map(name)
                .collect()
        } else {
            game.menu(side)
                .iter()
                .filter_map(|a| a.hand.map(name))
                .collect()
        };
        let first = offer["card"].as_str().map(board::uid);
        let plan = Discard {
            required: offer["discardCount"]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok()),
            first: first.as_deref(),
            end,
            eligible: eligible.iter().map(|s| Some(s.as_str())).collect(),
            ids: ids.iter().map(String::as_str).collect(),
        };
        match plan.validate() {
            "ok" => (),
            "count" => return Err("Choose exactly the required number of cards to discard".into()),
            _ => return Err("Invalid discard selection".into()),
        }
        if end {
            game.apply(side, game.revision(), self.index)?;
        }
        for slot in self.slots {
            if game.trusted_game().phase != Phase::Discard || game.trusted_game().winner.is_some() {
                break;
            }
            let index = game
                .menu(side)
                .iter()
                .position(|a| a.hand == Some(slot))
                .ok_or(INVALID)?;
            game.apply(side, game.revision(), index)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trace7_live::manual::registered;
    #[test]
    fn discard_batch_uses_original_slots_and_rejects_repeat_before_end_turn() {
        let mut game = ManualMatch::new(
            "discard-batch",
            registered("built").unwrap(),
            registered("conduit").unwrap(),
        )
        .unwrap();
        let side = Side::Corp;
        for _ in 0..30 {
            let actor = game.trusted_game().side;
            let menu = game.menu(actor);
            if let Some(index) = menu.iter().position(|a| a.kind == "end-turn") {
                let offer = &game.acting_view(actor).unwrap()["actions"][index];
                let count = offer["discardCount"].as_u64().unwrap() as usize;
                assert!(count > 1);
                let before = game.revision();
                assert!(
                    Choice {
                        index,
                        slots: vec![0; count]
                    }
                    .apply(&mut game, side, offer)
                    .is_err()
                );
                assert_eq!(game.revision(), before);
                let keep = game.trusted_game().hand(side)[count..].to_vec();
                Choice {
                    index,
                    slots: (0..count).rev().collect(),
                }
                .apply(&mut game, side, offer)
                .unwrap();
                assert_eq!(game.trusted_game().hand(side), keep);
                return;
            }
            let i = menu
                .iter()
                .position(|a| matches!(a.kind, "keep" | "continue" | "draw"))
                .unwrap();
            game.apply(actor, game.revision(), i).unwrap();
        }
        panic!("missing end turn");
    }
}
