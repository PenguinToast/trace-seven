//! A timeline is a chain of authenticated positions and historical facts.
//! Derive each view from its own step, without replaying old moves.
mod observers;
#[cfg(test)]
mod reference;
mod storage;
#[cfg(test)]
pub(super) use observers::{Tracks, test_tracks, test_views};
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
use trace7_live::manual::{Action, Frame, Phase, RunChoice, TriggerPlan};

pub(super) enum Input<'a> {
    Move(super::plan::Choice),
    Respond(
        Option<(Action, super::timing::Offer)>,
        Option<(String, String)>,
    ),
    Concede,
    CancelOrder,
    Preference(&'a str),
}

/// Transaction-local materialization. Never serialize a board or a menu.
pub(super) struct Point {
    pub memory: Option<Box<trace7_ai::Memory>>,
    pub anchors: [super::receipts::Anchors; 2],
    pub frame: Frame,
    pub timing: Timing,
    pub parent: i32,
    pub at: u64,
    pub decision: Option<Decision>,
    pub views: [Value; 2],
    /// Transient metadata. Never stored in a replay or a seat's board.
    pub masked: [Vec<usize>; 2],
    pub resources: [bool; 2],
    pub observers: Option<Box<observers::Tracks>>,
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
    fn single(selected: &super::plan::Selected, early: bool, mut row: Value) -> Self {
        // Optional presentation data never authorizes an action. Basic
        // actions keep their meaning even when the view lacks a caption.
        let kind = match &selected.action {
            Action::Keep => "keep",
            Action::Mulligan => "mulligan",
            Action::Credit => "credit",
            Action::Draw => "draw",
            Action::EndTurn => "end-turn",
            Action::Continue => "continue",
            Action::Play { .. } => "play",
            Action::Rez { .. } => "rez",
            Action::Advance(_) => "advance",
            Action::Score(_) => "score",
            Action::Run(_) => "run",
            Action::Trash(_) => "trash-resource",
            Action::Discard(_) => "select",
            Action::Purge => "purge",
            Action::RemoveTag => "remove-tag",
            Action::Encounter(RunChoice::JackOut) => "jack-out",
            // These families have several actor-facing wire forms. Preserve
            // those forms without ever promoting a prompt to a public move.
            Action::Install { .. }
            | Action::Ability { .. }
            | Action::Encounter(_)
            | Action::Runner(_)
            | Action::CorpChoice(_)
            | Action::Prevent(_)
            | Action::Select(_) => match row["kind"].as_str() {
                Some("ability") => "ability",
                Some("runner-ability") => "runner-ability",
                Some("dynamic-ability") => "dynamic-ability",
                Some("expend") => "expend",
                Some("select") => "select",
                Some("play") => "play",
                Some("run") => "run",
                _ => "choice",
            },
            _ => "choice",
        };
        let mut message = row
            .get_mut("labelMessage")
            .filter(|v| v["key"].is_string())
            .map(Value::take)
            .unwrap_or_else(|| {
                row["label"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(playback::literal)
                    .unwrap_or_else(|| json!({"key":board::caption(&json!({"kind":kind}))}))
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
    fn select(choice: &super::plan::Choice, menu: &[Action]) -> Result<Self> {
        if let Some(picks) = choice.picks() {
            return Ok(Self::Picks(picks.to_vec()));
        }
        if let Some((indices, plan)) = choice.group() {
            let actions = indices
                .iter()
                .map(|&i| menu.get(i).cloned().ok_or(INVALID))
                .collect::<std::result::Result<Vec<_>, _>>()?;
            return Ok(match plan {
                TriggerPlan::Order => Self::Order(actions),
                TriggerPlan::Collect => Self::Collect(actions),
            });
        }
        Ok(Self::Move(
            choice.selected(menu.get(choice.index).ok_or(INVALID)?)?,
        ))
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
            Self::Move(selected) => match playback::Detail::capture(before, selected, prior) {
                Some(detail) => Chosen::Detail(Box::new(detail)),
                None => Chosen::single(
                    selected,
                    matches!(resolution, Resolution::Live) && state.early_answer(&selected.action),
                    render(&selected.action),
                ),
            },
            Self::Picks(picks) => {
                let offers = picks.iter().map(|&uid| render(&Action::Select(uid)));
                Chosen::Group(
                    Batch::Select,
                    playback::Group::capture(&prior(), offers, Batch::Select),
                )
            }
            Self::Order(actions) | Self::Collect(actions) => {
                let batch = if matches!(self, Self::Order(_)) {
                    Batch::Order
                } else if matches!(
                    actions.first(),
                    Some(Action::Encounter(RunChoice::SkipFaceup(_)))
                ) {
                    Batch::SkipFaceup
                } else {
                    Batch::Collect
                };
                let detail = playback::Group::capture(&prior(), actions.iter().map(render), batch);
                Chosen::Group(batch, detail)
            }
            Self::Respond(_) => Chosen::Respond,
            Self::Concede => Chosen::Concede,
            Self::CancelOrder => Chosen::CancelOrder,
            Self::Preference(_) => Chosen::Preference,
            Self::Imported(kind) => Chosen::Imported(kind.clone()),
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
    pub(super) fn begin(game: &mut ManualMatch, actor: Side, index: usize) -> Result<Self> {
        let prior = Slots::capture(game);
        let choice = super::plan::Choice::from(index);
        let decision = Command::select(&choice, game.menu(actor))?.describe(actor, game, None);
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
            let lines = super::transcript::lines(game, viewer, by, kind, &events);
            logs[i].extend(lines.into_iter().map(|line| json!({"key":line})));
        }
    }
}

impl Decision {
    /// A queued answer is private until resolved. The persisted command
    /// remains intact even when the public history only shows a pass.
    fn finish(&mut self, game: &ManualMatch, disclosure: u64) {
        let state = game.trusted_game();
        if let Command::Move(selected) = &self.command
            && let Chosen::Move { early, .. } = &self.choice
            && (self.phase == Phase::Start.name()
                && (selected.action == Action::Continue
                    || (*early && state.queued_start().is_some()))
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

    pub(super) fn imported(by: Side, turn: u32, phase: &str, kind: &str) -> Self {
        Self {
            by,
            turn,
            phase: phase.to_owned(),
            command: Command::Imported(kind.to_owned()),
            choice: Chosen::Imported(kind.to_owned()),
            reversible: false,
        }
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
                Chosen::Imported(kind) => board::caption(&json!({"kind":kind})),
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
        let label = self.caption(viewer);
        let message = (viewer == self.by)
            .then(|| self.actor_message())
            .flatten()
            .unwrap_or_else(|| json!({"key":label}));
        DecisionPoint {
            rev: parent,
            turn: i64::from(self.turn),
            phase: self.phase.clone(),
            side: self.by,
            label,
            label_message: message,
            event: None,
            event_message: None,
            free: false,
        }
    }
}

impl Point {
    pub(super) fn perspective(&self, perspective: &str) -> Result<Value> {
        if let Some(tracks) = &self.observers
            && matches!(perspective, "public" | "omni")
        {
            let track = &tracks[usize::from(perspective == "omni")];
            return super::perspective::with_history(
                &self.views,
                &track.history,
                &track.masked,
                perspective,
            );
        }
        super::perspective::recorded(&self.views, &self.masked, perspective)
    }

    fn info(&self, d: &Decision, side: Side) -> DecisionPoint {
        let mut info = d.info(self.parent, side);
        if let Some(line) = self.views[side as usize]["logMessages"]
            .as_array()
            .and_then(|rows| rows.first())
        {
            info.event_message = Some(line.clone());
        }
        info
    }
}

impl Match {
    pub(super) async fn advance_one(
        &mut self,
        tx: &Transaction<'_>,
        game: &mut ManualMatch,
        previous: &Point,
        side: Side,
        input: Input<'_>,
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
            Input::Move(choice) => Command::select(choice, game.menu(side))?,
            Input::Respond(action, _) => Command::Respond(action.as_ref().map(|(a, _)| a.clone())),
            Input::Concede => Command::Concede,
            Input::CancelOrder => Command::CancelOrder,
            Input::Preference(key) => Command::Preference((*key).into()),
        };
        #[cfg(feature = "native-metrics")]
        let choice = matches!(input, Input::Move(_));
        let mut decision = command.describe(side, game, Some(&previous.views));
        let slots = Slots::capture(game);
        match input {
            Input::Move(choice) => {
                let progress = self.follow(game, side, &choice)?;
                timing.configure(game);
                timing.before_choice(game, choice.index)?;
                timing.plan_approach(game, choice.index, choice.pass_on_approach())?;
                choice.apply(game, side).map_err(|_| INVALID)?;
                if timing.settle_move(game, Some(side))? {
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
            Input::Preference(key) => {
                timing.change(tx, self, side, key).await?;
                if self.option("lesson").is_string() {
                    self.leave_guide();
                }
                timing.reconfigure(game, key);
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
        self.advance(tx, game, &point, side, Input::Move(plan.index.into()))
            .await
    }

    pub(super) fn can_take_back(&self, point: &Point, side: Side) -> bool {
        self.winner.is_none()
            && (!self.is_heist() || side == Side::Runner && self.option("heistAbandoned") != true)
            && self
                .free_rewind
                .as_ref()
                .is_some_and(|w| w.allows(side, point.parent))
            && point
                .decision
                .as_ref()
                .is_some_and(|d| d.by == side && d.reversible)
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
        if self.reopen_expires_at.is_some_and(|t| t <= now()) {
            return Err(
                "Rewind is closed. You can reopen a match for 30 minutes after it ends.".into(),
            );
        }
        Ok(())
    }

    pub(super) async fn history(
        &self,
        tx: &Transaction<'_>,
        side: Side,
        op: &str,
        p: &Value,
    ) -> Result<Value> {
        if op == "history" {
            self.check_rewind()?;
        }
        let view = if op == "replay" {
            self.recording_access(tx, side)
                .await?
                .authorize(&p["perspective"])?
        } else {
            View::Seat(side)
        };
        self.read_recording(tx, side, op, p, view).await
    }

    pub(super) async fn read_recording(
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
            metadata["deckFormats"] = json!({"corp":self.deck(Side::Corp).format,"runner":self.deck(Side::Runner).format});
        }
        let result = self.read_steps(tx, side, op, p, view, &metadata).await?;
        // A long recording may cross its deadline while loading the branch.
        self.check_recording()?;
        if op == "history" {
            self.check_rewind()?;
        }
        Ok(result)
    }

    // The subscription was reauthorized under this transaction's snapshot.
    // A public log must use the intersection of both recordings at every step.
    pub(super) async fn spectator_log(
        &self,
        tx: &Transaction<'_>,
        perspective: &str,
        p: &Value,
    ) -> Result<Value> {
        let (side, view) = match perspective {
            "corp" => (Side::Corp, View::Seat(Side::Corp)),
            "runner" => (Side::Runner, View::Seat(Side::Runner)),
            "omni" => (Side::Runner, View::Full),
            "public" => (Side::Runner, View::Public),
            _ => return Err(INVALID.into()),
        };
        self.read_recording(tx, side, "log", p, view).await
    }

    pub(super) async fn read_steps(
        &self,
        tx: &Transaction<'_>,
        side: Side,
        op: &str,
        p: &Value,
        view: View,
        brief: &Value,
    ) -> Result<Value> {
        #[cfg(feature = "native-metrics")]
        let started = crate::native::metrics::observe::start();
        let perspective = view.name();
        let path = self.branch(tx).await?;
        let page = playback::projection_range(op, p, brief, &path)?;
        let mut history = Vec::new();
        let mut first_free = 0;
        let mut stream = (op != "history")
            .then(|| {
                playback::Stream::granted(
                    op,
                    p,
                    brief,
                    side.name(),
                    if view == View::Public {
                        side.name()
                    } else {
                        perspective
                    },
                )
            })
            .transpose()?;
        let mut puzzle_turn = None;
        let mut last = None;
        self.visit_branch(tx, &path, |index, frame, parent| {
            // Keep the opening, the preceding board and the requested
            // decisions. Every omitted link is still authenticated.
            let rev = frame.step() as i32;
            if rev != 0 && !page.contains(&index) {
                return Ok(());
            }
            let (game, mut point) =
                self.read(frame, parent, last.as_ref(), storage::Mode::Playback)?;
            if let Some(out) = &mut stream {
                let mut view = point.perspective(perspective)?;
                if perspective == "omni" {
                    super::perspective::reveal_decks(&game, &mut view);
                    view["side"] = side.name().into();
                }
                let (label, kind) = point
                    .decision
                    .as_ref()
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
                let by = point.decision.as_ref().map(|d| d.by);
                let (group, message, detail) = match point.decision.take() {
                    Some(d) if perspective == "omni" || perspective == d.by.name() => {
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
                    at: point.at,
                    label,
                    message,
                    view,
                    kind,
                    by,
                    group,
                    detail,
                })?;
            } else {
                if let Some(d) = &point.decision {
                    let mut info = point.info(d, side);
                    if let Some(turn) = puzzle_turn {
                        info.turn = turn;
                    }
                    history.push(info);
                    // The free suffix ends at an opposing decision or a
                    // disclosure, even across revision gaps after a fork.
                    if !self.can_take_back(&point, side) {
                        first_free = history.len();
                    }
                }
                if self.option("puzzle").is_string() {
                    puzzle_turn = Some(super::puzzle_turn(
                        &point.views[side as usize],
                        side.name(),
                    )?);
                }
            }
            last = Some((game, point));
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
            Some(out) => out.finish(),
            None => {
                for info in &mut history[first_free..] {
                    info.free = true;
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
        let (to, by, approved) = if op == "answer" {
            self.rewind_private = None;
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
        self.check_rewind()?;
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
            let point = self.historical_point(tx, path[index].0).await?;
            let decision = point.decision.as_ref().ok_or(ARCHIVE)?;
            self.rewind_private = Some(point.info(decision, decision.by));
            self.rewind = Some(Proposal {
                to,
                by: side,
                count,
                proposal: random::<18>()?,
                point: decision.info(to, decision.by.other()),
            });
            return Ok(None);
        }
        if self.winner.is_some() {
            self.admit(tx, Some(self.owner(side)), super::quota::Admission::Reopen)
                .await?;
        }
        FreeRewind::fork(&mut self.free_rewind, by, to, approved);
        self.shares = Default::default();
        self.votes = Default::default();
        self.swap_sides = None;
        self.settings.remove("replayLinks");
        self.last_rewind = Some(LastRewind {
            by,
            count,
            branch: self.branch.checked_add(1).ok_or(INVALID)?,
            turn: None,
        });
        self.reward_progress.rewind(to);
        self.puzzle_branch(to, p["restart"] == true)?;
        Ok(Some(to))
    }
}
