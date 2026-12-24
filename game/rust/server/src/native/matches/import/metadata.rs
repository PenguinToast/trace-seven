//! Adapt the TypeScript match envelope only after verifying the two indexed
//! owners. Continuations, AI checkpoints and grants have separate readers.
//! Never copy an opaque command, a private hand or a legacy signing token
//! into a menu served by the native engine.
use super::super::{Score, puzzles};
use super::{ManualMatch, Match, Result, SIDES, Side, UNSUPPORTED};
pub(super) use puzzle::Puzzle;
pub(in crate::native::matches) use raid::{restore as restore_heist, retired as retired_heist};
use serde_json::{Value, json};
use tokio_postgres::Transaction;
use trace7_live::manual::{Pair, RegisteredDeck};

pub(super) fn is_room(m: &Match) -> bool {
    m.option("room").is_string()
}

/// An omitted pin has a historical meaning. An invalid pin must never
/// wrap to a different card pool or select the unversioned fallback.
pub(super) fn published_pool(pin: Option<&Value>) -> std::result::Result<Option<u8>, &'static str> {
    pin.map(|v| {
        v.as_u64()
            .and_then(|p| u8::try_from(p).ok())
            .filter(|p| (1..=trace7_live::manual::CURRENT_CARD_POOL).contains(p))
            .ok_or("pool")
    })
    .transpose()
}

pub(super) fn decode(saved: &Value, id: &str, owners: [&str; 2], at: u64) -> Result<Match> {
    let mut row = saved.as_object().ok_or(UNSUPPORTED)?.clone();
    let ai = owners.iter().filter(|&&owner| owner == "AI").count();
    if id.is_empty()
        || owners[0] == owners[1]
        || owners.contains(&"")
        || saved["id"] != id
        || saved["winner"] != Value::Null
        || saved["playbackOnly"] == true
        || !saved["heistResult"].is_null()
        || !saved["rewardProgress"].is_null()
        || !saved["replayLinks"].is_null()
        || saved["heistAbandoned"] == true
        || !saved["lessonScript"].is_null()
        || !saved["lessonSteps"].is_null()
        || !saved["importedDeal"].is_null()
        || published_pool(row.get("cardPoolVersion")).is_err()
    {
        return Err(UNSUPPORTED.into());
    }
    // Early rooms omitted account before guests could play. Only a room
    // has independent account checks for both seats in rooms::import_room.
    let early_room = ai == 0 && saved["room"].as_str().is_some_and(|r| !r.is_empty());
    let mut explicit_sharing = Vec::new();
    for seat in SIDES {
        let role = seat.name();
        let owner = owners[seat as usize];
        let player = &saved["seats"][role];
        if player["owner"] != owner
            || player["deck"]["side"] != role
            || !player["deck"]["identity"].is_string()
            || !player["deck"]["cards"].is_object()
        {
            return Err(UNSUPPORTED.into());
        }
        match player.get("account") {
            Some(Value::Bool(account)) if owner != "AI" || !*account => {}
            None if owner == "AI" || early_room => {
                row.get_mut("seats").ok_or(UNSUPPORTED)?[role]["account"] = early_room.into();
                if early_room {
                    explicit_sharing.push(seat);
                }
            }
            _ => return Err(UNSUPPORTED.into()),
        }
    }
    // Verifying account ownership does not imply consent. The old server
    // only consulted a preference for a seat marked as an account at deal.
    row.remove("legacyExplicitReplay");
    if !explicit_sharing.is_empty() {
        row.insert("legacyExplicitReplay".into(), json!(explicit_sharing));
    }
    let pins = row.remove("printings");
    // A vote references the position before the move. Recover its child
    // later from the authenticated branch, never by adding one to 'to'.
    // Discard the old display caption and approval token.
    if let Some(vote) = row.get_mut("rewind").filter(|value| !value.is_null()) {
        if ai != 0
            || !vote.is_object()
            || !vote["to"].is_number()
            || vote["point"]["rev"] != vote["to"]
        {
            return Err(UNSUPPORTED.into());
        }
        vote["first"] = (-1).into();
        vote["proposal"] = super::super::random::<18>()?.into();
    }
    // Never persist private bot memory or script cursors in the envelope.
    // The verified ancestry supplies them to their typed readers instead.
    for key in [
        "puzzlePlan",
        "nextAction",
        "pendingTiming",
        "memory",
        "scorecards",
        "scorecard",
        "rewards",
        "rewardCandidates",
        "hedgeTurns",
        "responseTurns",
        "diveSteals",
        "recordingEpoch",
    ] {
        row.remove(key);
    }
    // The earliest saves had no scoreboard. Derive one from the verified
    // head and never invent an activity time or extend the lifetime.
    row.entry("score").or_insert_with(|| json!({}));
    let mut m: Match = serde_json::from_value(Value::Object(row)).map_err(|_| UNSUPPORTED)?;
    if !m.active(at)
        || m.recording_retired(at)
        || m.seed.is_empty()
        || m.head < 0
        || m.branch < 0
        || m.revision < m.head
        || m.revision == i32::MAX
        || m.granted_view.is_some()
        || m.replay_revealed
        || !m.votes.is_empty()
        || !m.shares.is_empty()
        || m.win_condition.is_some()
    {
        return Err(UNSUPPORTED.into());
    }
    if is_room(&m) {
        if ai != 0
            || saved["room"] == ""
            || m.guest_expires_at.is_some()
            || !SIDES.iter().all(|&s| m.seats[s].account)
            || m.deck(Side::Corp).format != m.deck(Side::Runner).format
            || [
                "level",
                "lesson",
                "chapter",
                "setup",
                "mission",
                "puzzle",
                "heist",
                "heistSeed",
                "campaign",
                "runId",
            ]
            .iter()
            .any(|k| !m.option(k).is_null())
        {
            return Err(UNSUPPORTED.into());
        }
    } else {
        let Some(human) = SIDES.into_iter().find(|&s| m.owner(s) != "AI") else {
            return Err(UNSUPPORTED.into());
        };
        if ai != 1
            || !m.option("room").is_null()
            || !matches!(m.option("level").as_u64(), Some(0..=3))
            || (m.seats[human].account && m.guest_expires_at.is_some())
            || m.is_heist() != m.option("heist").is_object()
            || !m.is_heist() && (!m.option("heist").is_null() || !m.option("heistSeed").is_null())
            || m.is_heist() && (human != Side::Runner || !m.option("puzzle").is_null())
            || (m.is_heist() || !m.option("puzzle").is_null())
                && ["chapter", "lesson", "campaign", "mission"]
                    .iter()
                    .any(|k| !m.option(k).is_null())
        {
            return Err(UNSUPPORTED.into());
        }
        m.resume_solo_level(at);
    }
    if let Some(pins) = pins {
        // The old store merged printing preferences. Split them by frozen
        // ownership so a hidden title cannot appear in the other deck.
        let pins = pins.as_object().ok_or(UNSUPPORTED)?;
        for side in SIDES {
            let deck = m.deck(side);
            let owned: serde_json::Map<_, _> = pins
                .iter()
                .filter(|(id, code)| {
                    (deck.identity.as_ref() == Some(*id)
                        || deck.cards.as_ref().is_some_and(|c| c.contains_key(*id)))
                        && code
                            .as_str()
                            .is_some_and(|s| crate::native::rooms::deck::is_printing(id, s))
                })
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            m.seats[side].style.printings = (!owned.is_empty()).then_some(Value::Object(owned));
        }
    }
    if let Some(movement) = m.settings.remove("opponentMove") {
        // The transfer invalidates old action credentials by bumping the
        // revision. Pausing before the bot plays is still the player's choice.
        if !is_room(&m) && movement["at"] == m.revision && m.option("opponentSteps") == true {
            let from = movement["from"]
                .as_i64()
                .filter(|&r| (0..=i64::from(m.head)).contains(&r))
                .ok_or(UNSUPPORTED)?;
            let mut pause = json!({"from":from, "at":m.revision+1});
            if movement["pending"] == true {
                pause["pending"] = true.into();
            }
            m.settings.insert("opponentMove".into(), pause);
        }
    }
    Ok(m)
}

fn ancestry(m: &mut Match, revisions: &[i32]) -> Result<()> {
    if revisions.first() != Some(&0)
        || revisions.last() != Some(&m.head)
        || revisions.windows(2).any(|w| w[0] >= w[1])
    {
        return Err(UNSUPPORTED.into());
    }
    if !m.option("lesson").is_null() {
        m.import_guide(revisions).map_err(|_| UNSUPPORTED)?;
    }
    if let Some(vote) = &mut m.rewind {
        let first = revisions.binary_search(&vote.to).map_err(|_| UNSUPPORTED)? + 1;
        if vote.count != revisions.len() - first {
            return Err(UNSUPPORTED.into());
        }
        vote.first = *revisions.get(first).ok_or(UNSUPPORTED)?;
    }
    if m.free_rewind
        .as_ref()
        .is_some_and(|window| !window.anchored(revisions))
    {
        m.free_rewind = None;
    }
    Ok(())
}

pub(super) async fn prepare(tx: &Transaction<'_>, m: &mut Match, revisions: &[i32]) -> Result<()> {
    ancestry(m, revisions)?;
    if !m.option("puzzle").is_null() {
        puzzle::prepare(tx, m).await?;
    }
    Ok(())
}

pub(super) fn open(m: &Match, pool: u8) -> Result<ManualMatch> {
    if !(1..=trace7_live::manual::CURRENT_CARD_POOL).contains(&pool) {
        return Err(UNSUPPORTED.into());
    }
    if m.is_heist() {
        return raid::open(m, pool);
    }
    if !m.option("puzzle").is_null() {
        let mut definition = m.option("puzzleDefinition").clone();
        if puzzles::seed(m).map_err(|_| UNSUPPORTED)? != m.seed {
            return Err(UNSUPPORTED.into());
        }
        let decks = trace7_live::manual::puzzle::decks(&definition).map_err(|_| UNSUPPORTED)?;
        for side in SIDES {
            let seat = m.deck(side);
            let expected = &decks[side.name()];
            if (m.owner(side) == "AI") == (definition["side"] == side.name())
                || seat.format != "puzzle"
                || expected["identity"].as_str() != seat.identity.as_deref()
                || expected["cards"] != json!(seat.cards)
            {
                return Err(UNSUPPORTED.into());
            }
        }
        // A live puzzle uses the registration from the attempted game.
        // The author's solution pool only governs the separate demo.
        definition["solutionPool"] = pool.into();
        return ManualMatch::from_recorded_puzzle(&definition).map_err(|_| UNSUPPORTED.into());
    }
    let restore = |side| {
        let deck = m.deck(side);
        RegisteredDeck::from_recording(
            side,
            &deck.format,
            deck.identity.as_deref().ok_or(UNSUPPORTED)?,
            deck.cards.as_ref().ok_or(UNSUPPORTED)?,
        )
        .map_err(|_| UNSUPPORTED)
    };
    let pair = Pair::new(restore(Side::Corp)?, restore(Side::Runner)?).map_err(|_| UNSUPPORTED)?;
    let game = if is_room(m) {
        ManualMatch::from_room_at(&m.seed, pair, pool)
    } else if m.option("mission").is_string() && m.option("fullGame") == true {
        // Full-game story milestones use the ordinary deal and victory rules.
        ManualMatch::from_pair_at(&m.seed, pair, pool)
    } else {
        ManualMatch::scenario_at(
            &m.seed,
            pair,
            m.option("mission").as_str(),
            m.settings.get("setup"),
            pool,
        )
    };
    game.map_err(|_| UNSUPPORTED.into())
}

pub(super) fn validate_head(m: &mut Match, game: &ManualMatch) -> Result<()> {
    let state = game.trusted_game();
    let scope = state.pool_scope().map_err(|_| UNSUPPORTED)?;
    if state.is_finished()
        || m.is_heist() != state.heist.is_some()
        || m.option("puzzle").is_string() != state.objective.is_some()
        || m.option("cardPoolVersion")
            .as_u64()
            .is_some_and(|v| v != u64::from(state.pool_version))
        || state.formats != SIDES.map(|s| m.deck(s).format.as_str())
        || (is_room(m) && scope.format() != Some(m.deck(Side::Corp).format.as_str()))
        || (m.score.turn != 0
            && (m.score.turn != state.turn
                || m.score.corp != state.corp.points
                || m.score.runner != state.runner.points))
    {
        return Err(UNSUPPORTED.into());
    }
    m.score = Score {
        turn: state.turn,
        corp: state.corp.points,
        runner: state.runner.points,
    };
    m.settings
        .insert("cardPoolVersion".into(), state.pool_version.into());
    m.settings.remove("heist");
    m.settings.remove("setup");
    Ok(())
}

mod puzzle;
mod raid;
#[cfg(test)]
mod tests;

#[cfg(all(test, feature = "replay-audit"))]
pub(super) fn restore_placement(m: &mut Match) -> Result<()> {
    raid::restore_placement(m)
}
