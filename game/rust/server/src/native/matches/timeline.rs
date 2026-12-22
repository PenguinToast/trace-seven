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
use trace7_live::manual::{Frame, Phase};

pub(super) enum Input<'a> {
    Move(super::plan::Choice),
    Concede,
    CancelOrder,
    Preference(&'a str),
}

/// Transaction-local materialization. Never serialize a board or a menu.
pub(super) struct Point {
    pub frame: Frame,
    pub timing: Timing,
    pub parent: i32,
    pub at: u64,
    pub decision: Option<Decision>,
    pub views: [Value; 2],
}

#[derive(Serialize, Deserialize)]
pub(super) struct Decision {
    pub by: Side,
    turn: u32,
    phase: String,
    choice: Chosen,
    reversible: bool,
}

#[derive(Serialize, Deserialize)]
enum Chosen {
    Move(super::plan::Selected),
    Group(playback::Group),
    Concede,
    CancelOrder,
    Preference,
    Imported(String),
    Pass,
}

impl Chosen {
    // The authenticated game keeps any queued choice for its controller.
    // An intervening pass never owns that answer, even if it later resolves.
    fn after_start(self, game: &ManualMatch, early: bool) -> Self {
        match &self {
            Self::Move(m)
                if m.kind == "continue"
                    || (early && game.trusted_game().queued_start().is_some()) =>
            {
                Self::Pass
            }
            _ => self,
        }
    }
}

impl Decision {
    pub(super) fn imported(by: Side, turn: u32, phase: &str, kind: &str) -> Self {
        Self {
            by,
            turn,
            phase: phase.to_owned(),
            choice: Chosen::Imported(kind.to_owned()),
            reversible: false,
        }
    }
    fn kind(&self) -> &str {
        match &self.choice {
            Chosen::Move(m) => &m.kind,
            Chosen::Group(group) => group.kind(),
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
                Chosen::Move(m) => m.quote.clone(),
                Chosen::Group(group) => group.caption(),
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
            "continue" => "Continue",
            "pass" => "Pass priority",
            _ if self.by.is_corp() => "Corp decision",
            _ => "Runner decision",
        }
        .into()
    }
    fn info(&self, parent: i32, viewer: Side) -> Value {
        let label = self.caption(viewer);
        let message = match &self.choice {
            Chosen::Group(group) if viewer == self.by => group.message(),
            _ => json!({"key":label}),
        };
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
    pub(super) async fn advance(
        &mut self,
        tx: &Transaction<'_>,
        game: &mut ManualMatch,
        previous: &Point,
        side: Side,
        input: Input<'_>,
    ) -> Result<Point> {
        let state = game.trusted_game();
        let chance = state.random_index;
        let turn = state.turn;
        let phase = state.phase_name().to_owned();
        let before = state.player(side).credits;
        let mut timing = previous.timing.committed();
        self.pending_timing = None;
        let chosen = match input {
            Input::Move(choice) => {
                let start = state.phase == Phase::Start;
                let action = game.menu(side).get(choice.index).ok_or(INVALID)?;
                let progress = self.follow(game, side, &choice)?;
                let option = trace7_live::manual::view::action(state, action);
                // Resolve every authenticated menu index against the same
                // board, before the first payout can move a physical copy.
                let selected = if let Some((indices, plan)) = choice.group() {
                    let offers = indices.iter().map(|&i| {
                        game.menu(side)
                            .get(i)
                            .map_or(Value::Null, |a| trace7_live::manual::view::action(state, a))
                    });
                    let plan =
                        playback::Group::capture(&previous.views[side as usize], offers, plan)?;
                    Chosen::Group(plan)
                } else {
                    Chosen::Move(choice.selected(action, &option)?)
                };
                timing.configure(game);
                choice.apply(game, side, &option).map_err(|_| INVALID)?;
                timing.settle(game)?;
                self.completed(progress, game)?;
                if start {
                    selected.after_start(game, option["earlyAnswer"] == true)
                } else {
                    selected
                }
            }
            Input::Concede => {
                game.concede(side)?;
                Chosen::Concede
            }
            Input::CancelOrder => {
                game.cancel_order(side)?;
                Chosen::CancelOrder
            }
            Input::Preference(key) => {
                timing.change(tx, self, side, key).await?;
                if self.option("lesson").is_string() {
                    self.leave_guide();
                }
                timing.reconfigure(game, key);
                Chosen::Preference
            }
        };
        let state = game.trusted_game();
        // Grant unilateral undo only for a plain public gain. Unknown
        // disclosures and all opposing decisions require both seats' consent.
        let reversible = matches!(&chosen, Chosen::Move(m) if m.kind == "credit")
            && state.winner.is_none()
            && state.turn == turn
            && state.random_index == chance
            && state.player(side).credits == before + 1
            && matches!(state.phase_name(), "response" | "action");
        let decision = Decision {
            by: side,
            turn,
            phase,
            choice: chosen,
            reversible,
        };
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
    pub(super) async fn automate(
        &mut self,
        tx: &Transaction<'_>,
        game: &mut ManualMatch,
        point: &mut Point,
        mut single: bool,
    ) -> Result<()> {
        // A bounded batch keeps a malicious or cyclic choice from holding the
        // transaction. Persist a stepped decision if a human needs to resume.
        for _ in 0..128 {
            if !self.bot_turn(game) {
                return Ok(());
            }
            if !single && self.paused_from().is_some() {
                return Ok(());
            }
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
            *point = self
                .advance(tx, game, point, side, Input::Move(i.into()))
                .await?;
            single = false;
        }
        self.settings.insert("opponentSteps".into(), true.into());
        self.settings.insert(
            "opponentMove".into(),
            json!({"from":point.parent,"at":self.revision}),
        );
        Ok(())
    }

    pub(super) fn can_take_back(&self, point: &Point, side: Side) -> bool {
        self.winner.is_none()
            && point
                .decision
                .as_ref()
                .is_some_and(|d| d.by == side && d.reversible)
    }

    pub(super) async fn history(
        &self,
        tx: &Transaction<'_>,
        side: Side,
        op: &str,
        p: &Value,
    ) -> Result<Value> {
        let brief = self.brief(side);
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
        let mut stream = (op != "history")
            .then(|| playback::Stream::new(op, p, brief))
            .transpose()?;
        let mut puzzle_turn = None;
        self.visit_branch(tx, &path, |index, frame| {
            // Keep the opening, the preceding board and the requested
            // decisions. Every omitted link is still authenticated.
            let rev = frame.step() as i32;
            if rev != 0 && !page.contains(&index) {
                return Ok(());
            }
            let (game, point) = self.read(frame, storage::Mode::Playback)?;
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
                let group = point.decision.and_then(|d| match d.choice {
                    Chosen::Group(group) if perspective == "omni" || perspective == d.by.name() => {
                        Some(group)
                    }
                    _ => None,
                });
                out.push(playback::Step {
                    rev,
                    at: point.at,
                    label,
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
                    if rev == self.head && self.can_take_back(&point, side) {
                        info["free"] = true.into();
                    }
                    history.push(info);
                }
                if brief["puzzle"].is_string() {
                    puzzle_turn = Some(super::puzzle_turn(
                        &point.views[side as usize],
                        side.name(),
                    )?);
                }
            }
            Ok(())
        })
        .await?;
        match stream {
            Some(out) => out.finish(),
            None => Ok(json!({"history":history})),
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
        self.visit_branch(tx, &path, |_, _| Ok(())).await?;
        let count = path.len() - index;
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
            self.capacity(tx).await?;
        }
        for k in ["shares", "votes", "swapSides"] {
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
