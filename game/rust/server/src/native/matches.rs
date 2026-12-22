//! Native seat commands. A command transaction covers the head lock, private
//! decision frames, the public revision and the socket's idempotency receipt.
mod board;
mod bot;
mod hints;
pub(in crate::native) mod import;
mod language;
mod legacy;
mod perspective;
mod plan;
mod playback;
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
const UNAVAILABLE: &str = "Table unavailable";
const STALE: &str = "The board changed. Select the action again.";
const INVALID: &str = "That action is unavailable";
const ARCHIVE: &str = "Unable to read this recording.";
const DAY: u64 = 86_400_000;
type Result<T> = std::result::Result<T, String>;

fn random<const N: usize>() -> Result<String> {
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
        if self.revision >= 100_000 {
            return Err("Match limit reached".into());
        }
        self.revision += 1;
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
        self.win_condition = state.reason.map(str::to_owned);
        self.score = json!({"turn":state.turn,"corp":state.points[0],"runner":state.points[1]});
        self.guest_expires_at = self.guest_expires_at.map(|_| at + 30 * DAY);
        self.open_expires_at = self.winner.is_none().then_some(at + 30 * DAY);
        self.reopen_expires_at = self.winner.map(|_| at + 30 * 60_000);
        if self.winner.is_some() {
            self.settings
                .insert("replayExpiresAt".into(), (at + 90 * DAY).into());
        } else {
            self.settings.remove("replayExpiresAt");
        }
    }
    fn brief(&self, side: Side) -> Value {
        let opponent = &self.seats[side.other().name()];
        let mut result = json!({
            "id":self.id,"room":self.option("room"),"title":self.title,"at":self.at,
            "side":side,"revision":self.revision,"branch":self.branch,
            "identities":{"corp":self.deck(Side::Corp)["identity"],"runner":self.deck(Side::Runner)["identity"]},
            "deckFormats":{"corp":self.deck(Side::Corp)["format"],"runner":self.deck(Side::Runner)["format"]},
            "opponent":{"name":opponent["name"],"account":opponent["account"],"share":self.voted("shares",side.other()),"rematch":self.voted("votes",side.other())},
            "level":self.option("level"),"score":self.score,"winner":self.winner,"winCondition":self.win_condition,
            "guestExpiresAt":self.guest_expires_at,"openExpiresAt":self.open_expires_at,"reopenExpiresAt":self.reopen_expires_at,
            "replayExpiresAt":self.option("replayExpiresAt"),
            "shared":self.option("room").is_null()||self.both("shares"),
            "share":self.voted("shares",side),"rematch":self.voted("votes",side),"rematched":self.both("votes"),
            "swapSides":self.option("swapSides"),"grantedView":self.option("grantedView")
        });
        board::omit_nulls(&mut result);
        result
    }
    fn snapshot(&self, game: &ManualMatch, point: &Point, side: Side) -> Value {
        let mut view = point.views[side as usize].clone();
        point.timing.expose(side, &mut view);
        playback::populate_log(&mut view);
        if self.winner.is_none() && game.trusted_game().side == side {
            view["actions"] = Value::Array(board::menu(self, game, side));
        }
        if self.winner.is_none()
            && let Some(hints) = hints::explain(&view, Some(game.trusted_game()))
        {
            view["unavailable"] = hints;
        }
        let mut result = json!({
            "brief":self.brief(side),"view":view,"decklist":self.deck(side)["cards"],
            "step":self.head,"recordedAt":point.at,"undo":self.rewind.is_none() && self.can_take_back(point,side),
            "lastDecisionBy":point.decision.as_ref().map(|d| d.by), "rewind":self.rewind,
            "lastRewind":self.option("lastRewind"),"livePointers":self.option("livePointers")
        });
        if self.rewind.is_some() && self.option("rewindPrivate")["side"] == side.name() {
            result["rewind"]["point"] = self.option("rewindPrivate").clone();
        }
        if self.option("openDecklists") == true {
            result["opponentDecklist"] = self.deck(side.other())["cards"].clone();
        }
        if self.owner(side.other()) == "AI" {
            result["opponentSteps"] = json!(if self.option("opponentSteps") != true {
                "auto"
            } else if self.bot_turn(game) {
                "paused"
            } else {
                "step"
            });
        }
        spectator::player_settings(self, &mut result);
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
) -> Result<String> {
    let guest = SIDES.iter().any(|side| {
        let player = &seats[side.name()];
        player["owner"] != "AI" && player["account"] != true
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
    let decks = serde_json::to_vec(&SIDES.map(|s| m.deck(s))).map_err(|_| INVALID)?;
    let mut game = ManualMatch::from_decks(&m.seed, &decks)?;
    m.track(&game);
    m.insert(tx).await?;
    let timing = Timing::initial(tx, &m).await?;
    let mut point = m.record(tx, &game, -1, None, None, timing).await?;
    if m.bot_turn(&game) {
        m.automate(tx, &mut game, &mut point, false).await?;
        m.persist(tx).await?;
    }
    Ok(m.id)
}

pub(super) fn handles(op: &str) -> bool {
    matches!(
        op,
        "watch"
            | "history"
            | "openMatches"
            | "matchHistory"
            | "replay"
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
    if matches!(op, "matchHistory" | "openMatches") {
        return store::listing(tx, &identity.owner, op, p).await.map(reply);
    }
    let id = p["match"]
        .as_str()
        .filter(|id| id.len() <= 80)
        .ok_or(UNAVAILABLE)?;
    let read = matches!(op, "watch" | "history" | "replay" | "log");
    let Some(mut m) = Match::find(tx, id, &identity.owner, !read).await? else {
        if read {
            return legacy::read(tx, &identity.owner, op, p).await.map(reply);
        }
        return Err(UNAVAILABLE.into());
    };
    let side = m.seat(&identity.owner)?;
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
        return Ok(reply(m.snapshot(&game, &point, side)));
    }
    let mut value = None;
    // Seat snapshots update the players' games immediately. Other lobby
    // members only see room status and the rounded activity minute.
    let before = (m.winner.is_some(), m.activity() / 60_000);
    match op {
        "move" if p["key"] == "undo" => {
            if m.rewind.is_some() || !m.can_take_back(&point, side) {
                return Err("Undo locked".into());
            }
            let target = point.parent;
            (game, point) = m.position(tx, target).await?;
            m.pending_timing = None;
            m.head = target;
            m.bump()?;
            m.branch += 1;
            m.track(&game);
            m.automate(tx, &mut game, &mut point, false).await?;
        }
        "move" => {
            let request = request.ok_or(INVALID)?;
            let key = request.key;
            if m.rewind.is_some() && key != "concede" {
                return Err("Resolve the pending rewind first".into());
            }
            let choice = if key == "concede" {
                m.rewind = None;
                m.settings.remove("rewindPrivate");
                Input::Concede
            } else if Timing::preference(key) {
                if m.option("room").is_string() && game.trusted_game().side != side {
                    // A waiting seat may tune its stops without invalidating the
                    // active offer. Coalesce the change into the next decision.
                    point.timing.change(tx, &m, side, key).await?;
                    m.pending_timing = Some(point.timing.clone());
                    m.persist(tx).await?;
                    let mut update = reply(m.revision.into());
                    update.notifications.push((
                        identity.owner.clone(),
                        json!({"snapshot":m.snapshot(&game, &point, side)}),
                    ));
                    return Ok(update);
                }
                Input::Preference(key)
            } else {
                Input::Move(request.resolve(&m, &game, side)?)
            };
            point = m.advance(tx, &mut game, &point, side, choice).await?;
            m.automate(tx, &mut game, &mut point, false).await?;
        }
        "rewind" | "answer" => {
            if let Some(target) = m.rewind(tx, op, side, p, &point).await? {
                (game, point) = m.position(tx, target).await?;
                m.pending_timing = None;
                m.head = target;
                m.branch += 1;
                m.track(&game);
                if let Some(last) = m.settings.get_mut("lastRewind") {
                    last["turn"] = m.score["turn"].clone();
                }
                m.automate(tx, &mut game, &mut point, false).await?;
            }
        }
        "opponentNext" | "opponentSteps" if m.owner(side.other()) == "AI" && m.winner.is_none() => {
            if op == "opponentSteps" {
                m.settings.insert(
                    "opponentSteps".into(),
                    p["enabled"].as_bool().ok_or(INVALID)?.into(),
                );
            } else if p["revision"] != m.revision
                || !m.bot_turn(&game)
                || m.option("opponentSteps") != true
            {
                return Err(STALE.into());
            }
            m.automate(tx, &mut game, &mut point, op == "opponentNext")
                .await?;
        }
        "chat" => value = Some(m.chat(identity, Some(side), p)?),
        _ => return Err(INVALID.into()),
    }
    m.persist(tx).await?;
    Ok(m.publish(
        &game,
        &point,
        value.unwrap_or_else(|| json!(m.revision)),
        before.0 != m.winner.is_some()
            || (m.option("room").is_string() && before.1 != m.activity() / 60_000),
    ))
}

pub(super) async fn refreshed(tx: &Transaction<'_>, id: &str, owner: &str) -> Result<Update> {
    let m = Match::load(tx, id, owner, false).await?;
    let (game, point) = m.position(tx, m.head).await?;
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
            puzzle: false,
        };
        Command {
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

/// Recheck both seat and document key before including a native game in a
/// profile. The second return value is for private head-to-head counts only.
pub(super) fn profile_game(data: Value, id: &str, owner: &str) -> Result<(Value, String)> {
    let game: Match = serde_json::from_value(data).map_err(|_| ARCHIVE)?;
    if game.id != id {
        return Err(UNAVAILABLE.into());
    }
    let side = game.seat(owner)?;
    Ok((game.brief(side), game.owner(side.other()).to_owned()))
}
