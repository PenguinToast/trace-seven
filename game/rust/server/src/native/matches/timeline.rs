//! A timeline is a chain of authenticated positions and historical facts.
//! Derive each view from its own step, without replaying old moves.
mod storage;
#[cfg(test)]
mod tests;

use super::{
    ARCHIVE, INVALID, ManualMatch, Match, Result, SIDES, Side, Timing, board, bot, now, playback,
    random,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio_postgres::Transaction;
use trace7_live::manual::{Action, Frame, Phase, TriggerPlan};

pub(super) enum Input<'a> {
    Move(super::plan::Choice),
    Respond(Option<Action>, Option<(String, String)>),
    Concede,
    CancelOrder,
    Preference(&'a str),
}

/// Transaction-local materialization. Never serialize a board or a menu.
pub(super) struct Point {
    pub anchors: [super::receipts::Anchors; 2],
    pub frame: Frame,
    pub timing: Timing,
    pub parent: i32,
    pub at: u64,
    pub decision: Option<Decision>,
    pub views: [Value; 2],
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
        kind: String,
        label: String,
        message: Option<Value>,
        early: bool,
    },
    Group(playback::Group),
    Respond,
    Concede,
    CancelOrder,
    Preference,
    Imported(String),
    Pass,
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

    fn describe(
        self,
        by: Side,
        before: &ManualMatch,
        views: &[Value; 2],
        offer: Option<&Value>,
    ) -> Result<Decision> {
        let state = before.trusted_game();
        let render = |action: &Action| trace7_live::manual::view::action(state, action);
        let prior = &views[by as usize];
        let choice = match &self {
            Self::Move(selected) => {
                let projected;
                let row = if let Some(offer) = offer {
                    offer
                } else {
                    projected = render(&selected.action);
                    &projected
                };
                let mut label = row["label"].as_str().ok_or(ARCHIVE)?.to_owned();
                let mut message = row.get("labelMessage").cloned();
                if selected.pass_on_approach() {
                    let original = message.unwrap_or_else(|| json!({"key":label}));
                    message = Some(json!({"key":"@join","args":{
                        "0":original,"1":{"key":"Pass if unchanged"},"separator":" · "
                    }}));
                    label.push_str(" · Pass if unchanged");
                }
                Chosen::Move {
                    kind: row["kind"].as_str().ok_or(ARCHIVE)?.into(),
                    label,
                    message,
                    early: row["earlyAnswer"] == true,
                }
            }
            Self::Picks(picks) => {
                let offers = picks.iter().map(|&uid| render(&Action::Select(uid)));
                Chosen::Group(playback::Group::selection(prior, offers)?)
            }
            Self::Order(actions) | Self::Collect(actions) => {
                let plan = if matches!(self, Self::Order(_)) {
                    TriggerPlan::Order
                } else {
                    TriggerPlan::Collect
                };
                Chosen::Group(playback::Group::capture(
                    prior,
                    actions.iter().map(render),
                    plan,
                )?)
            }
            Self::Respond(_) => Chosen::Respond,
            Self::Concede => Chosen::Concede,
            Self::CancelOrder => Chosen::CancelOrder,
            Self::Preference(_) => Chosen::Preference,
            Self::Imported(kind) => Chosen::Imported(kind.clone()),
        };
        Ok(Decision {
            by,
            command: self,
            turn: state.turn,
            phase: state.phase_name().into(),
            choice,
            reversible: false,
        })
    }
}

/// A transient transcript uses the live decision renderer. In particular
/// the author can change seats between offers without revealing a private
/// choice from the previous seat.
pub(super) struct PendingLog {
    prior: [Value; 2],
    decision: Decision,
    chance: u64,
    credits: i16,
}

impl PendingLog {
    pub(super) fn begin(game: &mut ManualMatch, actor: Side, index: usize) -> Result<Self> {
        let prior = SIDES.map(|s| board::view(game, s));
        let choice = super::plan::Choice::from(index);
        let decision =
            Command::select(&choice, game.menu(actor))?.describe(actor, game, &prior, None)?;
        let state = game.trusted_game();
        let chance = state.random_index;
        let credits = state.player(actor).credits;
        game.begin_recording();
        Ok(Self {
            prior,
            decision,
            chance,
            credits,
        })
    }
    pub(super) fn finish(mut self, game: &ManualMatch, logs: &mut [Vec<Value>; 2]) {
        self.decision.finish(game, self.chance, self.credits);
        let by = self.decision.by;
        let kind = self.decision.kind();
        let boards = SIDES.map(|s| board::view(game, s));
        let events = super::events::Events::derive(
            game,
            by,
            kind,
            Some(&self.prior),
            &boards,
            game.trusted_game().activity(),
        );
        for viewer in SIDES {
            let i = viewer as usize;
            let lines = super::transcript::lines(
                game,
                viewer,
                by,
                kind,
                self.decision.caption(viewer),
                &boards[i],
                &events,
            );
            logs[i].extend(lines.into_iter().map(|line| json!({"key":line})));
        }
    }
}

impl Decision {
    /// A queued answer is private until resolved. The persisted command
    /// remains intact even when the public history only shows a pass.
    fn finish(&mut self, game: &ManualMatch, chance: u64, before: i16) {
        let state = game.trusted_game();
        if self.phase == Phase::Start.name()
            && let Chosen::Move { kind, early, .. } = &self.choice
            && (kind == "continue" || (*early && state.queued_start().is_some()))
        {
            self.choice = Chosen::Pass;
        }
        self.reversible = matches!(&self.choice, Chosen::Move {kind,..} if kind=="credit")
            && state.winner.is_none()
            && state.turn == self.turn
            && state.random_index == chance
            && state.player(self.by).credits == before.saturating_add(1)
            && matches!(state.phase_name(), "response" | "action");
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
            Chosen::Group(group) => group.kind(),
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
                Chosen::Move { label, .. } => label.clone(),
                Chosen::Group(group) => group.caption(),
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
            Chosen::Move { message, .. } => message.clone(),
            Chosen::Group(group) => Some(group.message()),
            _ => None,
        }
    }

    fn info(&self, parent: i32, viewer: Side) -> Value {
        let label = self.caption(viewer);
        let message = (viewer == self.by)
            .then(|| self.actor_message())
            .flatten()
            .unwrap_or_else(|| json!({"key":label}));
        json!({"rev":parent,"turn":self.turn,"phase":self.phase,"side":self.by,"label":label,
            "labelMessage":message})
    }
}

impl Point {
    fn info(&self, d: &Decision, side: Side) -> Value {
        let mut info = d.info(self.parent, side);
        if let Some(event) = self.views[side as usize]["log"]
            .as_array()
            .and_then(|a| a.first())
        {
            info["event"] = event.clone();
            info["eventMessage"] = json!({"raw":event});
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
        game.begin_recording();
        let state = game.trusted_game();
        let chance = state.random_index;
        let before = state.player(side).credits;
        let mut timing = previous.timing.committed();
        self.pending_timing = None;
        let command = match &input {
            Input::Move(choice) => Command::select(choice, game.menu(side))?,
            Input::Respond(action, _) => Command::Respond(action.clone()),
            Input::Concede => Command::Concede,
            Input::CancelOrder => Command::CancelOrder,
            Input::Preference(key) => Command::Preference((*key).into()),
        };
        let offer = if let Input::Move(choice) = &input {
            Some(trace7_live::manual::view::action(
                state,
                game.menu(side).get(choice.index).ok_or(INVALID)?,
            ))
        } else {
            None
        };
        let mut decision = command.describe(side, game, &previous.views, offer.as_ref())?;
        match input {
            Input::Move(choice) => {
                let progress = self.follow(game, side, &choice)?;
                timing.configure(game);
                timing.before_choice(game, choice.index)?;
                timing.plan_approach(game, choice.index, choice.pass_on_approach())?;
                choice
                    .apply(game, side, offer.as_ref().ok_or(INVALID)?)
                    .map_err(|_| INVALID)?;
                if timing.settle_move(game)? {
                    self.settings.remove("nextAction");
                }
                self.completed(progress, game)?;
            }
            Input::Respond(action, _) => {
                timing.configure(game);
                timing.respond(game, side, action)?;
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
        decision.finish(game, chance, before);
        self.bump()?;
        let parent = std::mem::replace(&mut self.head, self.revision);
        if self.option("puzzle").is_string()
            && self.owner(side) == "AI"
            && self.option("puzzleOpeningThrough").as_i64().unwrap_or(0) == i64::from(parent)
        {
            self.settings
                .insert("puzzleOpeningThrough".into(), self.head.into());
        }
        let preference = matches!(decision.choice, Chosen::Preference);
        if !preference {
            if self.is_heist() && game.trusted_game().winner == Some(Side::Runner) {
                game.offer_trial(&self.id);
            }
            self.track(game);
            if self.winner.is_some() && self.option("room").is_string() {
                self.snapshot_sharing(tx).await?;
            }
        }
        let next = self
            .record(tx, game, parent, Some(decision), Some(previous), timing)
            .await?;
        self.pace(side, preference, previous, &next);
        Ok(next)
    }
    pub(super) fn bot_turn(&self, game: &ManualMatch) -> bool {
        self.winner.is_none() && self.owner(game.trusted_game().side) == "AI"
    }
    pub(super) async fn play_opponent(
        &mut self,
        tx: &Transaction<'_>,
        game: &mut ManualMatch,
        point: &Point,
    ) -> Result<Point> {
        let side = game.trusted_game().side;
        let view = game.acting_view(side).ok_or(INVALID)?;
        let planned = if self.option("puzzle").is_string() {
            self.puzzle_reply(game)?
        } else {
            self.guided_bot(&view)?
        };
        let i = match planned {
            Some(i) => i,
            None => bot::choose(&view, self.option("level").as_u64().unwrap_or(1) as u8)?,
        };
        self.advance(tx, game, point, side, Input::Move(i.into()))
            .await
    }

    pub(super) fn can_take_back(&self, point: &Point, side: Side) -> bool {
        self.winner.is_none()
            && (!self.is_heist() || side == Side::Runner && self.option("heistAbandoned") != true)
            && point
                .decision
                .as_ref()
                .is_some_and(|d| d.by == side && d.reversible)
    }

    fn check_rewind(&self) -> Result<()> {
        if self.is_heist() && (self.winner.is_some() || self.option("heistAbandoned") == true) {
            return Err("Completed Heist raids are final.".into());
        }
        if self.both("votes") {
            return Err("Rewind is closed because both players agreed to a rematch.".into());
        }
        if self.both("shares") {
            return Err("Rewind is closed because both players shared the full replay.".into());
        }
        if !self.option("grantedView").is_null() || self.option("replayRevealed") == true {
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
        let mut brief = self.brief(side);
        if self.is_heist() && side == Side::Runner {
            let (game, _) = self.position(tx, 0).await?;
            self.add_heist(&mut brief, &game);
        }
        let perspective = if op == "replay" {
            playback::perspective(p, &brief)?
        } else {
            side.name()
        };
        let result = self
            .read_steps(tx, side, op, p, perspective, &brief)
            .await?;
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
        let side = if perspective == "corp" {
            Side::Corp
        } else {
            Side::Runner
        };
        let brief = json!({"side":side,"branch":self.branch,"revision":self.revision,
            "winner":self.winner,"spectatorPerspective":perspective});
        self.read_steps(tx, side, "log", p, perspective, &brief)
            .await
    }

    pub(super) async fn read_steps(
        &self,
        tx: &Transaction<'_>,
        side: Side,
        op: &str,
        p: &Value,
        perspective: &str,
        brief: &Value,
    ) -> Result<Value> {
        let path = self.branch(tx).await?;
        let page = playback::projection_range(op, p, brief, &path)?;
        let mut history = Vec::new();
        let mut first_free = 0;
        let heist = self.is_heist();
        let mut stream = (op != "history")
            .then(|| playback::Stream::new(op, p, brief))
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
                let mut view = super::perspective::project(&point.views, perspective)?;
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
                let (group, message) = match point.decision.take() {
                    Some(d) if perspective == "omni" || perspective == d.by.name() => {
                        match d.choice {
                            Chosen::Group(group) => (Some(group), None),
                            Chosen::Move { message, .. } => (None, message),
                            _ => (None, None),
                        }
                    }
                    _ => (None, None),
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
                })?;
            } else {
                if let Some(d) = &point.decision {
                    let mut info = point.info(d, side);
                    if let Some(turn) = puzzle_turn {
                        info["turn"] = Value::from(turn);
                    }
                    history.push(info);
                    // In a Heist, every uninterrupted reversible Runner
                    // decision is selectable, even across gaps after a fork.
                    if !(self.can_take_back(&point, side) && (heist || rev == self.head)) {
                        first_free = history.len();
                    }
                }
                if brief["puzzle"].is_string() {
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
        match stream {
            Some(out) => out.finish(),
            None => {
                for info in &mut history[first_free..] {
                    info["free"] = true.into();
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
            self.settings.remove("rewindPrivate");
            let vote = self
                .rewind
                .take()
                .filter(|v| v["proposal"] == p["proposal"])
                .ok_or("That request is no longer pending")?;
            if !p["agree"].as_bool().ok_or(INVALID)? {
                self.bump()?;
                return Ok(None);
            }
            if vote["by"] == side.name() {
                return Err("Only the other player can approve a rewind".into());
            }
            (vote["to"].as_i64(), side.other(), true)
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
        self.visit_branch(tx, &path, |i, frame, parent| {
            if heist && i >= index {
                // Recompute eligibility from the signed positions and intents.
                // Reuse the head and each preceding board we already decoded.
                let step = if frame.step() == head.frame.step() {
                    head
                } else {
                    let previous = self.read(frame, parent, last.as_ref(), storage::Mode::Playback)?;
                    &last.insert(previous).1
                };
                if !self.can_take_back(step, side) {
                    return Err("You can only rewind your own moves since the last reveal or Corp decision.".into());
                }
            }
            Ok(())
        }).await?;
        let count = path.len() - index;
        self.settings.remove("nextAction");
        self.bump()?;
        if !approved
            && !self.option("room").is_null()
            && !(count == 1 && self.can_take_back(head, side))
        {
            let (_, point) = self.position(tx, path[index].0).await?;
            let decision = point.decision.as_ref().ok_or(ARCHIVE)?;
            self.settings
                .insert("rewindPrivate".into(), point.info(decision, decision.by));
            self.rewind = Some(
                json!({"to":to,"by":side,"count":count,"proposal":random::<18>()?,
                "point":decision.info(to,decision.by.other())}),
            );
            return Ok(None);
        }
        if self.winner.is_some() {
            self.admit(tx, Some(self.owner(side)), super::quota::Admission::Reopen)
                .await?;
        }
        for k in ["shares", "votes", "swapSides", "replayLinks"] {
            self.settings.remove(k);
        }
        self.settings.insert(
            "lastRewind".into(),
            json!({"by":by,"count":count,"branch":self.branch+1}),
        );
        self.puzzle_branch(to, p["restart"] == true)?;
        Ok(Some(to))
    }
}
