//! Native seat commands. A command transaction covers the head lock, private
//! decision frames, the public revision and the socket's idempotency receipt.
mod board;
mod bot;
pub(super) mod delivery;
mod events;
mod grants;
pub(super) use grants::archive_report_allowed;
pub(super) mod heist;
mod hints;
mod language;
pub(super) mod lifecycle;
mod rewards;
mod wire;
use lifecycle::{Deck, FreeRewind, LastRewind, Players, Proposal, Score, Votes};
mod legacy;
pub(super) use legacy::solo_registration;
#[cfg(test)]
pub(super) use legacy::tests::frame as archive_frame;
pub(in crate::native) mod lessons;
pub(super) mod links;
pub(super) mod opponent;
mod perspective;
mod plan;
mod playback;
mod puzzles;
pub(super) use puzzles::{
    author_play, check_scripts, diagnostic_options, printed_puzzle, valid_solver_move,
};
#[cfg(test)]
pub(super) use puzzles::{sample_position, solved_shortcut, solver_key};
pub(super) mod profile;
mod quota;
mod receipts;
pub(super) mod retention;
#[cfg(test)]
mod selective;
pub(super) mod spectator;
mod store;
mod timeline;
pub(crate) use timeline::preflight;
mod timing;
mod transcript;

use super::rooms::Seats;
use super::{Identity, Update, now, signing_key};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
pub(super) use store::lobby;
use timeline::{Input, Point};
pub(super) use timing::PuzzleTiming;
use timing::Timing;
use tokio_postgres::Transaction;
use trace7_live::manual::{Binding, GameResult, ManualMatch, Pair, Side};

const SIDES: [Side; 2] = [Side::Corp, Side::Runner];

#[cfg(test)]
fn test_seats() -> Value {
    json!({
        "corp":{"owner":"first","name":"First","account":true,"deck":{"format":"boosted"}},
        "runner":{"owner":"second","name":"Second","account":true,"deck":{"format":"boosted"}}
    })
}

#[cfg(test)]
pub(super) fn fixed_game(seed: &str, format: &str) -> ManualMatch {
    let lists: Value = serde_json::from_str(include_str!("../../../../data/decks.json")).unwrap();
    let decks = SIDES.map(|side| &lists[format!("{format}-{}", side.name())]);
    ManualMatch::from_decks(seed, &serde_json::to_vec(&decks).unwrap()).unwrap()
}

const UNAVAILABLE: &str = "Table unavailable";
pub(super) const STALE: &str = "The board changed. Select the action again.";
const INVALID: &str = "That action is unavailable";
const ARCHIVE: &str = "Unable to read this recording.";
const DAY: u64 = 86_400_000;
pub(in crate::native) const REOPEN: u64 = 30 * 60_000;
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
fn solver_turn(turn: i64, solver: Side, active: Side) -> i64 {
    turn - 5 + i64::from(solver != Side::Runner || active != Side::Corp)
}

pub(super) fn puzzle_turn(view: &Value, side: &str) -> Result<i64> {
    let solver = if side == "runner" {
        Side::Runner
    } else {
        Side::Corp
    };
    let active = if view["active"] == "corp" {
        Side::Corp
    } else {
        Side::Runner
    };
    Ok(solver_turn(
        view["turn"].as_i64().ok_or(ARCHIVE)?,
        solver,
        active,
    ))
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Match {
    pub(super) id: String,
    seed: String,
    pub(super) title: String,
    pub(super) seats: Players,
    at: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_active_at: Option<u64>,
    pub(super) revision: i32,
    pub(super) branch: i32,
    head: i32,
    score: Score,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) winner: Option<GameResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    win_condition: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    guest_expires_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    open_expires_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reopen_expires_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rewind: Option<Proposal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    free_rewind: Option<FreeRewind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_rewind: Option<LastRewind>,
    #[serde(default, skip_serializing_if = "Votes::is_empty")]
    pub(super) shares: Votes,
    #[serde(default, skip_serializing_if = "Votes::is_empty")]
    pub(super) votes: Votes,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) swap_sides: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) granted_view: Option<Side>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    replay_revealed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) replay_expired: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    replay_expires_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pending_timing: Option<Timing>,
    #[serde(skip_serializing_if = "Option::is_none")]
    puzzle_plan: Option<puzzles::Plan>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_action: Option<plan::Intent>,
    #[serde(default, skip_serializing_if = "rewards::Progress::empty")]
    reward_progress: rewards::Progress,
    #[serde(flatten)]
    pub(super) settings: Map<String, Value>,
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
    #[cfg(feature = "native-metrics")]
    pub(super) fn trace_position(&self) {
        super::metrics::observe::annotate(|details| {
            details.loaded(&self.id, self.revision, self.branch, self.head);
        });
    }

    pub(super) fn seat(&self, owner: &str) -> Result<Side> {
        if owner.is_empty() || owner == "AI" || self.owner(Side::Corp) == self.owner(Side::Runner) {
            return Err(UNAVAILABLE.into());
        }
        SIDES
            .into_iter()
            .find(|s| self.owner(*s) == owner)
            .ok_or_else(|| UNAVAILABLE.into())
    }
    pub(super) fn player(&self, owner: &str, account: bool) -> Result<Side> {
        let side = self.seat(owner)?;
        // Signup changes the saved seat and removes the guest deadline under
        // the exclusive account lock. A guest can only resume its solo seat.
        if self.seats[side].account != account
            || !account && (!self.option("room").is_null() || self.owner(side.other()) != "AI")
        {
            return Err(UNAVAILABLE.into());
        }
        Ok(side)
    }
    pub(super) fn owner(&self, side: Side) -> &str {
        &self.seats[side].owner
    }
    pub(super) fn deck(&self, side: Side) -> &Deck {
        &self.seats[side].deck
    }
    pub(super) fn option(&self, key: &str) -> &Value {
        self.settings.get(key).unwrap_or(&Value::Null)
    }
    fn neural(&self) -> bool {
        self.option("level") == super::neural::LEVEL
    }
    async fn authorize_neural(&self, tx: &Transaction<'_>, identity: &Identity) -> Result<()> {
        if self.neural() {
            super::reports::require_admin(tx, identity)
                .await
                .map_err(|_| UNAVAILABLE)?;
        }
        Ok(())
    }
    pub(super) fn rewind_pending(&self) -> bool {
        self.rewind.is_some() && self.reopen_deadline().is_none_or(|end| end > now())
    }
    fn binding(&self, step: i32) -> Binding<'_> {
        Binding {
            key: signing_key(),
            id: &self.id,
            seed: &self.seed,
            step: step as u32,
            formats: SIDES.map(|s| self.deck(s).format.as_str()),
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
    fn track_rewind(&mut self, game: &ManualMatch) {
        // Reopening is durable even across replica changes. First-finish
        // metrics must not count a second result on a different branch.
        if self.winner.is_some() {
            self.settings.insert("reopened".into(), true.into());
        }
        #[cfg(feature = "native-metrics")]
        super::metrics::game::rewound(self);
        self.track(game);
        self.resume_solo_level(now());
        if let Some(last) = &mut self.last_rewind {
            last.turn = Some(self.score.turn);
        }
    }
    fn track(&mut self, game: &ManualMatch) {
        let state = game.trusted_game();
        let at = now();
        self.last_active_at = Some(at);
        self.winner = state.result();
        self.win_condition = state.reason.clone();
        self.score = Score {
            turn: state.turn,
            corp: state.corp.points,
            runner: state.runner.points,
        };
        self.guest_expires_at = self.guest_expires_at.map(|_| at + 30 * DAY);
        self.open_expires_at = self.winner.is_none().then(|| self.open_deadline(at));
        self.reopen_expires_at = self.winner.map(|_| at + REOPEN);
        self.replay_expires_at = self.winner.map(|_| at + 90 * DAY);
        if let Some(GameResult::Won(winner)) = self.winner {
            // A solve remains on the owner's record after undo or a loss on
            // a different branch. Only an actual solver win marks a solve.
            if self.option("puzzle").is_string() && self.owner(winner) != "AI" {
                self.settings.insert("solved".into(), true.into());
                self.settings.insert("puzzleSolvedAt".into(), at.into());
            }
        }
    }
    pub(super) fn brief(&self, side: Side) -> Value {
        let access = self.replay_access(side, None, now());
        let expired = access.expired;
        let opponent = &self.seats[side.other()];
        let mut result = json!({
            "id":self.id,"room":self.option("room"),"title":self.title,"at":self.at,
            "side":side,"revision":self.revision,"branch":self.branch,
            "identities":{"corp":self.deck(Side::Corp).identity,"runner":self.deck(Side::Runner).identity},
            "deckFormats":{"corp":self.deck(Side::Corp).format,"runner":self.deck(Side::Runner).format},
            "opponent":{"name":opponent.name,"account":opponent.account,"share":!expired && self.shares.has(side.other()),"rematch":!expired && self.votes.has(side.other())},
            "level":self.option("level"),"score":self.score,"winner":self.winner,"winCondition":self.win_condition,
            "runId":self.option("runId"),"chapter":self.option("chapter"),"campaign":self.option("campaign"),
            "mission":self.option("mission"),"fullGame":self.option("fullGame"),
            "lesson":self.option("lesson"),"storyFlags":self.story_flags(),
            "puzzle":self.option("puzzle"),"solved":self.option("solved"),
            "puzzleSolvedAt":self.option("puzzleSolvedAt"),
            "guestExpiresAt":self.guest_expires_at,"openExpiresAt":self.open_expires_at,"reopenExpiresAt":self.reopen_deadline(),
            "replayExpired":expired.then_some(true),"totals":self.scorecard(),
            "replayExpiresAt":self.guest_expires_at.filter(|_|self.winner.is_some())
                .or(self.replay_expires_at),
            "shared":access.shared(),
            "replayRevealed":(!expired && self.winner.is_some() && self.replay_revealed).then_some(true),
            "share":!expired && self.shares.has(side),"rematch":!expired && self.votes.has(side),"rematched":self.votes.both(),
            "swapSides":self.swap_sides,"grantedView":access.granted()
        });
        for side in SIDES {
            if let Some(id) = &self.deck(side).identity
                && let Some(pins) = &self.seats[side].style.printings
                && let Some(code) = pins[id].as_str()
                && crate::native::rooms::deck::is_printing(id, code)
            {
                result["identityPrintings"][id] = code.into();
            }
        }
        board::omit_nulls(&mut result);
        result
    }
    fn allow_turn_pass(&self) -> bool {
        !self.option("puzzle").is_string()
            && (!self.option("lesson").is_string() || self.option("unguided") == true)
    }

    /// Attach controls only to the live player's historical projection. These
    /// choices are authenticated for the current branch and never persisted.
    fn attach_controls(&self, game: &ManualMatch, timing: &Timing, side: Side, view: &mut Value) {
        if self.winner.is_none() {
            timing.expose(side, view);
        }
        if self.winner.is_none()
            && self.allow_turn_pass()
            && let Some(turns) = timing.turn_passes(game, side)
        {
            view["turnPasses"] = json!(turns);
        }
        if !timing.requested() {
            self.expose_clicks(game, side, view);
        }
        self.expose_responses(game, timing, side, view);
        timing.expose_preparation(self, game, side, view);
        if self.winner.is_none() && game.trusted_game().side == side {
            let mut offers = board::menu(self, game, side);
            if let Some((i, _)) = timing.approach_offer(game) {
                offers[i]["passOnApproach"] = true.into();
            }
            if side == Side::Runner
                && let Some(quote) = plan::archives_quote(self, game)
            {
                view["archivesQuote"] = quote.into();
            }
            if let Some(hint) =
                trace7_live::manual::view::approach_hint(game.trusted_game(), side, game.menu(side))
            {
                view["pickHintMessage"] = hint;
            }
            if let Some(reason) = timing.pause(game, side) {
                view["pause"] = trace7_live::manual::view::pause(reason, &mut offers);
            }
            trace7_live::manual::view::expose_groups(
                view,
                game.trusted_game(),
                side,
                game.menu(side),
            );
            timing.expose_menu(game, side, view, &mut offers);
        }
        if self.winner.is_none()
            && let Some(hints) = hints::explain(view, game.trusted_game())
        {
            view["unavailable"] = hints;
        }
    }

    #[cfg(test)]
    fn interactive_view(
        &self,
        game: &ManualMatch,
        timing: &Timing,
        side: Side,
        mut view: Value,
    ) -> Value {
        self.attach_controls(game, timing, side, &mut view);
        if side == Side::Runner {
            let (_, aliases) =
                trace7_live::manual::view::seat_board(game.trusted_game(), side, None).into_parts();
            aliases.mask_controls(&mut view);
        }
        view
    }

    #[cfg(test)]
    fn snapshot(&self, game: &ManualMatch, point: &Point, side: Side) -> Value {
        delivery::Player::for_test(self, side)
            .snapshot(game, point)
            .unwrap()
    }

    fn chat_lines(&self, out: &mut Value, owner: &str) {
        if let Some(lines) = self.option("messages").as_array() {
            out["chat"] = super::rooms::chat_lines(lines, owner);
        }
    }
    fn chat(&mut self, sender: &Identity, side: Option<Side>, p: &Value) -> Result<Value> {
        if self.option("room").is_null() {
            return Err(UNAVAILABLE.into());
        }
        if self.votes.both() {
            return Err("Table chat closes when you both agree to a rematch.".into());
        }
        let name = match side {
            Some(seat) => Some(self.seats[seat].name.as_str()),
            None => sender.user.as_deref(),
        }
        .ok_or(UNAVAILABLE)?;
        let at = now();
        let messages = self
            .settings
            .entry("messages")
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or(ARCHIVE)?;
        let line = super::rooms::append_chat(
            messages,
            &sender.owner,
            name,
            side.map(lifecycle::room_side),
            &p["text"],
            at,
        )?;
        if side.is_some() && self.winner.is_none() {
            self.last_active_at = Some(at);
        }
        Ok(line)
    }
}

pub(super) enum Opening {
    Registered(Pair),
    #[cfg(test)]
    Seeded(Box<ManualMatch>, String),
    Puzzle,
    Heist(Box<heist::Opening>),
}

pub(super) async fn create(
    tx: &Transaction<'_>,
    seats: &Seats,
    decks: Pair,
    title: &str,
    settings: &Value,
    actor: &str,
) -> Result<String> {
    let (m, _, _) = deal(
        tx,
        seats,
        title,
        settings,
        Opening::Registered(decks),
        Some(actor),
    )
    .await?;
    Ok(m.id)
}

pub(super) async fn start_solo(
    tx: &Transaction<'_>,
    seats: &Seats,
    title: &str,
    settings: &Value,
    opening: Opening,
) -> Result<Update> {
    let (m, game, point) = deal(tx, seats, title, settings, opening, None).await?;
    let mut update = m.publish(&game, &point, json!(m.id), true)?;
    update.new_deal = true;
    Ok(update)
}

async fn deal(
    tx: &Transaction<'_>,
    seats: &Seats,
    title: &str,
    settings: &Value,
    opening: Opening,
    actor: Option<&str>,
) -> Result<(Match, ManualMatch, Point)> {
    let guest = settings["room"].is_null()
        && seats.iter().any(|(side, player)| {
            !player.account
                && seats
                    .get(&side.other())
                    .is_some_and(|opponent| opponent.owner == "AI")
        });
    let mut m = Match {
        id: random::<18>()?,
        seed: random::<32>()?,
        title: title.into(),
        seats: Players::freeze(seats)?,
        branch: 0,
        revision: 0,
        head: 0,
        at: now(),
        last_active_at: None,
        score: Score::default(),
        winner: None,
        win_condition: None,
        guest_expires_at: guest.then_some(now() + 30 * DAY),
        open_expires_at: None,
        reopen_expires_at: None,
        rewind: None,
        free_rewind: None,
        last_rewind: None,
        shares: Votes::default(),
        votes: Votes::default(),
        swap_sides: None,
        granted_view: None,
        replay_revealed: false,
        replay_expired: false,
        replay_expires_at: None,
        pending_timing: None,
        puzzle_plan: None,
        next_action: None,
        reward_progress: Default::default(),
        settings: settings.as_object().ok_or(INVALID)?.clone(),
    };
    m.admit(tx, actor, quota::Admission::New).await?;
    let mut game = match opening {
        #[cfg(test)]
        Opening::Seeded(game, seed) => {
            m.seed = seed;
            *game
        }
        Opening::Heist(raid) => m.open_heist(*raid)?,
        Opening::Puzzle => {
            m.seed = puzzles::seed(&m)?;
            puzzles::init(&mut m)?;
            ManualMatch::from_puzzle(m.option("puzzleDefinition"))?
        }
        Opening::Registered(decks) if m.option("room").is_string() => {
            ManualMatch::from_room(&m.seed, decks)?
        }
        Opening::Registered(decks) if !m.option("lesson").is_null() => m.open_lesson(decks)?,
        Opening::Registered(decks) => {
            if let Some(mission) = m.option("mission").as_str()
                && m.option("fullGame") != true
            {
                ManualMatch::mission(&m.seed, decks, mission, None)?
            } else {
                ManualMatch::from_pair(&m.seed, decks)?
            }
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
    #[cfg(feature = "native-metrics")]
    super::metrics::game::started(&m, &game, m.at);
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
    let id = requested_id(p)?;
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
    let Some(m) = Match::find(tx, id, &identity.owner, !read).await? else {
        if matches!(op, "watch" | "history" | "replay" | "log") {
            return legacy::for_player(tx, identity, op, p).await.map(reply);
        }
        return Err(UNAVAILABLE.into());
    };
    play(tx, identity, op, p, m).await
}

fn requested_id(p: &Value) -> Result<&str> {
    p["match"]
        .as_str()
        .filter(|id| id.len() <= 80)
        .ok_or_else(|| UNAVAILABLE.into())
}

/// These commands affect the requester's pending choices without
/// consuming the other seat's live decision or advancing the match head.
enum PrivateControl<'a> {
    CancelClick,
    ForgetPass(Side),
    Prepare(&'a str),
    Preference(timing::Preference),
}

impl<'a> PrivateControl<'a> {
    fn parse(key: &'a str, off_turn: Option<timing::Preference>) -> Result<Option<Self>> {
        if key == "next/cancel" {
            Ok(Some(Self::CancelClick))
        } else if let Some(owner) = key.strip_prefix("forget-turn/") {
            let turn = SIDES
                .into_iter()
                .find(|s| s.name() == owner)
                .ok_or(INVALID)?;
            Ok(Some(Self::ForgetPass(turn)))
        } else if key.starts_with("prepare/") {
            Ok(Some(Self::Prepare(key)))
        } else {
            Ok(off_turn.map(Self::Preference))
        }
    }
}

enum Authorization {
    Granted,
    CheckPauseNext(i32),
}

async fn play(
    tx: &Transaction<'_>,
    identity: &Identity,
    op: &str,
    p: &Value,
    mut m: Match,
) -> Result<Update> {
    let player = delivery::Player::authenticate(&m, identity)?;
    m.authorize_neural(tx, identity).await?;
    let side = player.seat();
    if op == "matchTotals" {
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
        return player.history(tx, op, p).await.map(reply);
    }
    let authorization = match op {
        "move" | "rewind" | "answer" => m.authorize(side, op, p)?,
        _ => Authorization::Granted,
    };
    let request = if op == "move" {
        Some(plan::Request::parse(side, p)?)
    } else {
        None
    };
    let (mut game, mut point) = match m.position(tx, m.head).await {
        Ok(head) => head,
        Err(e) if e == ARCHIVE && m.is_heist() && m.winner.is_none() && side == Side::Runner => {
            let (game, point) = m.retired_heist(tx).await?;
            if op == "watch" {
                m.check_recording()?;
                return player.paused_heist(&game, &point).map(reply);
            }
            // There are no executable choices at a retired head. A stamped
            // concession may append a terminal step through the normal path.
            if !request.as_ref().is_some_and(|r| r.key == "concede") {
                return Err(heist::RETIRED.into());
            }
            (game, point)
        }
        Err(e) => return Err(e),
    };
    if let Authorization::CheckPauseNext(parent) = authorization {
        m.check_pause_next(tx, side, parent, &game, &point).await?;
    }
    if op == "watch" {
        m.check_recording()?;
        return Ok(Update {
            board: Some(m.delivery(&game, &point, delivery::Audience::Player(side))?),
            ..reply(player.snapshot(&game, &point)?)
        });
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
                m.fork_timeline(side, point.parent, 1, false)?;
                point.parent
            };
            (game, point) = m.position(tx, target).await?;
            m.pending_timing = point.timing.after_rewind();
            m.head = target;
            m.next_action = None;
            m.rewind_guide(target);
            m.branch += 1;
            m.track_rewind(&game);
        }
        "move" => {
            let request = request.ok_or(INVALID)?;
            let key = request.key;
            if m.rewind.is_some() && key != "concede" {
                return Err("Resolve the pending rewind first".into());
            }
            let preference = point.timing.preference(side, key)?;
            let off_turn = preference
                .filter(|_| m.option("room").is_string() && game.trusted_game().side != side);
            if let Some(control) = PrivateControl::parse(key, off_turn)? {
                match control {
                    PrivateControl::CancelClick => m.cancel_click(side)?,
                    PrivateControl::ForgetPass(turn) => {
                        point.timing.forget(&mut game, side, turn)?
                    }
                    PrivateControl::Prepare(key) => point.timing.prepare(&m, &game, side, key)?,
                    PrivateControl::Preference(setting) => {
                        point
                            .timing
                            .apply_private(&mut m, &mut game, side, setting)?;
                        Timing::save_preference(tx, &m, side, setting).await?;
                    }
                }
                if !matches!(control, PrivateControl::CancelClick) {
                    m.pending_timing = Some(point.timing.clone());
                }
                m.persist(tx).await?;
                let mut update = reply(m.revision.into());
                update.private = true;
                let recipient = delivery::Player::authenticate(&m, identity)?;
                update.notifications.push(recipient.notice(&game, &point)?);
                return Ok(update);
            }
            let choice = if key == "concede" {
                m.rewind = None;
                Input::Concede
            } else if key == "cancel-order" {
                Input::CancelOrder
            } else if key == "respond" || key.starts_with("respond/") {
                request.response(&m, &game, &point.timing, side)?
            } else if let Some(setting) = preference {
                Input::Preference(setting)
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
                m.track_rewind(&game);
            } else {
                point.review = m.rewind_review(tx).await?;
            }
        }
        "opponentSteps" if m.owner(side.other()) == "AI" && m.winner.is_none() => {
            value = Some(Value::Null);
            m.settings.insert(
                "opponentSteps".into(),
                p["enabled"].as_bool().ok_or("Invalid request")?.into(),
            );
        }
        "chat" => value = Some(m.chat(identity, Some(side), p)?),
        _ => return Err(INVALID.into()),
    }
    m.persist(tx).await?;
    m.save_puzzle_progress(tx, progress).await?;
    m.publish(
        &game,
        &point,
        value.unwrap_or_else(|| json!(m.revision)),
        before.0 != m.winner.is_some()
            || (m.option("room").is_string() && before.1 != m.activity() / 60_000),
    )
}

impl Match {
    pub(super) async fn refreshed(&self, tx: &Transaction<'_>) -> Result<Update> {
        let (game, point) = self.position(tx, self.head).await?;
        self.check_recording()?;
        self.publish(&game, &point, Value::Null, true)
    }

    fn publish(
        &self,
        game: &ManualMatch,
        point: &Point,
        value: Value,
        refresh_lobby: bool,
    ) -> Result<Update> {
        let mut update = reply(value);
        update.refresh_lobby = refresh_lobby;
        for seat in SIDES {
            if let Some(notice) = delivery::Player::notification(self, seat, game, point)? {
                update.notifications.push(notice);
            }
        }
        Ok(update)
    }
    fn authorize(&self, side: Side, op: &str, p: &Value) -> Result<Authorization> {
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
        let command = Command {
            op,
            board,
            approve: p["agree"].as_bool(),
            result: None,
        };
        let (authorization, reserve) = match command.decide() {
            Ok(trace7_command::Effect::Decide { reserve, .. }) => (Authorization::Granted, reserve),
            Err(Block::Stale)
                if matches!(op, Operation::Move)
                    && p["key"] == timing::Pause::Next.key()
                    && self.practice(side.other())
                    && self.winner.is_none()
                    && self.rewind.is_none()
                    && self.option("opponentSteps") != true
                    && self.head == self.revision
                    && self.head > 0
                    && p["branch"] == self.branch
                    && p["revision"] == self.head - 1 =>
            {
                (Authorization::CheckPauseNext(self.head - 1), Some(0))
            }
            Err(Block::Stale) => return Err(STALE.into()),
            Err(Block::Finished) => return Err("The match is over".into()),
            _ => return Err(INVALID.into()),
        };
        if let Some(reserve) = reserve {
            quota::recording(self.revision, reserve)?;
        }
        Ok(authorization)
    }
}

impl delivery::Player<'_> {
    fn snapshot(self, game: &ManualMatch, point: &Point) -> Result<Value> {
        let table = self.table();
        let side = self.seat();
        let view = point.interactive(self, game)?;
        let puzzle = table.option("puzzle").is_string();
        let through = table.option("puzzleOpeningThrough").as_i64().unwrap_or(0);
        let undo = if puzzle {
            i64::from(table.head) > through && table.reopen_deadline().is_none_or(|t| t > now())
        } else {
            table.rewind.is_none() && table.can_take_back(point, side)
        };
        let mut result = json!({
            "brief":table.brief(side),"view":view,"decklist":table.deck(side).cards,
            "step":table.head,"recordedAt":point.at,"undo":undo,
            "lastDecisionBy":point.decision.as_ref().map(|d| d.by), "rewind":table.rewind.as_ref().zip(point.review.as_ref()).map(|(vote, review)|review.for_seat(vote, side)),
            "lastRewind":table.last_rewind,"livePointers":table.option("livePointers")
        });
        if side == Side::Runner {
            table.add_heist(&mut result["brief"], game);
        }
        table
            .reward_progress
            .project(&mut result, side, table.winner.is_some());
        if table.option("spectators") == true {
            let names = super::audience::names(|| super::audience::Table::Game(table.id.clone()));
            if !names.is_empty() {
                result["spectatorNames"] = json!(names);
            }
        }
        let visible_list = if table.option("room").is_string() {
            table.option("openDecklists") == true
        } else {
            table.practice(side.other())
        };
        if visible_list {
            result["opponentDecklist"] = json!(table.deck(side.other()).cards);
        }
        if table.owner(side.other()) == "AI" {
            let opening = if puzzle {
                i64::from(table.head) == through
            } else {
                table.head == 0 || game.trusted_game().phase_name() == "mulligan"
            };
            if opening
                && table.option("runId") != "lessons"
                && table.winner.is_none()
                && game.trusted_game().side == side
            {
                result["opponentPaceOpening"] = true.into();
            }
            result["opponentSteps"] = json!(if table.option("opponentSteps") != true {
                "auto"
            } else if let Some(from) = table.paused_from() {
                result["opponentMoveFrom"] = from.into();
                "paused"
            } else {
                "step"
            });
        }
        if table.winner.is_some() && table.scorecard().is_none() {
            result["brief"]["totalsPending"] = true.into();
        }
        spectator::player_settings(table, &mut result);
        table.instructions(&mut result, game, point, side);
        table.chat_lines(&mut result, table.owner(side));
        wire::live(&mut result["view"])?;
        board::omit_nulls(&mut result);
        Ok(result)
    }
}
