//! Result commands first lock the finished match, then its attached room.
//! Only the server supplies the acting seat, saved votes and prior consent.
use super::{
    Json, Result, Room, Seat, Side, Transaction, UNAVAILABLE, Update, admit, database, id, matches,
    now, refresh, solo,
};
use serde_json::{Value, json};
use trace7_command::{Acceptance, Block, Board, Command, Effect, Operation, ResultAction};

fn blocked(reason: Block) -> String {
    match reason {
        Block::Stale => "The board changed. Select the action again.",
        Block::Finished => "The match is over",
        Block::Missing => super::super::receipts::MISSING,
        Block::Unfinished => "Complete the match first",
        Block::Pending => "Resolve the pending rewind first",
        Block::Invalid => "Invalid request",
        Block::Changed => "The offer changed. Check the result again.",
        Block::Duplicate => "You already agreed.",
        Block::Puzzle => "Restart this puzzle on its current board.",
        Block::Sides => "Both players must agree on sides for the rematch.",
        Block::AlreadyShared => "This replay view was already shared.",
        Block::Withdrawn => "That offer is no longer pending.",
    }
    .into()
}

fn decision(saved: &Value, actor: Side, op: &str, p: &Value, reconnect: bool) -> Result<Effect> {
    let op = match op {
        "share" => Operation::Share,
        "rematch" => Operation::Rematch,
        "swapRematch" => Operation::SwapRematch,
        "dismissOffer" => Operation::DismissOffer,
        _ => return Err(blocked(Block::Invalid)),
    };
    let board = Board {
        branch: saved["branch"].as_u64().ok_or(UNAVAILABLE)?,
        revision: saved["revision"].as_u64().ok_or(UNAVAILABLE)?,
        requested_branch: p["branch"].as_u64(),
        requested_revision: p["revision"].as_u64(),
        multiplayer: saved["room"].is_string(),
        finished: saved["winner"].is_string(),
        puzzle: !saved["puzzle"].is_null(),
    };
    let votes = |key: &str| match saved.get(key) {
        None => Ok(Vec::new()),
        Some(v) => serde_json::from_value(v.clone()).map_err(database),
    };
    let result = ResultAction {
        actor,
        reconnect,
        pending: !saved["rewind"].is_null(),
        accept: p.get("accept").map(|v| match v.as_bool() {
            Some(true) => Acceptance::Yes,
            Some(false) => Acceptance::No,
            None => Acceptance::Invalid,
        }),
        grant: p["grant"] == true,
        offer: serde_json::from_value(p["offer"].clone()).ok(),
        by: serde_json::from_value(p["by"].clone()).ok(),
        shares: votes("shares")?,
        votes: votes("votes")?,
        swap: saved["swapSides"] == true,
        granted: serde_json::from_value(saved["grantedView"].clone()).map_err(database)?,
    };
    Command {
        op,
        board,
        approve: None,
        result: Some(result),
    }
    .decide()
    .map_err(blocked)
}

impl Room {
    fn reopen(&mut self, swap: bool) -> Result<()> {
        self.game = None;
        self.last_active_at = now();
        self.messages.clear();
        self.chat_id = Some(id()?);
        if !self.policy.private && !self.policy.public_seats {
            self.policy.spectators = true;
        }
        // On a side swap even a previously public deck must stay with its
        // original player. A constructed room starts with two blank choices.
        for (side, mut seat) in std::mem::take(&mut self.seats) {
            seat.ready = false;
            seat.viewing_consent = None;
            seat.style = Default::default();
            if swap {
                seat.deck = None;
                let other = side.other();
                self.seats.insert(other, seat.at(other, &self.format)?);
            } else {
                self.seats.insert(side, seat);
            }
        }
        Ok(())
    }
}

async fn vote(tx: &Transaction<'_>, saved: &mut Value, accepted: bool, swap: bool) -> Result<()> {
    let table = saved["room"].as_str().ok_or(UNAVAILABLE)?;
    let row = tx
        .query_opt(
            "SELECT data FROM native_rooms WHERE id=$1 FOR UPDATE",
            &[&table],
        )
        .await
        .map_err(database)?
        .ok_or(UNAVAILABLE)?;
    let Json(mut room): Json<Room> = row.try_get(0).map_err(database)?;
    if room.game.as_deref() != saved["id"].as_str()
        || [Side::Corp, Side::Runner].iter().any(|s| {
            room.seats
                .get(s)
                .is_none_or(|seat| saved["seats"][s.name()]["owner"] != seat.owner)
        })
    {
        return Err("Return to the lobby for the current match".into());
    }
    if !accepted {
        return Ok(());
    }
    for seat in room.seats.values() {
        admit(tx, &seat.owner, false).await?;
    }
    refresh(tx, std::slice::from_mut(&mut room)).await?;
    room.reopen(swap)?;
    tx.execute(
        "UPDATE native_rooms SET data=$2 WHERE id=$1",
        &[&table, &Json(&room)],
    )
    .await
    .map_err(database)?;
    saved["spectators"] = false.into();
    let data = saved.as_object_mut().ok_or(UNAVAILABLE)?;
    for key in ["watchKey", "fullKey", "publicFullInfo"] {
        data.remove(key);
    }
    Ok(())
}

pub(super) async fn respond(
    tx: &Transaction<'_>,
    mut player: Seat,
    op: &str,
    p: &Value,
    recovering: bool,
) -> Result<Update> {
    let key = p["match"]
        .as_str()
        .filter(|s| s.len() <= 80)
        .ok_or(UNAVAILABLE)?;
    let row = tx
        .query_opt(
            "SELECT data FROM native_matches WHERE id=$1 AND owners @> ARRAY[$2::text]
          AND coalesce((data->>'guestExpiresAt')::bigint > $3,true)
          AND coalesce((data->>'openExpiresAt')::bigint > $3,true)
          AND coalesce((data->>'replayExpiresAt')::bigint > $3,true) FOR UPDATE",
            &[&key, &player.owner, &now()],
        )
        .await
        .map_err(database)?
        .ok_or(UNAVAILABLE)?;
    let mut saved: Value = row.try_get(0).map_err(database)?;
    if saved["id"] != key
        || player.owner == "AI"
        || saved["replayExpired"] == true
        || !player.account && !saved["room"].is_null()
    {
        return Err(UNAVAILABLE.into());
    }
    let side = [Side::Corp, Side::Runner]
        .into_iter()
        .find(|s| saved["seats"][s.name()]["owner"] == player.owner)
        .ok_or(UNAVAILABLE)?;
    match decision(&saved, side, op, p, recovering)? {
        Effect::Solo => {
            let us = &saved["seats"][side.name()];
            let other = &saved["seats"][side.other().name()];
            if other["owner"] != "AI" || !saved["room"].is_null() {
                return Err(UNAVAILABLE.into());
            }
            if !player.account {
                player.name = us["name"].as_str().ok_or(UNAVAILABLE)?.to_owned();
            }
            let mut request =
                json!({"side":side,"deck":us["deck"],"enemy":other["deck"],"level":saved["level"]});
            for field in ["cardBack", "cardAnimations", "printings", "opponentSteps"] {
                let fallback = if field == "opponentSteps" {
                    None
                } else {
                    us.get(field)
                };
                if let Some(v) = p.get(field).or(fallback) {
                    request[field] = v.clone();
                }
            }
            return solo(tx, player, &request).await;
        }
        Effect::Share { shares, granted } => {
            saved["shares"] = json!(shares);
            if let Some(side) = granted {
                saved["grantedView"] = json!(side);
            } else {
                saved
                    .as_object_mut()
                    .ok_or(UNAVAILABLE)?
                    .remove("grantedView");
            }
        }
        Effect::Rematch { votes, swap } => {
            vote(tx, &mut saved, votes.len() == 2, swap).await?;
            saved["votes"] = json!(votes);
            saved["swapSides"] = swap.into();
        }
        Effect::DismissRematch => {
            saved["votes"] = json!([]);
            saved
                .as_object_mut()
                .ok_or(UNAVAILABLE)?
                .remove("swapSides");
        }
        Effect::Decide { .. } => return Err(blocked(Block::Invalid)),
    }
    // Preserve the match timestamp and all unrelated options. A vote has
    // neither advanced the decision revision nor extended retention.
    tx.execute(
        "UPDATE native_matches SET data=$2 WHERE id=$1",
        &[&key, &saved],
    )
    .await
    .map_err(database)?;
    matches::refreshed(tx, key, &player.owner).await
}

#[test]
fn swapped_rematch_drops_private_decks_and_consent_after_agreement() {
    let saved = json!({"room":"table","winner":"runner","branch":3,"revision":7,"votes":["corp"],"swapSides":true});
    assert!(
        decision(
            &saved,
            Side::Runner,
            "swapRematch",
            &json!({"branch":3,"revision":6,"accept":true}),
            false
        )
        .is_err()
    );
    let vote = json!({"branch":3,"revision":7,"accept":true});
    assert!(decision(&saved, Side::Runner, "rematch", &vote, false).is_err());
    assert!(decision(&saved, Side::Runner, "swapRematch", &vote, false).is_ok());
    let mut room = Room::open(
        Seat {
            owner: "host".into(),
            name: "One".into(),
            ..Default::default()
        },
        &json!({"side":"corp","format":"standard","private":true,"spectators":"off"}),
    )
    .unwrap();
    room.seats.insert(
        Side::Runner,
        Seat {
            owner: "guest".into(),
            ..Default::default()
        },
    );
    for seat in room.seats.values_mut() {
        seat.deck = Some(json!({"identity":"secret"}));
        seat.ready = true;
        seat.viewing_consent = Some("granted".into());
        seat.style.card_back = Some("custom".into());
    }
    room.reopen(true).unwrap();
    assert_eq!(room.seats[&Side::Runner].owner, "host");
    assert_eq!(room.seats[&Side::Corp].owner, "guest");
    for seat in room.seats.values() {
        assert!(
            seat.deck.is_none()
                && seat.viewing_consent.is_none()
                && !seat.ready
                && seat.style.card_back.is_none()
        );
    }
}
