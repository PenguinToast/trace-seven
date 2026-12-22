//! Validate the whole shortcut against one signed menu. Each subsequent
//! choice must still be legal after all intervening triggers. PostgreSQL
//! commits the resulting decision once, with no intermediate publication.
use super::{INVALID, ManualMatch, Match, Result, Side, board};
use serde_json::Value;
use trace7_command::board_move::{self, Discard};
use trace7_live::manual::{Action, Phase};

pub(super) struct Request<'a> {
    pub key: &'a str,
    plan: Plan,
}

enum Plan {
    Single,
    Discards(Vec<String>),
    Review(Option<String>),
    Install(Vec<String>),
    Break { ice: String, subs: Vec<usize> },
    Target(Target),
    Funding(Vec<(String, i16)>),
}

enum Target {
    Run(String),
    Host(String),
}

impl Target {
    fn validate(&self, offer: &Value) -> Result<()> {
        let (field, target) = match self {
            Self::Run(server) => ("runTargets", server),
            Self::Host(ice) => ("iceHosts", ice),
        };
        if !offer["card"].is_string()
            || !offer[field]
                .as_array()
                .is_some_and(|targets| targets.iter().any(|id| id.as_str() == Some(target)))
        {
            return Err(INVALID.into());
        }
        Ok(())
    }

    // As in boardMoves.ts, an intervening question cancels the follow-up.
    // Never apply a target to the next unrelated install or run.
    fn follow(&self, game: &ManualMatch, card: &Value) -> Option<usize> {
        let view = game.acting_view(Side::Runner)?;
        if !view["run"].is_null() || view["focus"]["uid"] != *card {
            return None;
        }
        let mut matches =
            view["actions"]
                .as_array()?
                .iter()
                .enumerate()
                .filter(|(_, a)| match self {
                    Self::Run(server) => {
                        view["runSource"]["uid"] == *card
                            && a["pickPurpose"] == "run"
                            && a["mode"].as_str() == Some(server)
                            && a["secondary"] != true
                    }
                    Self::Host(ice) => {
                        a["pickPurpose"] == "hostOnIce" && a["card"].as_str() == Some(ice)
                    }
                });
        let (index, _) = matches.next()?;
        matches.next().is_none().then_some(index)
    }
}

impl Plan {
    fn funding(entries: &Value) -> Result<Self> {
        let entries = entries.as_array().ok_or(INVALID)?;
        let mut parts = Vec::with_capacity(entries.len());
        let mut seen = std::collections::HashSet::new();
        for entry in entries {
            let source = entry["source"].as_str().ok_or(INVALID)?;
            if !seen.insert(source) {
                return Err(INVALID.into());
            }
            let amount = entry["amount"]
                .as_u64()
                .and_then(|n| i16::try_from(n).ok())
                .ok_or(INVALID)?;
            parts.push((source.to_owned(), amount));
        }
        if parts.len() < 2 {
            return Err(INVALID.into());
        }
        Ok(Self::Funding(parts))
    }
}

impl<'a> Request<'a> {
    pub fn parse(side: Side, frame: &'a Value) -> Result<Self> {
        // selection() validates the prefix/field pairing, including
        // exclusivity. An unsupported shortcut must never lose its qualifier.
        let key = board_move::selection(side == Side::Runner, frame).ok_or(INVALID)?;
        let wire = frame["key"].as_str().ok_or(INVALID)?;
        let ids = |field: &str| -> Result<Vec<String>> {
            frame[field]
                .as_array()
                .ok_or(INVALID)?
                .iter()
                .map(|v| {
                    v.as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| INVALID.to_owned())
                })
                .collect()
        };
        let plan = if wire.starts_with("discard/") {
            Plan::Discards(ids("discards")?)
        } else if wire.starts_with("review-programs/") {
            Plan::Review(frame["reviewPrograms"].as_str().map(str::to_owned))
        } else if wire.starts_with("fund/") {
            Plan::funding(&frame["fundingPlan"])?
        } else if wire.starts_with("break/") {
            let selection = &frame["breakPlan"];
            let ice = selection["ice"].as_str().ok_or(INVALID)?.to_owned();
            let subs = selection["subs"]
                .as_array()
                .ok_or(INVALID)?
                .iter()
                .map(|v| {
                    v.as_u64()
                        .and_then(|n| usize::try_from(n).ok())
                        .ok_or(INVALID)
                })
                .collect::<std::result::Result<Vec<_>, _>>()?;
            Plan::Break { ice, subs }
        } else if wire.starts_with("host/") {
            Plan::Target(Target::Host(
                frame["iceHost"].as_str().ok_or(INVALID)?.to_owned(),
            ))
        } else if wire.starts_with("run/") {
            Plan::Target(Target::Run(
                frame["runServer"].as_str().ok_or(INVALID)?.to_owned(),
            ))
        } else if wire != key {
            return Err(INVALID.into());
        } else if frame.get("trashInstalled").is_some() {
            Plan::Install(ids("trashInstalled")?)
        } else {
            Plan::Single
        };
        // Preferences, concession and lesson controls bypass the signed menu.
        if !matches!(plan, Plan::Single) && !key.contains('.') {
            return Err(INVALID.into());
        }
        Ok(Self { key, plan })
    }

    pub fn resolve(self, m: &Match, game: &ManualMatch, side: Side) -> Result<Choice> {
        let index = board::authorize(m, game, side, self.key)?;
        if let Plan::Target(target) = &self.plan {
            target.validate(&trace7_live::manual::view::action(
                game.trusted_game(),
                &game.menu(side)[index],
            ))?;
            if m.option("lesson").is_string() && m.option("unguided") != true {
                return Ok(index.into());
            }
        }
        Ok(Choice {
            index,
            plan: self.plan,
        })
    }
}

pub(super) struct Choice {
    pub index: usize,
    plan: Plan,
}

impl From<usize> for Choice {
    fn from(index: usize) -> Self {
        Self {
            index,
            plan: Plan::Single,
        }
    }
}

impl Choice {
    pub(super) fn break_subs(&self) -> Option<&[usize]> {
        match &self.plan {
            Plan::Break { subs, .. } => Some(subs),
            _ => None,
        }
    }

    pub(super) fn discards(&self) -> Option<&[String]> {
        match &self.plan {
            Plan::Discards(ids) => Some(ids),
            _ => None,
        }
    }

    pub(super) fn with_discards(index: usize, ids: Vec<String>) -> Self {
        Self {
            index,
            plan: Plan::Discards(ids),
        }
    }

    pub fn apply(self, game: &mut ManualMatch, side: Side, offer: &Value) -> Result<()> {
        let index = self.index;
        let generation = game.revision();
        match self.plan {
            Plan::Single => {}
            Plan::Review(target) => {
                return Ok(game.apply_review(side, generation, index, target.as_deref())?);
            }
            Plan::Install(ids) => return Ok(game.apply_install(side, generation, index, &ids)?),
            Plan::Break { ice, subs } => {
                return Ok(game.apply_break(side, generation, index, &ice, subs)?);
            }
            Plan::Target(target) => {
                target.validate(offer)?;
                game.apply(side, generation, index)?;
                if let Some(next) = target.follow(game, &offer["card"]) {
                    game.apply_automatic(side, game.revision(), next)?;
                }
                return Ok(());
            }
            Plan::Discards(ids) => return Self::discard(game, side, index, offer, ids),
            Plan::Funding(parts) => {
                let Some(Action::Funding(chosen)) = game.menu(side).get(index) else {
                    return Err(INVALID.into());
                };
                let state = game.trusted_game();
                let pending = state.funding.as_ref().ok_or(INVALID)?;
                let decisions = pending.plan(state, *chosen, &parts)?;
                let mut next = game.clone();
                for amount in decisions {
                    let index = next
                        .menu(side)
                        .iter()
                        .position(|a| *a == Action::Funding(amount))
                        .ok_or(INVALID)?;
                    next.apply(side, next.revision(), index)?;
                }
                *game = next;
                return Ok(());
            }
        }
        Ok(game.apply(side, generation, index)?)
    }

    fn discard(
        game: &mut ManualMatch,
        side: Side,
        index: usize,
        offer: &Value,
        ids: Vec<String>,
    ) -> Result<()> {
        let end = offer["kind"] == "end-turn";
        let state = game.trusted_game();

        let eligible: std::collections::HashMap<_, _> = if end {
            state
                .player(side)
                .hand
                .iter()
                .map(|p| (state.handle(p), p.uid))
                .collect()
        } else {
            game.menu(side)
                .iter()
                .filter_map(|a| match a {
                    Action::Discard(uid) => Some((state.uid(*uid), *uid)),
                    _ => None,
                })
                .collect()
        };
        let first = offer["card"].as_str();
        let plan = Discard {
            required: offer["discardCount"]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok()),
            first,
            end,
            eligible: eligible.keys().map(|s| Some(s.as_str())).collect(),
            ids: ids.iter().map(String::as_str).collect(),
        };
        match plan.validate() {
            "ok" => (),
            "count" => return Err("Choose exactly the required number of cards to discard".into()),
            _ => return Err("Invalid discard selection".into()),
        }
        let slots = ids
            .iter()
            .map(|id| eligible.get(id).copied().ok_or(INVALID))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if end {
            game.apply(side, game.revision(), index)?;
        }
        for slot in slots {
            if game.trusted_game().phase != Phase::Discard || game.trusted_game().winner.is_some() {
                break;
            }
            let index = game
                .menu(side)
                .iter()
                .position(|a| *a == Action::Discard(slot))
                .ok_or(INVALID)?;
            game.apply(side, game.revision(), index)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn funding_requires_one_exact_pair_and_cannot_stand_in_for_an_ordinary_move() {
        let key = format!("0.{}", "a".repeat(43));
        let run = json!({"source":"run","amount":0});
        let pool = json!({"source":"pool","amount":5});
        let mut frame = json!({"key":format!("fund/{key}"),"fundingPlan":[pool,run]});
        let request = Request::parse(Side::Runner, &frame).unwrap();
        assert_eq!(request.key, key);
        assert!(matches!(&request.plan, Plan::Funding(parts) if parts.len()==2));
        let mut game = super::super::fixed_game("unrelated", "starter");
        let before = game.view(Side::Corp);
        let choice = Choice {
            index: 0,
            plan: request.plan,
        };
        assert!(choice.apply(&mut game, Side::Corp, &Value::Null).is_err());
        assert_eq!(game.view(Side::Corp), before);
        for invalid in [
            json!([pool]),
            json!([pool, run, run]),
            json!([pool,{"source":"run","amount":-1}]),
            json!([pool,{"source":"run","amount":65536}]),
        ] {
            frame["fundingPlan"] = invalid;
            assert!(Request::parse(Side::Runner, &frame).is_err());
        }
        for key in ["concede", "windows", "funding"] {
            assert!(Request::parse(Side::Corp, &json!({"key":key,"trashInstalled":[]})).is_err());
        }
    }

    #[test]
    fn discard_batch_uses_original_slots_and_rejects_repeat_before_end_turn() {
        let mut game = super::super::fixed_game("discard-batch", "starter");
        let side = Side::Corp;
        for _ in 0..30 {
            let actor = game.trusted_game().side;
            let menu = game.menu(actor);
            if let Some(index) = menu.iter().position(|a| *a == Action::EndTurn) {
                let offer = &game.acting_view(actor).unwrap()["actions"][index];
                let count = offer["discardCount"].as_u64().unwrap() as usize;
                assert!(count > 1);
                let before = game.revision();
                let hand = |game: &ManualMatch| {
                    game.trusted_game()
                        .player(side)
                        .hand
                        .iter()
                        .map(|p| p.uid)
                        .collect::<Vec<_>>()
                };
                let uids = hand(&game);
                assert!(
                    Choice {
                        index,
                        plan: Plan::Discards(vec![game.trusted_game().uid(uids[0]); count])
                    }
                    .apply(&mut game, side, offer)
                    .is_err()
                );
                assert_eq!(game.revision(), before);
                let keep = uids[count..].to_vec();
                Choice {
                    index,
                    plan: Plan::Discards(
                        uids[..count]
                            .iter()
                            .rev()
                            .map(|slot| game.trusted_game().uid(*slot))
                            .collect(),
                    ),
                }
                .apply(&mut game, side, offer)
                .unwrap();
                assert_eq!(hand(&game), keep);
                return;
            }
            let i = menu
                .iter()
                .position(|a| matches!(a, Action::Keep | Action::Continue | Action::Draw))
                .unwrap();
            game.apply(actor, game.revision(), i).unwrap();
        }
        panic!("missing end turn");
    }
}
