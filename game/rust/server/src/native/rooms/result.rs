//! Result commands first lock the finished match, then its attached room.
//! Only the server supplies the acting seat, saved votes and prior consent.
use super::{
    Result, Room, Seat, Side, SoloDeal, Transaction, UNAVAILABLE, Update, admit, campaign,
    database, deck, id, matches, now, refresh,
};
use crate::native::spans::Span;
use matches::{
    Match,
    lifecycle::{Votes, live_side, room_side},
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio_postgres::types::Json;
use trace7_command::{Acceptance, Block, Board, Command, Effect, Operation, ResultAction};

#[cfg(test)]
mod tests;

fn blocked(reason: Block) -> String {
    match reason {
        Block::Stale => matches::STALE,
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

fn decision(saved: &Match, actor: Side, op: &str, p: &Value, reconnect: bool) -> Result<Effect> {
    let board = Board {
        branch: saved.branch.try_into().map_err(|_| UNAVAILABLE)?,
        revision: saved.revision.try_into().map_err(|_| UNAVAILABLE)?,
        requested_branch: p["branch"].as_u64(),
        requested_revision: p["revision"].as_u64(),
        multiplayer: saved.option("room").is_string(),
        finished: saved.winner.is_some(),
        puzzle: !saved.option("puzzle").is_null(),
    };
    decide(
        board,
        actor,
        op,
        p,
        reconnect,
        saved.rewind_pending(),
        Some(saved),
    )
}

fn decide(
    board: Board,
    actor: Side,
    op: &str,
    p: &Value,
    reconnect: bool,
    pending: bool,
    saved: Option<&Match>,
) -> Result<Effect> {
    let op = match op {
        "share" => Operation::Share,
        "rematch" => Operation::Rematch,
        "swapRematch" => Operation::SwapRematch,
        "dismissOffer" => Operation::DismissOffer,
        _ => return Err(blocked(Block::Invalid)),
    };
    let result = ResultAction {
        actor,
        reconnect,
        pending,
        accept: p.get("accept").map(|v| match v.as_bool() {
            Some(true) => Acceptance::Yes,
            Some(false) => Acceptance::No,
            None => Acceptance::Invalid,
        }),
        grant: p["grant"] == true,
        offer: Deserialize::deserialize(&p["offer"]).ok(),
        by: Deserialize::deserialize(&p["by"]).ok(),
        shares: saved.map_or_else(Vec::new, |m| m.shares.list()),
        votes: saved.map_or_else(Vec::new, |m| m.votes.list()),
        swap: saved.is_some_and(|m| m.swap_sides == Some(true)),
        granted: saved
            .and_then(|m| m.granted(live_side(actor)))
            .map(room_side),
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
        self.touch();
        self.messages.clear();
        self.chat_id = Some(id()?);
        if !self.policy.private && !self.policy.public_seats {
            self.policy.spectators = true;
        }
        // On a side swap even a previously public deck must stay with its
        // original player. A constructed room starts with two blank choices.
        for (side, mut seat) in std::mem::take(&mut self.seats) {
            seat.unready();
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

async fn attached(tx: &Transaction<'_>, saved: &Match, changed: &str) -> Result<Room> {
    let table = saved.option("room").as_str().ok_or(UNAVAILABLE)?;
    let room = Room::locked(tx, table).await?;
    if room.game.as_deref() != Some(saved.id.as_str())
        || [Side::Corp, Side::Runner].iter().any(|s| {
            room.seats
                .get(s)
                .is_none_or(|seat| saved.owner(live_side(*s)) != seat.owner)
        })
    {
        return Err(changed.into());
    }
    Ok(room)
}

// Both changes bind consent to the same game and two seat owners. Lock
// match before room so a concurrent side swap cannot affect a new deal.
pub(in crate::native) async fn close_viewing(
    tx: &Transaction<'_>,
    saved: &mut Match,
    scope: Option<&str>,
) -> Result<()> {
    let mut room = attached(tx, saved, "This room has moved on").await?;
    let policy = &mut room.policy;
    match scope {
        Some("all") => {
            if !policy.private && !policy.public_seats {
                return Err("Public games always allow public-card viewing.".into());
            }
            policy.private = true;
            policy.spectators = false;
            policy.public_spectators = false;
            policy.watch_invite = None;
            saved.settings.insert("spectators".into(), false.into());
            saved.settings.remove("publicSpectators");
            saved.settings.remove("watchKey");
        }
        Some("full") if saved.option("fullKey").is_string() => {}
        _ => return Err("Invalid viewing scope".into()),
    }
    policy.full_info = false;
    policy.public_full_info = false;
    saved.settings.remove("fullKey");
    saved.settings.remove("publicFullInfo");
    room.save(tx).await
}

async fn vote(tx: &Transaction<'_>, saved: &mut Match, accepted: bool, swap: bool) -> Result<()> {
    let mut room = attached(tx, saved, "Return to the lobby for the current match").await?;
    if !accepted {
        return Ok(());
    }
    for seat in room.seats.values() {
        admit(tx, &seat.owner, false).await?;
    }
    refresh(tx, std::slice::from_mut(&mut room)).await?;
    room.reopen(swap)?;
    room.save(tx).await?;
    saved.settings.insert("spectators".into(), false.into());
    for key in ["watchKey", "fullKey", "publicFullInfo"] {
        saved.settings.remove(key);
    }
    Ok(())
}

/// Take the setup from the locked match, never from the rematch frame.
/// Selecting a lesson again resets both its guide and its opening sequence.
fn retry(saved: &Value, side: Side, ours: &Value, theirs: &Value) -> Result<SoloDeal> {
    if saved["runId"] == "lessons"
        && (!saved["chapter"].is_number() || saved["campaign"] == "second-shift")
    {
        let mut request = json!({});
        for key in ["chapter", "lesson"] {
            if let Some(value) = saved.get(key) {
                request[key] = value.clone();
            }
        }
        return SoloDeal::lesson(&request, side);
    }

    let mut options = json!({});
    let mut title = None;
    let mut replacement = None;
    if let Some(number) = saved.get("chapter") {
        options["runId"] = "practice".into();
        options["storyFlags"] = saved["storyFlags"].clone();
        for key in ["chapter", "campaign", "mission", "fullGame"] {
            if let Some(value) = saved.get(key) {
                options[key] = value.clone();
            }
        }
        title = Some(saved["title"].as_str().ok_or(UNAVAILABLE)?.into());
        if saved["campaign"] == "second-shift" {
            let c = campaign::chapter(number.as_u64().ok_or(UNAVAILABLE)?, &options["storyFlags"])
                .filter(|c| c.side == side)
                .ok_or(UNAVAILABLE)?;
            if c.full_game {
                options["fullGame"] = true.into();
            }
            // Old six-point openings used Starter. New chapter setups need
            // the current lists. Otherwise preserve the actual registrations.
            if saved["deckFormats"]["corp"] == "starter" {
                replacement = Some((
                    deck::preset(c.deck, side)?,
                    deck::preset(c.enemy, side.other())?,
                ));
            }
        }
    }
    let (deck, enemy) = match replacement {
        Some(lists) => lists,
        None => (
            deck::admit(ours, side, None)?,
            deck::admit(theirs, side.other(), None)?,
        ),
    };
    SoloDeal::registered(side, deck, enemy, title, options)
}

async fn start_retry<D: deck::DeckSlot>(
    tx: &Transaction<'_>,
    mut player: Seat,
    p: &Value,
    saved: &Value,
    us: &Seat<D>,
    deal: SoloDeal,
) -> Result<Update> {
    if !player.account {
        player.name.clone_from(&us.name);
    }
    let mut choices = json!(us.style);
    for key in ["cardBack", "cardAnimations", "printings", "opponentSteps"] {
        if let Some(value) = p.get(key) {
            choices[key] = value.clone();
        }
    }
    deal.start(tx, player, &saved["level"], &choices).await
}

async fn archived_retry(
    tx: &Transaction<'_>,
    player: Seat,
    key: &str,
    p: &Value,
    reconnect: bool,
) -> Result<Update> {
    let previous = matches::solo_registration(tx, &player, key).await?;
    let saved = &previous.brief;
    let board = Board {
        branch: saved["branch"].as_u64().ok_or(UNAVAILABLE)?,
        revision: saved["revision"].as_u64().ok_or(UNAVAILABLE)?,
        requested_branch: p["branch"].as_u64(),
        requested_revision: p["revision"].as_u64(),
        multiplayer: false,
        finished: true,
        puzzle: !saved["puzzle"].is_null(),
    };
    let side = previous.side;
    if decide(board, side, "rematch", p, reconnect, previous.pending, None)? != Effect::Solo {
        return Err(UNAVAILABLE.into());
    }
    let us = &previous.player;
    let ours = us.deck.as_ref().ok_or(UNAVAILABLE)?;
    let deal = retry(saved, side, ours, &previous.enemy)?;
    start_retry(tx, player, p, saved, us, deal).await
}

pub(super) async fn respond(
    tx: &Transaction<'_>,
    player: Seat,
    op: &str,
    p: &Value,
    recovering: bool,
) -> Result<Update> {
    let key = p["match"]
        .as_str()
        .filter(|s| s.len() <= 80)
        .ok_or(UNAVAILABLE)?;
    let Some(row) = Span::LOCK
        .run(tx.query_opt(
            "SELECT data FROM native_matches WHERE id=$1 AND owners @> ARRAY[$2::text]
          AND coalesce((data->>'guestExpiresAt')::bigint > $3,true)
          AND coalesce((data->>'openExpiresAt')::bigint > $3,true) FOR UPDATE",
            &[&key, &player.owner, &now()],
        ))
        .await
        .map_err(database)?
    else {
        return if op == "rematch" {
            archived_retry(tx, player, key, p, recovering).await
        } else {
            Err(UNAVAILABLE.into())
        };
    };
    let Json(mut saved): Json<Match> = row.try_get(0).map_err(database)?;
    let actor = saved.player(&player.owner, player.account)?;
    if saved.id != key {
        return Err(UNAVAILABLE.into());
    }
    #[cfg(feature = "native-metrics")]
    saved.trace_position();
    // Only an authenticated participant may distinguish a retired recording
    // from an unavailable table. Use the same deadline as replay and rewind.
    saved.check_recording()?;
    let side = room_side(actor);
    saved.close_vote(crate::native::now());
    match decision(&saved, side, op, p, recovering)? {
        Effect::Solo => {
            if saved.owner(actor.other()) != "AI" || !saved.option("room").is_null() {
                return Err(UNAVAILABLE.into());
            }
            if saved.option("heistSeed").is_string() || !saved.option("heist").is_null() {
                return Err("Continue from the heist briefing.".into());
            }
            let brief = saved.brief(actor);
            let deal = retry(
                &brief,
                side,
                &json!(saved.deck(actor)),
                &json!(saved.deck(actor.other())),
            )?;
            return start_retry(tx, player, p, &brief, &saved.seats[actor], deal).await;
        }
        Effect::Share { shares, granted } => {
            saved.shares = Votes::try_from(shares)?;
            saved.granted_view = granted.map(live_side);
        }
        Effect::Rematch { votes, swap } => {
            let votes = Votes::try_from(votes)?;
            vote(tx, &mut saved, votes.both(), swap).await?;
            saved.votes = votes;
            saved.swap_sides = Some(swap);
        }
        Effect::DismissRematch => {
            saved.votes = Votes::default();
            saved.swap_sides = None;
        }
        Effect::Decide { .. } => return Err(blocked(Block::Invalid)),
    }
    // Preserve the match timestamp and all unrelated options. A vote has
    // neither advanced the decision revision nor extended retention.
    tx.execute(
        "UPDATE native_matches SET data=$2 WHERE id=$1",
        &[&key, &Json(&saved)],
    )
    .await
    .map_err(database)?;
    saved.refreshed(tx).await
}

#[test]
fn offering_a_mutual_replay_cannot_revive_an_unmatched_private_grant() {
    let saved: Match = serde_json::from_value(json!({
        "id":"match", "seed":"seed", "title":"table", "at":1,
        "room":"table", "winner":"runner", "branch":3, "revision":7, "head":7, "score":{},
        "shares":[], "grantedView":"corp",
        "seats":{"corp":{"name":"C","owner":"host","account":true},
                 "runner":{"name":"R","owner":"guest","account":true}}
    }))
    .unwrap();
    let request = json!({"branch":3,"revision":7,"accept":false});
    assert_eq!(
        decision(&saved, Side::Corp, "share", &request, false).unwrap(),
        Effect::Share {
            shares: vec![Side::Corp],
            granted: None
        }
    );
}

#[test]
fn swapped_rematch_drops_private_decks_and_consent_after_agreement() {
    let saved: Match = serde_json::from_value(json!({
        "id":"match", "seed":"seed", "title":"table", "at":1,
        "room":"table", "winner":"runner", "branch":3, "revision":7, "head":7, "score":{},
        "votes":["corp"], "swapSides":true,
        "seats":{"corp":{"name":"C","owner":"host","account":true},
                 "runner":{"name":"R","owner":"guest","account":true}}
    }))
    .unwrap();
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
