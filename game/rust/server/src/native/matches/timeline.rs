//! A timeline is a chain of authenticated positions and historical facts.
//! Derive each view from its own step, without replaying old moves.
mod observers;
#[path = "pace.rs"]
mod pace;
mod projection;
pub(super) use projection::Projected;
#[cfg(test)]
pub(super) mod consistency;
#[cfg(test)]
mod reference;
mod review;
mod storage;
#[cfg(test)]
pub(super) mod transitions;
#[cfg(test)]
pub(super) use observers::{Tracks, test_tracks, test_views};
pub(super) use review::Review;
pub(crate) use storage::preflight;
#[cfg(test)]
mod tests;

use super::events::{Events, Slots};
use super::lifecycle::{DecisionPoint, FreeRewind, LastRewind, Proposal};
use super::{
    ARCHIVE, INVALID, ManualMatch, Match, Result, SIDES, Side, Timing, board, bot, grants::View,
    now, playback, random,
};
use playback::Batch;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio_postgres::Transaction;
use trace7_live::manual::{Action, Frame, GripPump, Phase, RunChoice, TriggerPlan};

/// A read-only cursor authorized against the current match or a stored report.
/// The caller supplies presentation metadata separately from the sealed frames.
pub(super) struct Recording<'a> {
    pub head: i32,
    pub brief: &'a Value,
}

pub(super) enum Input {
    Move(super::plan::Choice),
    Respond(
        Option<(Action, super::timing::Offer)>,
        Option<(Box<GripPump>, String)>,
    ),
    Concede,
    CancelOrder,
    Preference(super::timing::Preference),
}

#[cfg(test)]
impl Input {
    pub(super) fn pick(game: &ManualMatch, side: Side, index: usize) -> Self {
        Self::Move(super::plan::Choice::single(game, side, index).unwrap())
    }

    pub(super) fn hold(point: &Point, side: Side) -> Self {
        Self::Preference(point.timing.preference(side, "hold").unwrap().unwrap())
    }
}

/// Transaction-local materialization. Never serialize a board or a menu.
pub(super) struct Point {
    pub(super) progress: Option<storage::Progress>,
    pub review: Option<Box<Review>>,
    pub memory: Option<Box<trace7_ai::Memory>>,
    cursors: [super::receipts::Cursor; 2],
    anchors: [super::receipts::Anchors; 2],
    // These belong to the same authenticated position as the audience tracks.
    frame: Frame,
    source: trace7_live::manual::ProjectionSource,
    pub timing: Timing,
    pub parent: i32,
    pub at: Option<u64>,
    pub decision: Option<Decision>,
    // Private even to match endpoints. A caller gets only the requested
    // perspective, never permission to substitute another seat's board.
    #[cfg(not(test))]
    views: [Value; 2],
    #[cfg(test)]
    pub(super) views: [Value; 2],
    aliases: trace7_archive::CentralAliases,
    /// Transient metadata. Never stored in a replay or a seat's board.
    masked: [Vec<usize>; 2],
    resources: [bool; 2],
    observers: Option<Box<observers::Tracks>>,
}

/// Only intent and explicit arguments go into a native frame. The parent
/// position supplies the public/private names, costs and historical handles.
#[derive(Serialize, Deserialize)]
enum Command {
    Move(super::plan::Selected),
    Respond(Option<Action>),
    Picks(Vec<u32>),
    Order(Vec<Action>),
    Collect(Vec<Action>),
    Concede,
    CancelOrder,
    Preference(String),
    Imported(String),
    Recovered(Recovered),
}

/// A verified transition with a complete native journal. Only the basic
/// clicks need a separate identity for totals. Other gains and draws in
/// the same transition come from the journal, never the caption.
#[derive(Serialize, Deserialize)]
enum Recovered {
    Credit,
    Draw,
    Other(String),
}

impl Recovered {
    fn kind(&self) -> &str {
        match self {
            Self::Credit => "credit",
            Self::Draw => "draw",
            Self::Other(kind) => kind,
        }
    }
}

/// Transient materialization. Derive before mutating the live position,
/// or from its authenticated parent on a historical read.
pub(super) struct Decision {
    pub by: Side,
    command: Command,
    turn: u32,
    phase: String,
    choice: Chosen,
    reversible: bool,
}

enum Chosen {
    Move {
        kind: &'static str,
        message: Value,
        early: bool,
    },
    Group(Batch, Option<playback::Group>),
    Detail(Box<playback::Detail>),
    Respond,
    Concede,
    CancelOrder,
    Preference,
    Imported(String),
    Pass,
}

impl Chosen {
    fn single(
        state: &trace7_live::manual::Game,
        selected: &super::plan::Selected,
        early: bool,
        mut row: Value,
    ) -> Self {
        let kind = state.action_kind(&selected.action);
        let mut message = row
            .get_mut("labelMessage")
            .filter(|v| v["key"].is_string())
            .map(Value::take)
            .unwrap_or_else(|| {
                row["label"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(playback::literal)
                    .unwrap_or_else(|| json!({"key":board::default_caption(kind)}))
            });
        if selected.pass_on_approach() {
            message = json!({"key":"@join","args":{
                "0":message,"1":{"key":"Pass if unchanged"},"separator":" · "
            }});
        }
        Self::Move {
            kind,
            message,
            early,
        }
    }
}

#[derive(Clone, Copy)]
enum Resolution {
    Live,
    RecordedMove,
    RecordedPass,
}

impl Command {
    fn select(choice: &super::plan::Choice) -> Result<Self> {
        if let Some(picks) = choice.picks() {
            return Ok(Self::Picks(picks.to_vec()));
        }
        if let Some((actions, plan)) = choice.group() {
            let actions = actions.to_vec();
            return Ok(match plan {
                TriggerPlan::Order => Self::Order(actions),
                TriggerPlan::Collect => Self::Collect(actions),
            });
        }
        Ok(Self::Move(choice.selected()?))
    }

    fn describe(self, by: Side, before: &ManualMatch, views: Option<&[Value; 2]>) -> Decision {
        self.materialize(by, before, views, Resolution::Live)
    }

    fn materialize(
        self,
        by: Side,
        before: &ManualMatch,
        views: Option<&[Value; 2]>,
        resolution: Resolution,
    ) -> Decision {
        let state = before.trusted_game();
        let render = |action: &Action| trace7_live::manual::view::action(state, action);
        // A grouped pick or printed mode can refer to the actor's previous
        // visible cards. Other moves never need to construct this board.
        let prior = || match views {
            Some(v) => std::borrow::Cow::Borrowed(&v[by as usize]),
            None => std::borrow::Cow::Owned(board::view(before, by)),
        };
        let choice = match &self {
            Self::Move(_) if matches!(resolution, Resolution::RecordedPass) => Chosen::Pass,
            Self::Move(selected)
                if by == Side::Runner
                    && selected.replacements().is_some_and(|ids| !ids.is_empty()) =>
            {
                Chosen::Group(
                    Batch::Select,
                    selected
                        .replacements()
                        .and_then(|ids| playback::Group::program_removals(state, ids)),
                )
            }
            Self::Move(selected) if state.ordered_source(&selected.action).is_some() => {
                Chosen::Group(
                    Batch::Order,
                    playback::Group::ordered(state, &prior(), std::iter::once(&selected.action)),
                )
            }
            Self::Move(selected) => match playback::Detail::capture(before, selected, prior) {
                Some(detail) => Chosen::Detail(Box::new(detail)),
                None => {
                    let choice = Chosen::single(
                        state,
                        selected,
                        matches!(resolution, Resolution::Live)
                            && state.early_answer(&selected.action),
                        render(&selected.presentation(state)),
                    );
                    if let Chosen::Move { kind, message, .. } = &choice
                        && matches!(resolution, Resolution::RecordedMove)
                        && let Some(detail) =
                            playback::Detail::ordinary(state, by, selected, kind, message)
                    {
                        Chosen::Detail(Box::new(detail))
                    } else {
                        choice
                    }
                }
            },
            Self::Picks(picks) => {
                let actions = picks.iter().copied().map(Action::Select);
                Chosen::Group(
                    Batch::Select,
                    playback::Group::selected(&prior(), state, actions),
                )
            }
            Self::Order(actions) | Self::Collect(actions) => {
                let plan = if matches!(self, Self::Order(_)) {
                    TriggerPlan::Order
                } else {
                    TriggerPlan::Collect
                };
                let (batch, detail) = playback::Group::planned(state, &prior(), actions, plan);
                Chosen::Group(batch, detail)
            }
            Self::Respond(_) => Chosen::Respond,
            Self::Concede => Chosen::Concede,
            Self::CancelOrder => Chosen::CancelOrder,
            Self::Preference(_) => Chosen::Preference,
            Self::Imported(kind) => Chosen::Imported(kind.clone()),
            Self::Recovered(command) => Chosen::Imported(command.kind().to_owned()),
        };
        Decision {
            by,
            command: self,
            turn: state.turn,
            phase: state.phase_name().into(),
            choice,
            reversible: false,
        }
    }
}

/// A transient transcript uses the live decision renderer. In particular
/// the author can change seats between offers without revealing a private
/// choice from the previous seat.
pub(super) struct PendingLog {
    prior: Slots,
    decision: Decision,
    disclosure: u64,
}

impl PendingLog {
    pub(super) fn begin(
        game: &mut ManualMatch,
        actor: Side,
        choice: &super::plan::Choice,
    ) -> Result<Self> {
        let prior = Slots::capture(game);
        let decision = Command::select(choice)?.describe(actor, game, None);
        let disclosure = game.trusted_game().disclosure();
        game.begin_recording();
        Ok(Self {
            prior,
            decision,
            disclosure,
        })
    }
    pub(super) fn finish(mut self, game: &ManualMatch, logs: &mut [Vec<Value>; 2]) {
        self.decision.finish(game, self.disclosure);
        let by = self.decision.by;
        let kind = self.decision.kind();
        let mut events = Events::capture(game);
        events.bind_slots(&self.prior);
        for viewer in SIDES {
            let i = viewer as usize;
            let report = super::transcript::render(game, viewer, by, kind, &events);
            logs[i].extend(report.into_captions());
        }
    }
}

impl Decision {
    /// Exercise the recorded-command projection for each available single
    /// action. Grouped choices get separate fixtures with real selections.
    #[cfg(test)]
    pub(super) fn recorded_details(game: &ManualMatch, actor: Side) -> Vec<Value> {
        let menu = game.menu(actor);
        (0..menu.len())
            .filter_map(|index| {
                let command =
                    Command::select(&super::plan::Choice::single(game, actor, index).unwrap())
                        .unwrap();
                let decision = command.materialize(actor, game, None, Resolution::RecordedMove);
                decision.recorded_movement()
            })
            .collect()
    }

    #[cfg(test)]
    fn recorded_movement(&self) -> Option<Value> {
        match &self.choice {
            Chosen::Detail(detail) => Some(detail.movement(self.by.name())),
            Chosen::Group(_, Some(group)) => Some(group.movement(self.by.name())),
            _ => None,
        }
    }

    /// The author sees the acting seat's selection before committing it.
    /// Resolve groups, rows and prices exactly as a played move would.
    pub(super) fn selection_message(
        game: &ManualMatch,
        choice: &super::plan::Choice,
    ) -> Option<Value> {
        let actor = game.trusted_game().side;
        Command::select(choice)
            .ok()?
            .describe(actor, game, None)
            .actor_message()
    }

    /// A queued answer is private until resolved. The persisted command
    /// remains intact even when the public history only shows a pass.
    fn finish(&mut self, game: &ManualMatch, disclosure: u64) {
        let state = game.trusted_game();
        if let Command::Move(selected) = &self.command
            && let Chosen::Move { early, .. } = &self.choice
            && (*early && state.has_queued_answer()
                || self.phase == Phase::Start.name() && selected.action == Action::Continue
                || self.phase == "movement"
                    && self.by == Side::Runner
                    && matches!(
                        selected.action,
                        Action::Continue | Action::Encounter(RunChoice::JackOut)
                    )
                    && state.movement_choice(Side::Runner).is_some())
        {
            self.choice = Chosen::Pass;
        }
        self.evaluate_undo(game, disclosure);
    }

    fn evaluate_undo(&mut self, game: &ManualMatch, disclosure: u64) {
        let state = game.trusted_game();
        // Eligibility is a property of a typed decision and its signed
        // engine positions. Presentation (including a masked queued pass)
        // cannot grant or remove consent.
        self.reversible = matches!(
            &self.command,
            Command::Move(_)
                | Command::Picks(_)
                | Command::Order(_)
                | Command::Collect(_)
                | Command::CancelOrder
        ) && state.reversible_since(disclosure);
    }

    #[cfg(test)]
    pub(super) fn imported(by: Side, turn: u32, phase: &str, kind: &str) -> Self {
        Self::legacy(by, turn, phase, kind, Command::Imported(kind.to_owned()))
    }

    #[cfg(test)]
    fn legacy(by: Side, turn: u32, phase: &str, kind: &str, command: Command) -> Self {
        let choice = if matches!(command, Command::Preference(_)) {
            Chosen::Preference
        } else {
            Chosen::Imported(kind.to_owned())
        };
        Self {
            by,
            turn,
            phase: phase.to_owned(),
            command,
            choice,
            reversible: false,
        }
    }

    /// Only for a reconstructed and verified transition, never for a
    /// playback-only step or one with an incomplete activity journal.
    #[cfg(test)]
    pub(super) fn recovered(by: Side, turn: u32, phase: &str, kind: &str) -> Self {
        // The old playback omitted private preference keys. Keep the row
        // private (and outside report cursors) without fabricating a key.
        let command = match kind {
            // These headers conceal whether the original command was a
            // basic click. A journal cannot answer that on its own.
            "legacy" | "private" => return Self::imported(by, turn, phase, kind),
            "credit" => Command::Recovered(Recovered::Credit),
            "draw" => Command::Recovered(Recovered::Draw),
            "preference" => Command::Preference(String::new()),
            other => Command::Recovered(Recovered::Other(other.to_owned())),
        };
        Self::legacy(by, turn, phase, kind, command)
    }
    fn kind(&self) -> &str {
        match &self.choice {
            Chosen::Move { kind, .. } => kind,
            Chosen::Group(batch, _) => batch.kind(),
            Chosen::Detail(detail) => detail.kind(),
            Chosen::Respond => "respond",
            Chosen::Concede => "concede",
            Chosen::CancelOrder => "cancel-order",
            Chosen::Preference => "preference",
            Chosen::Imported(kind) => kind,
            Chosen::Pass => "pass",
        }
    }
    fn caption(&self, viewer: Side) -> String {
        if self.by == viewer || matches!(self.choice, Chosen::Concede) {
            return match &self.choice {
                Chosen::Move { message, .. } => {
                    playback::messages::english(message).expect("valid decision message")
                }
                Chosen::Detail(detail) => {
                    playback::messages::english(&detail.message()).expect("valid detail message")
                }
                Chosen::Group(_, Some(group)) => group.caption(),
                Chosen::Group(batch, None) => batch.caption().into(),
                Chosen::Respond => "Respond between clicks".into(),
                Chosen::Concede => "Concede".into(),
                Chosen::CancelOrder => "Stop planned order".into(),
                Chosen::Preference => "Timing preferences".into(),
                Chosen::Imported(kind) => board::default_caption(kind),
                Chosen::Pass => "Pass priority".into(),
            };
        }
        // Never include a private target or amount (e.g. a psi bid) in the
        // other player's log or a public rewind request.
        match self.kind() {
            "draw" => "Draw 1 card",
            "credit" => "Gain 1 credit",
            "keep" => "Keep hand",
            "mulligan" => "Take a mulligan",
            "end-turn" => "End turn",
            "continue" if !matches!(self.phase.as_str(), "movement" | "inward") => "Continue",
            "pass" => "Pass priority",
            _ if self.by.is_corp() => "Corp decision",
            _ => "Runner decision",
        }
        .into()
    }
    fn actor_message(&self) -> Option<Value> {
        match &self.choice {
            Chosen::Move { message, .. } => Some(message.clone()),
            Chosen::Group(_, Some(group)) => Some(group.message()),
            Chosen::Detail(detail) => Some(detail.message()),
            _ => None,
        }
    }

    fn info(&self, parent: i32, viewer: Side) -> DecisionPoint {
        // A rewind point identifies the seat, not the other player's
        // command. Public consequences belong to the seat's own event.
        let label_message = if viewer == self.by {
            self.actor_message()
                .unwrap_or_else(|| json!({"key":self.caption(viewer)}))
        } else {
            json!({"key":if self.by.is_corp() { "Corp decision" } else { "Runner decision" }})
        };
        DecisionPoint {
            rev: parent,
            turn: i64::from(self.turn),
            phase: self.phase.clone(),
            side: self.by,
            label_message,
            event_message: None,
            free: false,
        }
    }

    fn with_event(&self, parent: i32, side: Side, view: &Value) -> DecisionPoint {
        let mut info = self.info(parent, side);
        if let Some(line) = view["logMessages"].as_array().and_then(|rows| rows.first()) {
            info.event_message = Some(super::wire::history_event(line.clone()));
        }
        info
    }
}

impl Point {
    pub(super) fn matches_wire(&self, table: &Match, bytes: &[u8]) -> bool {
        self.frame.matches_wire(&table.binding(table.head), bytes)
    }

    pub(super) fn resources_changed(&self, side: Side) -> bool {
        self.resources[side as usize]
    }

    #[cfg(test)]
    pub(super) fn test_frame(&self) -> &Frame {
        &self.frame
    }

    #[cfg(test)]
    pub(super) fn fixture(
        game: &ManualMatch,
        frame: Frame,
        views: [Value; 2],
        observers: Option<Box<observers::Tracks>>,
    ) -> Self {
        Self {
            progress: None,
            review: None,
            memory: None,
            masked: Default::default(),
            observers,
            resources: Default::default(),
            cursors: Default::default(),
            anchors: Default::default(),
            frame,
            source: game.projection_source(),
            timing: Timing::manual(),
            parent: -1,
            at: Some(100),
            decision: None,
            views,
            aliases: Default::default(),
        }
    }

    fn info(&self, d: &Decision, side: Side) -> DecisionPoint {
        d.with_event(self.parent, side, &self.views[side as usize])
    }
}

impl Match {
    pub(super) async fn advance_one(
        &mut self,
        tx: &Transaction<'_>,
        game: &mut ManualMatch,
        previous: &Point,
        side: Side,
        input: Input,
    ) -> Result<Point> {
        // Automatic follow-ups and bot actions also consume a revision.
        if !matches!(input, Input::Concede) {
            super::quota::recording(self.revision, 0)?;
        }
        let before_rewards = self.reward_progress.before(game);
        // Allocate on the match's monotonic revision, independent of
        // the selected parent. Sibling moves cannot reuse private IDs.
        let next = self.revision.checked_add(1).ok_or("Match limit reached")?;
        game.begin_revision(u32::try_from(next).map_err(|_| INVALID)?);
        let state = game.trusted_game();
        let disclosure = state.disclosure();
        let mut timing = previous.timing.committed();
        self.pending_timing = None;
        let command = match &input {
            Input::Move(choice) => Command::select(choice)?,
            Input::Respond(action, _) => Command::Respond(action.as_ref().map(|(a, _)| a.clone())),
            Input::Concede => Command::Concede,
            Input::CancelOrder => Command::CancelOrder,
            Input::Preference(setting) => Command::Preference(setting.key()),
        };
        #[cfg(feature = "native-metrics")]
        let choice = matches!(input, Input::Move(_));
        let mut decision = command.describe(side, game, Some(&previous.views));
        let slots = Slots::capture(game);
        match input {
            Input::Move(choice) => {
                let progress = self.follow(game, side, &choice)?;
                if choice.play_step(game, side, &mut timing)? {
                    self.next_action = None;
                }
                self.completed(progress, game)?;
            }
            Input::Respond(action, _) => {
                timing.configure(game);
                timing.respond(game, side, action.map(|(_, offer)| offer))?;
                game.disclose();
            }
            Input::Concede => game.concede(side)?,
            Input::CancelOrder => game.cancel_order(side)?,
            Input::Preference(setting) => {
                timing.apply_preference(game, side, setting)?;
                Timing::save_preference(tx, self, side, setting).await?;
                if self.option("lesson").is_string() {
                    self.leave_guide();
                }
            }
        }
        decision.finish(game, disclosure);
        self.bump()?;
        let parent = std::mem::replace(&mut self.head, self.revision);
        if self.option("puzzle").is_string()
            && self.owner(side) == "AI"
            && self.option("puzzleOpeningThrough").as_i64().unwrap_or(0) == i64::from(parent)
        {
            self.settings
                .insert("puzzleOpeningThrough".into(), self.head.into());
        }
        let preference = matches!(decision.command, Command::Preference(_));
        if !preference {
            if self.is_heist() && game.trusted_game().winner == Some(Side::Runner) {
                game.offer_trial(&self.id);
            }
            self.track(game);
            if self.winner.is_some() && self.option("room").is_string() {
                self.snapshot_sharing(tx).await?;
            }
        }
        FreeRewind::append(
            &mut self.free_rewind,
            side,
            parent,
            self.winner.is_none() && decision.reversible,
        );
        let next = self
            .record(
                tx,
                game,
                parent,
                Some(decision),
                Some((previous, &slots)),
                timing,
            )
            .await?;
        #[cfg(feature = "native-metrics")]
        if !preference {
            crate::native::metrics::game::moved(self, game, self.at, side, choice);
        }
        if self.winner.is_some()
            && let Some(progress) = next.progress
        {
            self.record_totals(progress.finish());
        }
        self.record_rewards(tx, game, before_rewards).await?;
        self.pace(side, preference, previous, &next);
        Ok(next)
    }
    pub(super) fn bot_turn(&self, game: &ManualMatch) -> bool {
        self.winner.is_none() && self.owner(game.trusted_game().side) == "AI"
    }
    pub(super) async fn apply_opponent(
        &mut self,
        tx: &Transaction<'_>,
        game: &mut ManualMatch,
        mut point: Point,
        plan: bot::Plan,
    ) -> Result<Point> {
        // The planning snapshot is local to this request. Only the append
        // commits the new memory. A failed or stale choice drops it.
        point.memory = plan.memory;
        let side = game.trusted_game().side;
        use super::puzzles::{Control, Reply};
        let input = match plan.choice {
            Reply::Move(choice) => Input::Move(choice),
            Reply::Control(control) => {
                control.validate(&point.timing, side)?;
                match control {
                    Control::Preference(setting) => Input::Preference(setting),
                    Control::CancelOrder => Input::CancelOrder,
                }
            }
        };
        self.advance(tx, game, &point, side, input).await
    }

    pub(super) fn can_take_back(&self, point: &Point, side: Side) -> bool {
        point
            .decision
            .as_ref()
            .is_some_and(|d| self.free_decision(point.parent, side, d))
    }

    fn free_decision(&self, parent: i32, side: Side, decision: &Decision) -> bool {
        self.winner.is_none()
            && (!self.is_heist() || side == Side::Runner && self.option("heistAbandoned") != true)
            && self
                .free_rewind
                .as_ref()
                .is_some_and(|w| w.allows(side, parent))
            && decision.by == side
            && decision.reversible
    }

    fn check_rewind(&self) -> Result<()> {
        if self.is_heist() && (self.winner.is_some() || self.option("heistAbandoned") == true) {
            return Err("Completed Heist raids are final.".into());
        }
        if self.votes.both() {
            return Err("Rewind is closed because both players agreed to a rematch.".into());
        }
        if self.shares.both() {
            return Err("Rewind is closed because both players shared the full replay.".into());
        }
        if self.granted_view.is_some() || self.replay_revealed {
            return Err("Rewind is closed because a private replay view was shared.".into());
        }
        if self.reopen_deadline().is_some_and(|t| t <= now()) {
            return Err(
                "Rewind is closed. You can reopen a match for 30 minutes after it ends.".into(),
            );
        }
        Ok(())
    }

    #[cfg(test)]
    pub(super) async fn history(
        &self,
        tx: &Transaction<'_>,
        side: Side,
        op: &str,
        p: &Value,
    ) -> Result<Value> {
        super::delivery::Player::for_test(self, side)
            .history(tx, op, p)
            .await
    }
}

impl super::delivery::Player<'_> {
    pub(super) async fn history(self, tx: &Transaction<'_>, op: &str, p: &Value) -> Result<Value> {
        let table = self.table();
        let side = self.seat();
        if op == "history" {
            table.check_rewind()?;
        }
        let view = if op == "replay" {
            table
                .recording_access(tx, side)
                .await?
                .authorize(&p["perspective"])?
        } else {
            View::Seat(side)
        };
        table.read_recording(tx, side, op, p, view).await
    }
}

impl super::links::Linked<'_> {
    pub(super) async fn replay(self, tx: &Transaction<'_>, request: &Value) -> Result<Value> {
        let (table, side, grant) = self.parts();
        table
            .read_recording(tx, side, "replay", request, grant)
            .await
    }
}

impl super::spectator::Watch<'_> {
    pub(super) async fn log(self, tx: &Transaction<'_>, p: &Value) -> Result<Value> {
        let side = match self.grant() {
            View::Seat(side) => side,
            View::Full | View::Public => Side::Runner,
        };
        self.table()
            .read_recording(tx, side, "log", p, self.grant())
            .await
    }

    pub(super) async fn read_report(
        self,
        tx: &Transaction<'_>,
        side: Side,
        op: &str,
        p: &Value,
        recording: Recording<'_>,
    ) -> Result<Value> {
        if self.grant() != View::Full {
            return Err(INVALID.into());
        }
        self.table()
            .read_steps(tx, side, op, p, self.grant(), recording)
            .await
    }
}

impl Match {
    async fn read_recording(
        &self,
        tx: &Transaction<'_>,
        side: Side,
        op: &str,
        p: &Value,
        view: View,
    ) -> Result<Value> {
        let mut metadata =
            json!({"branch":self.branch,"revision":self.revision,"winner":self.winner,"side":side});
        if op == "replay" {
            self.designs(&mut metadata);
            metadata["deckFormats"] = json!({"corp":self.deck(Side::Corp).format,"runner":self.deck(Side::Runner).format});
        }
        let recording = Recording {
            head: self.head,
            brief: &metadata,
        };
        let result = self.read_steps(tx, side, op, p, view, recording).await?;
        // A long recording may cross its deadline while loading the branch.
        self.check_recording()?;
        if op == "history" {
            self.check_rewind()?;
        }
        Ok(result)
    }

    async fn read_steps(
        &self,
        tx: &Transaction<'_>,
        side: Side,
        op: &str,
        p: &Value,
        view: View,
        Recording { head, brief }: Recording<'_>,
    ) -> Result<Value> {
        #[cfg(feature = "native-metrics")]
        let started = crate::native::metrics::observe::start();
        let perspective = view.name();
        let path = self.branch_at(tx, head).await?;
        let page = playback::projection_range(op, p, brief, &path)?;
        let mut history = Vec::new();
        let mut first_free = 0;
        let mut stream = (op != "history")
            .then(|| playback::Stream::granted(op, p, brief, side, view))
            .transpose()?;
        if let Some(writer) = stream.as_mut() {
            writer.prints = super::perspective::RecordingPrints::new(
                SIDES.map(|s| self.seats[s].style.printings.as_ref()),
            );
        }
        if op == "log"
            && let Some(writer) = stream.as_mut()
        {
            writer.start_page(&path[page.clone()]);
        }
        let mut seat_reader = match view {
            View::Seat(viewer) => Some(storage::SeatReader::new(viewer)),
            View::Public | View::Full => None,
        };
        let mut last = None;
        self.visit_branch(tx, &path, |index, frame, parent| {
            // Keep the opening, the preceding board and the requested
            // decisions. Every omitted link is still authenticated.
            let rev = frame.step() as i32;
            if rev != 0 && !page.contains(&index) {
                return Ok(());
            }
            if stream.as_ref().is_some_and(playback::Stream::page_complete) {
                // The byte limit only stops rendering. Keep validating the
                // requested range, including the sealed result at its head.
                return self.check_playback(&frame);
            }
            if let Some(out) = &mut stream {
                let (view, mut decision, at) = if let Some(reader) = &mut seat_reader {
                    reader.board(self, &frame, parent)?
                } else {
                    let (game, mut point) =
                        self.read(frame, parent, last.as_ref(), storage::Mode::Playback)?;
                    let projected = point.projected_for(view)?.for_recording(&game, side);
                    let result = (projected, point.decision.take(), point.at);
                    last = Some((game, point));
                    result
                };
                let (label, kind) = decision
                    .as_ref()
                    .filter(|_| op != "log")
                    .map(|d| {
                        if perspective == "public" {
                            return (d.caption(d.by.other()), String::new());
                        }
                        let viewer = match perspective {
                            "corp" => Side::Corp,
                            "runner" => Side::Runner,
                            _ => d.by,
                        };
                        let kind = if viewer == d.by
                            || matches!(d.kind(), "draw" | "credit" | "preference" | "concede")
                        {
                            d.kind().to_owned()
                        } else {
                            String::new()
                        };
                        (d.caption(viewer), kind)
                    })
                    .unwrap_or_default();
                let by = decision.as_ref().map(|d| d.by);
                let (group, message, detail) = match decision.take() {
                    Some(d)
                        if op != "log" && (perspective == "omni" || perspective == d.by.name()) =>
                    {
                        match d.choice {
                            Chosen::Group(_, detail) => (detail, None, None),
                            Chosen::Move { message, .. } => (None, Some(message), None),
                            Chosen::Detail(detail) => (None, None, Some(detail)),
                            _ => (None, None, None),
                        }
                    }
                    _ => (None, None, None),
                };
                out.push(playback::Step {
                    rev,
                    at,
                    label,
                    message,
                    view,
                    kind,
                    by,
                    group,
                    detail,
                })?;
            } else if let Some(info) = seat_reader
                .as_mut()
                .ok_or(INVALID)?
                .history(self, &frame, parent)?
            {
                // A non-reversible decision closes the entire earlier prefix.
                if !info.free {
                    first_free = history.len() + 1;
                }
                history.push(info);
            }
            Ok(())
        })
        .await?;
        #[cfg(feature = "native-metrics")]
        crate::native::metrics::observe::reconstructed(
            started,
            op,
            p["details"] == true,
            path.len(),
        );
        match stream {
            Some(out) => crate::native::archive::finish(|| out.finish()),
            None => {
                for info in &mut history[..first_free] {
                    info.free = false;
                }
                Ok(json!({"history":history}))
            }
        }
    }

    pub(super) async fn rewind(
        &mut self,
        tx: &Transaction<'_>,
        op: &str,
        side: Side,
        p: &Value,
        head: &Point,
    ) -> Result<Option<i32>> {
        self.check_rewind()?;
        let (to, by, approved) = if op == "answer" {
            let vote = self
                .rewind
                .take()
                .filter(|v| p["proposal"] == v.proposal)
                .ok_or("That request is no longer pending")?;
            if !p["agree"].as_bool().ok_or(INVALID)? {
                self.bump()?;
                return Ok(None);
            }
            if vote.by == side {
                return Err("Only the other player can approve a rewind".into());
            }
            (Some(i64::from(vote.to)), vote.by, true)
        } else {
            if self.rewind.is_some() {
                return Err("Resolve the pending rewind first".into());
            }
            (p["to"].as_i64(), side, false)
        };
        let heist = self.is_heist();
        let to = to
            .and_then(|n| i32::try_from(n).ok())
            .filter(|n| *n >= 0)
            .ok_or(INVALID)?;
        let path = self.branch(tx).await?;
        let index = path
            .iter()
            .position(|x| x.1 == to)
            .ok_or("Choose an earlier decision on this timeline")?;
        // A valid position may belong to a discarded future. Checking only
        // the requested target cannot establish membership in this branch.
        let mut last = None;
        let mut free = !approved && (heist || !self.option("room").is_null());
        self.visit_branch(tx, &path, |i, frame, parent| {
            if free && i >= index {
                // Recompute eligibility from the signed positions and intents.
                // Reuse the head and each preceding board we already decoded.
                let step = if frame.step() == head.frame.step() {
                    head
                } else {
                    let previous = self.read(frame, parent, last.as_ref(), storage::Mode::Playback)?;
                    &last.insert(previous).1
                };
                if !self.can_take_back(step, side) {
                    if heist {
                        return Err("You can only rewind your own moves since the last reveal or Corp decision.".into());
                    }
                    free = false;
                }
            }
            Ok(())
        }).await?;
        let count = path.len() - index;
        self.next_action = None;
        self.bump()?;
        if !approved && !self.option("room").is_null() && !free {
            self.rewind = Some(Proposal {
                to,
                by: side,
                count,
                proposal: random::<18>()?,
                first: path[index].0,
            });
            return Ok(None);
        }
        if self.winner.is_some() {
            self.admit(tx, Some(self.owner(side)), super::quota::Admission::Reopen)
                .await?;
        }
        self.fork_timeline(by, to, count, approved)?;
        self.puzzle_branch(to, p["restart"] == true)?;
        Ok(Some(to))
    }

    /// Undo and approved rewinds both move off the prior branch. Expire
    /// pending rewards and grants with their old branch and tell both seats
    /// who rewound, even for a single reversible move.
    pub(super) fn fork_timeline(
        &mut self,
        by: Side,
        to: i32,
        count: usize,
        approved: bool,
    ) -> Result<()> {
        FreeRewind::fork(&mut self.free_rewind, by, to, approved);
        self.shares = Default::default();
        self.votes = Default::default();
        self.swap_sides = None;
        self.settings.remove("replayLinks");
        self.settings.remove("scorecard");
        self.last_rewind = Some(LastRewind {
            by,
            count,
            branch: self.branch.checked_add(1).ok_or(INVALID)?,
            turn: None,
        });
        self.reward_progress.rewind(to);
        Ok(())
    }
}
