//! Native seat commands. A command transaction covers the head lock, private
//! decision frames, the public revision and the socket's idempotency receipt.
mod board;
mod bot;
mod events;
pub(super) mod heist;
mod hints;
pub(in crate::native) mod import;
mod language;
mod legacy;
pub(in crate::native) mod lessons;
pub(super) mod links;
mod pace;
mod perspective;
mod plan;
mod playback;
mod puzzles;
pub(super) use puzzles::{author_play, check_scripts};
pub(super) mod profile;
mod quota;
mod receipts;
pub(super) mod retention;
pub(super) mod spectator;
mod store;
mod timeline;
mod timing;
mod transcript;

use super::{Identity, Update, now, signing_key};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
pub(super) use store::lobby;
use timeline::{Input, Point};
use timing::Timing;
use tokio_postgres::Transaction;
use trace7_live::manual::{Binding, ManualMatch, Side};

const SIDES: [Side; 2] = [Side::Corp, Side::Runner];

#[cfg(test)]
fn fixed_game(seed: &str, format: &str) -> ManualMatch {
    let lists: Value = serde_json::from_str(include_str!("../../../../data/decks.json")).unwrap();
    let decks = SIDES.map(|side| &lists[format!("{format}-{}", side.name())]);
    ManualMatch::from_decks(seed, &serde_json::to_vec(&decks).unwrap()).unwrap()
}

const UNAVAILABLE: &str = "Table unavailable";
const STALE: &str = "The board changed. Select the action again.";
const INVALID: &str = "That action is unavailable";
const ARCHIVE: &str = "Unable to read this recording.";
const DAY: u64 = 86_400_000;
const REOPEN: u64 = 30 * 60_000;
type Result<T> = std::result::Result<T, String>;

pub(super) fn random<const N: usize>() -> Result<String> {
    let mut buffer = [0; N];
    getrandom::fill(&mut buffer).map_err(|_| "Randomness unavailable")?;
    Ok(URL_SAFE_NO_PAD.encode(buffer))
}
fn reply(value: Value) -> Update {
    Update {
        value,
        ..Update::default()
    }
}

// Puzzle history counts solver turns from the authored opening on turn 5.
// A Corp turn before the Runner's first decision is still turn zero.
fn puzzle_turn(view: &Value, side: &str) -> Result<i64> {
    Ok(view["turn"].as_i64().ok_or(ARCHIVE)? - 5
        + i64::from(side != "runner" || view["active"] != "corp"))
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Match {
    id: String,
    seed: String,
    title: String,
    seats: Value,
    at: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_active_at: Option<u64>,
    revision: i32,
    branch: i32,
    head: i32,
    score: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    winner: Option<Side>,
    #[serde(skip_serializing_if = "Option::is_none")]
    win_condition: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    guest_expires_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    open_expires_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reopen_expires_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rewind: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pending_timing: Option<Timing>,
    #[serde(flatten)]
    settings: Map<String, Value>,
}

// Json<&Match> is a SQL parameter. Do not include the seed, owners or
// hidden card registrations in diagnostics, even on a failed statement.
impl std::fmt::Debug for Match {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Match")
            .field("revision", &self.revision)
            .finish_non_exhaustive()
    }
}

impl Match {
    fn seat(&self, owner: &str) -> Result<Side> {
        SIDES
            .into_iter()
            .find(|s| self.owner(*s) == owner && owner != "AI")
            .ok_or_else(|| UNAVAILABLE.into())
    }
    fn owner(&self, side: Side) -> &str {
        self.seats[side.name()]["owner"]
            .as_str()
            .unwrap_or_default()
    }
    fn deck(&self, side: Side) -> &Value {
        &self.seats[side.name()]["deck"]
    }
    fn option(&self, key: &str) -> &Value {
        self.settings.get(key).unwrap_or(&Value::Null)
    }
    fn binding(&self, step: i32) -> Binding<'_> {
        Binding {
            key: signing_key(),
            id: &self.id,
            seed: &self.seed,
            step: step as u32,
            formats: SIDES.map(|s| self.deck(s)["format"].as_str().unwrap_or_default()),
        }
    }
    fn active(&self, time: u64) -> bool {
        self.guest_expires_at.is_none_or(|t| t > time)
            && self.open_expires_at.is_none_or(|t| t > time)
    }
    fn bump(&mut self) -> Result<()> {
        self.revision = self.revision.checked_add(1).ok_or("Match limit reached")?;
        Ok(())
    }
    fn activity(&self) -> u64 {
        self.last_active_at.unwrap_or(self.at)
    }
    fn track(&mut self, game: &ManualMatch) {
        let state = game.trusted_game();
        let at = now();
        self.last_active_at = Some(at);
        self.winner = state.winner;
        self.win_condition = state.reason.clone();
        self.score =
            json!({"turn":state.turn,"corp":state.corp.points,"runner":state.runner.points});
        self.guest_expires_at = self.guest_expires_at.map(|_| at + 30 * DAY);
        let short = self.option("room").is_null()
            && !self.is_heist()
            && ["puzzle", "lesson", "chapter", "campaign", "runId"]
                .iter()
                .any(|key| !self.option(key).is_null());
        self.open_expires_at = self
            .winner
            .is_none()
            .then_some(at + if short { 7 } else { 30 } * DAY);
        self.reopen_expires_at = self.winner.map(|_| at + REOPEN);
        if let Some(winner) = self.winner {
            self.settings
                .insert("replayExpiresAt".into(), (at + 90 * DAY).into());
            // A solve remains on the owner's record after undo or a loss on
            // a different branch. Only an actual solver win marks a solve.
            if self.option("puzzle").is_string() && self.owner(winner) != "AI" {
                self.settings.insert("solved".into(), true.into());
                self.settings.insert("puzzleSolvedAt".into(), at.into());
            }
        } else {
            self.settings.remove("replayExpiresAt");
        }
    }
    fn brief(&self, side: Side) -> Value {
        let expired = self.replay_expired(now());
        let opponent = &self.seats[side.other().name()];
        let mut result = json!({
            "id":self.id,"room":self.option("room"),"title":self.title,"at":self.at,
            "side":side,"revision":self.revision,"branch":self.branch,
            "identities":{"corp":self.deck(Side::Corp)["identity"],"runner":self.deck(Side::Runner)["identity"]},
            "deckFormats":{"corp":self.deck(Side::Corp)["format"],"runner":self.deck(Side::Runner)["format"]},
            "opponent":{"name":opponent["name"],"account":opponent["account"],"share":!expired && self.voted("shares",side.other()),"rematch":!expired && self.voted("votes",side.other())},
            "level":self.option("level"),"score":self.score,"winner":self.winner,"winCondition":self.win_condition,
            "runId":self.option("runId"),"chapter":self.option("chapter"),"campaign":self.option("campaign"),
            "mission":self.option("mission"),"fullGame":self.option("fullGame"),
            "lesson":self.option("lesson"),"storyFlags":self.option("storyFlags"),
            "puzzle":self.option("puzzle"),"solved":self.option("solved"),
            "puzzleSolvedAt":self.option("puzzleSolvedAt"),
            "guestExpiresAt":self.guest_expires_at,"openExpiresAt":self.open_expires_at,"reopenExpiresAt":self.reopen_expires_at,
            "replayExpired":expired.then_some(true),"totals":self.scorecard(),
            "replayExpiresAt":self.guest_expires_at.filter(|_|self.winner.is_some())
                .or_else(|| self.option("replayExpiresAt").as_u64()),
            "shared":!expired && !self.is_heist() && (self.option("room").is_null()||self.both("shares")),
            "replayRevealed":(!expired).then(||self.option("replayRevealed")),
            "share":!expired && self.voted("shares",side),"rematch":!expired && self.voted("votes",side),"rematched":self.both("votes"),
            "swapSides":self.option("swapSides"),"grantedView":(!expired).then(||self.option("grantedView"))
        });
        board::omit_nulls(&mut result);
        result
    }
    fn allow_turn_pass(&self) -> bool {
        !self.option("puzzle").is_string()
            && (!self.option("lesson").is_string() || self.option("unguided") == true)
    }

    fn snapshot(&self, game: &ManualMatch, point: &Point, side: Side) -> Value {
        let mut view = point.views[side as usize].clone();
        point.timing.expose(side, &mut view);
        if self.winner.is_none() && self.allow_turn_pass() {
            let turns = game.trusted_game().kept_turns(side);
            if !turns.is_empty() {
                view["turnPasses"] = json!(turns);
            }
        }
        playback::populate_log(&mut view);
        if !point.timing.requested() {
            self.expose_clicks(game, side, &mut view);
        }
        self.expose_responses(game, &point.timing, side, &mut view);
        point.timing.expose_preparation(self, game, side, &mut view);
        if self.winner.is_none() && game.trusted_game().side == side {
            let mut offers = board::menu(self, game, side);
            if let Some((i, _)) = point.timing.approach_offer(game) {
                offers[i]["passOnApproach"] = true.into();
            }
            if side == Side::Runner
                && let Some(quote) = plan::archives_quote(self, &offers)
            {
                view["archivesQuote"] = quote.into();
            }
            view["actions"] = Value::Array(offers);
        }
        if self.winner.is_none()
            && let Some(hints) = hints::explain(&view, game.trusted_game())
        {
            view["unavailable"] = hints;
        }
        let puzzle = self.option("puzzle").is_string();
        let through = self.option("puzzleOpeningThrough").as_i64().unwrap_or(0);
        let undo = if puzzle {
            i64::from(self.head) > through && self.reopen_expires_at.is_none_or(|t| t > now())
        } else {
            self.rewind.is_none() && self.can_take_back(point, side)
        };
        let mut result = json!({
            "brief":self.brief(side),"view":view,"decklist":self.deck(side)["cards"],
            "step":self.head,"recordedAt":point.at,"undo":undo,
            "lastDecisionBy":point.decision.as_ref().map(|d| d.by), "rewind":self.rewind,
            "lastRewind":self.option("lastRewind"),"livePointers":self.option("livePointers")
        });
        if side == Side::Runner {
            self.add_heist(&mut result["brief"], game);
        }
        if self.option("spectators") == true {
            let names = super::audience::names(|| super::audience::Table::Game(self.id.clone()));
            if !names.is_empty() {
                result["spectatorNames"] = json!(names);
            }
        }
        if self.rewind.is_some() && self.option("rewindPrivate")["side"] == side.name() {
            result["rewind"]["point"] = self.option("rewindPrivate").clone();
        }
        if self.option("openDecklists") == true {
            result["opponentDecklist"] = self.deck(side.other())["cards"].clone();
        }
        if self.owner(side.other()) == "AI" {
            let opening = if puzzle {
                i64::from(self.head) == through
            } else {
                self.head == 0 || result["view"]["phase"] == "mulligan"
            };
            if opening
                && self.option("runId") != "lessons"
                && self.winner.is_none()
                && game.trusted_game().side == side
            {
                result["opponentPaceOpening"] = true.into();
            }
            result["opponentSteps"] = json!(if self.option("opponentSteps") != true {
                "auto"
            } else if let Some(from) = self.paused_from() {
                result["opponentMoveFrom"] = from.into();
                "paused"
            } else {
                "step"
            });
        }
        if self.winner.is_some() && self.scorecard().is_none() {
            result["brief"]["totalsPending"] = true.into();
        }
        spectator::player_settings(self, &mut result);
        self.instructions(&mut result, point, side);
        self.chat_lines(&mut result, self.owner(side));
        board::omit_nulls(&mut result);
        result
    }
    fn chat_lines(&self, out: &mut Value, owner: &str) {
        if let Some(lines) = self.option("messages").as_array() {
            out["chat"] = lines
                .iter()
                .map(|line| {
                    let mut public = json!({"n":line["n"],"at":line["at"],"text":line["text"],
                        "name":line["name"],"side":line["side"]});
                    if line["owner"] == owner {
                        public["mine"] = true.into();
                    }
                    board::omit_nulls(&mut public);
                    public
                })
                .collect();
        }
    }
    fn chat(&mut self, sender: &Identity, side: Option<Side>, p: &Value) -> Result<Value> {
        if self.option("room").is_null() {
            return Err(UNAVAILABLE.into());
        }
        if self.both("votes") {
            return Err("Table chat closes when you both agree to a rematch.".into());
        }
        let text = super::rooms::chat_text(&p["text"])?;
        let name = match side {
            Some(seat) => self.seats[seat.name()]["name"].as_str(),
            None => sender.user.as_deref(),
        }
        .ok_or(UNAVAILABLE)?;
        let at = now();
        if side.is_some() && self.winner.is_none() {
            self.last_active_at = Some(at);
        }
        let mut msg = json!({"text":text,"name":name,"owner":sender.owner,"side":side,"at":at});
        board::omit_nulls(&mut msg);
        let messages = self
            .settings
            .entry("messages")
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or(ARCHIVE)?;
        if side.is_none() {
            let recent = messages.iter().filter(|m| {
                m["side"].is_null()
                    && m["at"]
                        .as_u64()
                        .is_some_and(|t| t > at.saturating_sub(10_000))
            });
            if recent.clone().count() >= 32
                || recent.filter(|m| m["owner"] == sender.owner).count() >= 6
            {
                return Err("Spectator chat is busy. Try again in a few seconds.".into());
            }
        }
        let n = messages
            .last()
            .and_then(|m| m["n"].as_u64())
            .unwrap_or_default()
            + 1;
        msg["n"] = n.into();
        messages.push(msg);
        if messages.len() > 64 {
            messages.remove(0);
        }
        Ok(n.into())
    }
}

pub(super) async fn create(
    tx: &Transaction<'_>,
    seats: &Value,
    title: &str,
    settings: &Value,
    actor: &str,
) -> Result<String> {
    let (m, _, _) = deal(tx, seats, title, settings, None, Some(actor)).await?;
    Ok(m.id)
}

pub(super) async fn start_solo(
    tx: &Transaction<'_>,
    seats: &Value,
    title: &str,
    settings: &Value,
    raid: Option<heist::Opening>,
) -> Result<Update> {
    let (m, game, point) = deal(tx, seats, title, settings, raid, None).await?;
    Ok(m.publish(&game, &point, json!(m.id), true))
}

async fn deal(
    tx: &Transaction<'_>,
    seats: &Value,
    title: &str,
    settings: &Value,
    raid: Option<heist::Opening>,
    actor: Option<&str>,
) -> Result<(Match, ManualMatch, Point)> {
    let guest = settings["room"].is_null()
        && SIDES.iter().any(|side| {
            let player = &seats[side.name()];
            seats[side.other().name()]["owner"] == "AI" && player["account"] == false
        });
    let mut m = Match {
        id: random::<18>()?,
        seed: random::<32>()?,
        title: title.into(),
        seats: seats.clone(),
        branch: 0,
        revision: 0,
        head: 0,
        at: now(),
        last_active_at: None,
        score: Value::Null,
        winner: None,
        win_condition: None,
        guest_expires_at: guest.then_some(now() + 30 * DAY),
        open_expires_at: None,
        reopen_expires_at: None,
        rewind: None,
        pending_timing: None,
        settings: settings.as_object().ok_or(INVALID)?.clone(),
    };
    m.admit(tx, actor, quota::Admission::New).await?;
    let mut game = if let Some(opening) = raid {
        m.open_heist(opening)?
    } else if m.option("puzzle").is_string() {
        m.seed = puzzles::seed(&m)?;
        puzzles::init(&mut m)?;
        ManualMatch::from_puzzle(m.option("puzzleDefinition"))?
    } else {
        let decks = serde_json::to_vec(&SIDES.map(|s| m.deck(s))).map_err(|_| INVALID)?;
        if !m.option("lesson").is_null() {
            m.open_lesson(&decks)?
        } else if let Some(mission) = m.option("mission").as_str()
            && m.option("fullGame") != true
        {
            ManualMatch::from_mission(&m.seed, &decks, mission, None)?
        } else {
            ManualMatch::from_decks(&m.seed, &decks)?
        }
    };
    let mut timing = Timing::initial(tx, &m).await?;
    timing.configure(&mut game);
    if m.option("puzzle").is_string() {
        timing.settle(&mut game)?;
    }
    m.track(&game);
    m.insert(tx).await?;
    let mut point = m.record(tx, &game, -1, None, None, timing).await?;
    if m.option("lesson").is_string() {
        m.prelude(tx, &mut game, &mut point).await?;
        m.persist(tx).await?;
    }
    Ok((m, game, point))
}

pub(super) fn handles(op: &str) -> bool {
    matches!(
        op,
        "watch"
            | "abandonHeist"
            | "history"
            | "puzzleSolution"
            | "openMatches"
            | "matchHistory"
            | "matchTotals"
            | "chapterAttempt"
            | "replay"
            | "replayLink"
            | "setReplayLink"
            | "linkedReplay"
            | "log"
            | "move"
            | "rewind"
            | "answer"
            | "chat"
            | "opponentNext"
            | "opponentSteps"
    )
}

pub(super) async fn handle(
    tx: &Transaction<'_>,
    identity: &Identity,
    op: &str,
    p: &Value,
) -> Result<Update> {
    if matches!(op, "matchHistory" | "openMatches" | "chapterAttempt") {
        return store::listing(tx, &identity.owner, op, p).await.map(reply);
    }
    if matches!(op, "replayLink" | "setReplayLink" | "linkedReplay") {
        return links::handle(tx, identity, op, p).await;
    }
    let id = p["match"]
        .as_str()
        .filter(|id| id.len() <= 80)
        .ok_or(UNAVAILABLE)?;
    let read = matches!(
        op,
        "watch" | "history" | "replay" | "log" | "puzzleSolution" | "matchTotals"
    );
    if op == "abandonHeist" && heist::abandon_expired(tx, &identity.owner, id, p).await? {
        return Ok(Update {
            refresh_lobby: true,
            ..Update::default()
        });
    }
    let Some(mut m) = Match::find(tx, id, &identity.owner, !read).await? else {
        if matches!(op, "watch" | "history" | "replay" | "log") {
            return legacy::read(tx, &identity.owner, op, p).await.map(reply);
        }
        return Err(UNAVAILABLE.into());
    };
    let side = m.seat(&identity.owner)?;
    if op == "matchTotals" {
        if identity.user.is_none() && m.owner(side.other()) != "AI" {
            return Err(UNAVAILABLE.into());
        }
        if m.winner.is_none() || p["branch"] != m.branch {
            return Err("The replay changed. Open the match again.".into());
        }
        let totals = if let Some(card) = m.scorecard() {
            card.clone()
        } else {
            m.match_totals(tx).await?
        };
        m.check_recording()?;
        return Ok(reply(totals));
    }
    if op == "puzzleSolution" {
        return puzzles::solution(&m, side, p).map(reply);
    }
    if matches!(op, "history" | "replay" | "log") {
        return m.history(tx, side, op, p).await.map(reply);
    }
    if matches!(op, "move" | "rewind" | "answer") {
        m.authorize(op, p)?;
    }
    let request = if op == "move" {
        Some(plan::Request::parse(side, p)?)
    } else {
        None
    };
    let (mut game, mut point) = m.position(tx, m.head).await?;
    if op == "watch" {
        m.check_recording()?;
        return Ok(reply(m.snapshot(&game, &point, side)));
    }
    let mut value = None;
    // Seat snapshots update the players' games immediately. Other lobby
    // members only see room status and the rounded activity minute.
    let before = (m.winner.is_some(), m.activity() / 60_000);
    let progress = m.puzzle_progress();
    match op {
        "move"
            if p["key"] == "free-play"
                && m.option("lesson").is_string()
                && m.option("room").is_null() =>
        {
            if m.option("unguided") == true {
                return Err("This lesson is already in free play.".into());
            }
            m.leave_guide();
        }
        "abandonHeist" => {
            if m.winner.is_none() {
                point = m
                    .advance(tx, &mut game, &point, side, Input::Concede)
                    .await?;
            }
            m.settings.insert("heistAbandoned".into(), true.into());
        }
        "move" if p["key"] == "undo" => {
            let target = if m.option("puzzle").is_string() {
                let to = m.puzzle_undo(tx, side, &point).await?;
                m.rewind(tx, "rewind", side, &json!({"to":to}), &point)
                    .await?
                    .ok_or(INVALID)?
            } else {
                if m.rewind.is_some() || !m.can_take_back(&point, side) {
                    return Err("Undo locked".into());
                }
                m.bump()?;
                point.parent
            };
            (game, point) = m.position(tx, target).await?;
            m.pending_timing = point.timing.after_rewind();
            m.head = target;
            m.settings.remove("nextAction");
            m.rewind_guide(target);
            m.branch += 1;
            m.track(&game);
        }
        "move" => {
            let request = request.ok_or(INVALID)?;
            let key = request.key;
            if m.rewind.is_some() && key != "concede" {
                return Err("Resolve the pending rewind first".into());
            }
            m.cancel_click(side, key)?;
            let choice = if key == "concede" {
                m.rewind = None;
                m.settings.remove("rewindPrivate");
                Input::Concede
            } else if key == "cancel-order" {
                Input::CancelOrder
            } else if key == "respond" || key.starts_with("respond/") {
                request.response(&m, &game, &point.timing, side)?
            } else if key == "next/cancel"
                || key.starts_with("prepare/")
                || Timing::preference(key)
                || key.starts_with("forget-turn/")
            {
                let forget = key.strip_prefix("forget-turn/");
                if key == "next/cancel"
                    || key.starts_with("prepare/")
                    || forget.is_some()
                    || m.option("room").is_string() && game.trusted_game().side != side
                {
                    // Neither cancelling a saved pass nor changing an off-turn
                    // stop invalidates the other seat's live offer.
                    if let Some(owner) = forget {
                        let turn = SIDES
                            .into_iter()
                            .find(|s| s.name() == owner)
                            .ok_or(INVALID)?;
                        point.timing.forget(&mut game, side, turn)?;
                    } else if key.starts_with("prepare/") {
                        point.timing.prepare(&m, &game, side, key)?;
                    } else if key != "next/cancel" {
                        point.timing.change(tx, &m, side, key).await?;
                    }
                    if key != "next/cancel" {
                        m.pending_timing = Some(point.timing.clone());
                    }
                    m.persist(tx).await?;
                    let mut update = reply(m.revision.into());
                    update.private = true;
                    update.notifications.push((
                        identity.owner.clone(),
                        json!({"snapshot":m.snapshot(&game, &point, side)}),
                    ));
                    return Ok(update);
                }
                Input::Preference(key)
            } else {
                if key.starts_with("next/") && point.timing.requested() {
                    return Err(INVALID.into());
                }
                Input::Move(request.start(&mut m, &game, side)?)
            };
            point = m.advance(tx, &mut game, &point, side, choice).await?;
        }
        "rewind" | "answer" => {
            if let Some(target) = m.rewind(tx, op, side, p, &point).await? {
                (game, point) = m.position(tx, target).await?;
                m.pending_timing = point.timing.after_rewind();
                m.head = target;
                m.rewind_guide(target);
                m.branch += 1;
                m.track(&game);
                if let Some(last) = m.settings.get_mut("lastRewind") {
                    last["turn"] = m.score["turn"].clone();
                }
            }
        }
        "opponentNext" | "opponentSteps" if m.owner(side.other()) == "AI" && m.winner.is_none() => {
            value = Some(Value::Null);
            if op == "opponentSteps" {
                m.settings.insert(
                    "opponentSteps".into(),
                    p["enabled"].as_bool().ok_or(INVALID)?.into(),
                );
            } else if p["revision"] != m.revision || !m.bot_turn(&game) || m.paused_from().is_none()
            {
                return Err(STALE.into());
            } else {
                m.settings.remove("opponentMove");
                point = m.play_opponent(tx, &mut game, &point).await?;
            }
        }
        "chat" => value = Some(m.chat(identity, Some(side), p)?),
        _ => return Err(INVALID.into()),
    }
    m.persist(tx).await?;
    m.save_puzzle_progress(tx, progress).await?;
    Ok(m.publish(
        &game,
        &point,
        value.unwrap_or_else(|| json!(m.revision)),
        before.0 != m.winner.is_some()
            || (m.option("room").is_string() && before.1 != m.activity() / 60_000),
    ))
}

/// A timer is only a hint. Validate the seat, pace and revision again under
/// the row lock, then plan and commit exactly one current choice.
pub(super) async fn opponent(
    tx: &Transaction<'_>,
    id: &str,
    owner: &str,
    revision: i32,
) -> Result<Option<Update>> {
    let Some(mut m) = Match::find(tx, id, owner, true).await? else {
        return Ok(None);
    };
    let side = m.seat(owner)?;
    if m.revision != revision
        || m.winner.is_some()
        || m.option("room").is_string()
        || m.owner(side.other()) != "AI"
        || m.paused_from().is_some()
    {
        return Ok(None);
    }
    let (mut game, prior) = m.position(tx, m.head).await?;
    if !m.bot_turn(&game) {
        return Ok(None);
    }
    let progress = m.puzzle_progress();
    let point = m.play_opponent(tx, &mut game, &prior).await?;
    m.persist(tx).await?;
    m.save_puzzle_progress(tx, progress).await?;
    Ok(Some(m.publish(
        &game,
        &point,
        Value::Null,
        m.winner.is_some(),
    )))
}

pub(super) async fn refreshed(tx: &Transaction<'_>, id: &str, owner: &str) -> Result<Update> {
    let m = Match::load(tx, id, owner, false).await?;
    let (game, point) = m.position(tx, m.head).await?;
    m.check_recording()?;
    Ok(m.publish(&game, &point, Value::Null, true))
}

impl Match {
    fn publish(
        &self,
        game: &ManualMatch,
        point: &Point,
        value: Value,
        refresh_lobby: bool,
    ) -> Update {
        let mut update = reply(value);
        update.refresh_lobby = refresh_lobby;
        for seat in SIDES {
            if self.owner(seat) != "AI" {
                update.notifications.push((
                    self.owner(seat).into(),
                    json!({"snapshot":self.snapshot(game,point,seat)}),
                ));
            }
        }
        update
    }
    fn authorize(&self, op: &str, p: &Value) -> Result<()> {
        use trace7_command::{Block, Board, Command, Operation};
        let op = match (op, p["key"].as_str()) {
            ("move", Some("concede")) => Operation::Concede,
            ("move", Some("undo")) => Operation::Undo,
            ("move", _) => Operation::Move,
            ("answer", _) => Operation::Answer,
            ("rewind", _) => Operation::Rewind,
            _ => return Err(INVALID.into()),
        };
        let board = Board {
            branch: self.branch as u64,
            revision: self.revision as u64,
            requested_revision: p["revision"].as_u64(),
            requested_branch: p["branch"].as_u64(),
            multiplayer: !self.option("room").is_null(),
            finished: self.winner.is_some(),
            puzzle: self.option("puzzle").is_string(),
        };
        let effect = Command {
            op,
            board,
            approve: p["agree"].as_bool(),
            result: None,
        }
        .decide()
        .map_err(|block| match block {
            Block::Stale => STALE,
            Block::Finished => "The match is over",
            _ => INVALID,
        })?;
        let trace7_command::Effect::Decide { reserve, .. } = effect else {
            return Err(INVALID.into());
        };
        if let Some(reserve) = reserve {
            quota::recording(self.revision, reserve)?;
        }
        Ok(())
    }
    fn voted(&self, field: &str, side: Side) -> bool {
        self.option(field)
            .as_array()
            .is_some_and(|votes| votes.iter().any(|v| v == side.name()))
    }
    fn both(&self, field: &str) -> bool {
        SIDES.into_iter().all(|s| self.voted(field, s))
    }
}
