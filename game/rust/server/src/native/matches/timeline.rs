//! Keep the exact two private boards recorded at decision time. Never rebuild
//! an old replay by re-running a newer rules implementation on prior inputs.
use super::{
    ARCHIVE, INVALID, ManualMatch, Match, Result, SIDES, Side, Timing, board, bot, now, playback,
    random, store::database,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio_postgres::Transaction;
use trace7_live::manual::Anchor;

pub(super) enum Input<'a> {
    Move(super::plan::Choice),
    Concede,
    Preference(&'a str),
}

#[derive(Serialize, Deserialize)]
pub(super) struct Point {
    // Shared within an append batch. This never enters a checkpoint or the
    // public projections, and it never outlives the transaction.
    #[serde(skip)]
    pub anchor: Option<Anchor>,
    #[serde(default)]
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
    kind: String,
    label: String,
    reversible: bool,
}
impl Decision {
    pub(super) fn imported(by: Side, turn: u32, phase: &str, kind: &str) -> Self {
        let label = board::caption(&json!({"kind":kind}));
        Self {
            by,
            turn,
            phase: phase.to_owned(),
            kind: kind.to_owned(),
            label,
            reversible: false,
        }
    }
    fn caption(&self, viewer: Side) -> String {
        if self.by == viewer || self.kind == "concede" {
            return self.label.clone();
        }
        // Never include a private target or amount (e.g. a psi bid) in the
        // other player's log or a public rewind request.
        match self.kind.as_str() {
            "draw" => "Draw 1 card",
            "credit" => "Gain 1 credit",
            "keep" => "Keep hand",
            "mulligan" => "Take a mulligan",
            "end-turn" => "End turn",
            "continue" => "Continue",
            _ if self.by.is_corp() => "Corp decision",
            _ => "Runner decision",
        }
        .into()
    }
    fn info(&self, parent: i32, viewer: Side) -> Value {
        let label = self.caption(viewer);
        json!({"rev":parent,"turn":self.turn,"phase":self.phase,"side":self.by,"label":label,
            "labelMessage":{"key":label}})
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
    pub(super) async fn record(
        &self,
        tx: &Transaction<'_>,
        game: &ManualMatch,
        parent: i32,
        decision: Option<Decision>,
        previous: Option<&Point>,
        timing: Timing,
    ) -> Result<Point> {
        let views = SIDES.map(|s| {
            let mut v = board::view(game, s);
            let prior = previous.map_or(&Value::Null, |p| &p.views[s as usize]);
            let (actor, kind, label) = decision
                .as_ref()
                .map(|d| (d.by, d.kind.as_str(), d.caption(s)))
                .unwrap_or((Side::Corp, "opening", String::new()));
            let lines = super::transcript::lines(game, s, actor, kind, label, &v, prior);
            v["log"] = Value::Array(lines.into_iter().map(Value::String).collect());
            let count = prior["logCount"].as_u64().unwrap_or_default();
            let added = v["log"].as_array().map_or(0, Vec::len);
            v["logCount"] = (count + added as u64).into();
            super::receipts::append(actor, kind, prior, &mut v);
            v
        });
        let mut point = Point {
            anchor: None,
            timing,
            parent,
            at: self.activity(),
            decision,
            views,
        };
        let binding = self.binding(self.head);
        let bytes = if let Some(previous) = previous {
            let anchor = previous.anchor.as_ref().ok_or(ARCHIVE)?;
            let bytes = binding
                .save_with(game, &point, anchor)
                .map_err(|e| e.to_string())?;
            point.anchor = Some(anchor.clone());
            bytes
        } else {
            let bytes = binding.save(game, &point).map_err(|e| e.to_string())?;
            point.anchor = Some(binding.anchor(&bytes).map_err(|_| ARCHIVE)?);
            bytes
        };
        tx.execute(
            "INSERT INTO native_steps(id,rev,parent,frame) VALUES($1,$2,$3,$4)",
            &[&self.id, &self.head, &parent, &bytes],
        )
        .await
        .map_err(database)?;
        Ok(point)
    }
    fn unpack(
        &self,
        rev: i32,
        parent: i32,
        bytes: &[u8],
        anchor: &Anchor,
    ) -> Result<(ManualMatch, Point)> {
        let binding = self.binding(rev);
        let (game, mut point) = if rev == 0 {
            binding.restore::<Point>(bytes)
        } else {
            binding.restore_with::<Point>(bytes, anchor)
        }
        .map_err(|_| ARCHIVE)?;
        point.anchor = Some(anchor.clone());
        if point.parent != parent
            || parent >= rev
            || (parent < 0) != (rev == 0)
            || point.decision.is_none() != (rev == 0)
        {
            return Err(ARCHIVE.into());
        }
        Ok((game, point))
    }
    pub(super) async fn position(
        &self,
        tx: &Transaction<'_>,
        rev: i32,
    ) -> Result<(ManualMatch, Point)> {
        let row = tx
            .query_opt(
                "SELECT s.parent,s.frame,CASE WHEN s.rev<>0 THEN opening.frame END
                 FROM native_steps s JOIN native_steps opening ON opening.id=s.id AND opening.rev=0
                 WHERE s.id=$1 AND s.rev=$2",
                &[&self.id, &rev],
            )
            .await
            .map_err(database)?
            .ok_or(ARCHIVE)?;
        let opening = self
            .binding(0)
            .anchor(row.get(if rev == 0 { 1 } else { 2 }))
            .map_err(|_| ARCHIVE)?;
        let (mut game, mut point) = self.unpack(rev, row.get(0), row.get(1), &opening)?;
        if rev == self.head
            && let Some(pending) = &self.pending_timing
        {
            point.timing = pending.clone();
            point.timing.configure(&mut game);
        }
        Ok((game, point))
    }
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
        let mut timing = previous.timing.clone();
        self.pending_timing = None;
        let (kind, label) = match input {
            Input::Move(choice) => {
                let action = game.menu(side).get(choice.index).ok_or(INVALID)?;
                let progress = self.follow(game, side, &choice)?;
                let option = trace7_live::manual::view::action(state, action);
                let kind = option["kind"].as_str().ok_or(INVALID)?.to_owned();
                let caption = option["label"].as_str().ok_or(INVALID)?.to_owned();
                timing.configure(game);
                choice.apply(game, side, &option).map_err(|_| INVALID)?;
                timing.settle(game)?;
                self.completed(progress, game)?;
                (kind, caption)
            }
            Input::Concede => {
                game.concede(side)?;
                ("concede".into(), "Concede".into())
            }
            Input::Preference(key) => {
                timing.change(tx, self, side, key).await?;
                if self.option("lesson").is_string() {
                    self.leave_guide();
                }
                timing.configure(game);
                ("preference".into(), "Timing preferences".into())
            }
        };
        let state = game.trusted_game();
        // Grant unilateral undo only for a plain public gain. Unknown
        // disclosures and all opposing decisions require both seats' consent.
        let reversible = kind == "credit"
            && state.winner.is_none()
            && state.turn == turn
            && state.random_index == chance
            && state.player(side).credits == before + 1
            && matches!(state.phase_name(), "response" | "action");
        let decision = Decision {
            by: side,
            turn,
            phase,
            kind,
            label,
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
        if decision.kind != "preference" {
            self.track(game);
            if self.winner.is_some() && self.option("room").is_string() {
                self.snapshot_sharing(tx).await?;
            }
        }
        let preference = decision.kind == "preference";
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

    async fn branch(&self, tx: &Transaction<'_>) -> Result<Vec<(i32, i32)>> {
        // Only return ancestors of the current head. Other branches may
        // contain hidden information from a later, discarded timeline.
        let rows = tx
            .query(
                "WITH RECURSIVE path(rev,parent) AS (
            SELECT rev,parent FROM native_steps WHERE id=$1 AND rev=$2
            UNION ALL SELECT s.rev,s.parent FROM native_steps s JOIN path p ON s.rev=p.parent
              WHERE s.id=$1 AND p.parent<p.rev)
            SELECT rev,parent FROM path ORDER BY rev",
                &[&self.id, &self.head],
            )
            .await
            .map_err(database)?;
        let path: Vec<(i32, i32)> = rows
            .into_iter()
            .map(|row| (row.get(0), row.get(1)))
            .collect();
        if path.first() != Some(&(0, -1)) || path.last().map(|x| x.0) != Some(self.head) {
            return Err(ARCHIVE.into());
        }
        Ok(path)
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
        let mut history = Vec::new();
        let mut steps = Vec::new();
        let mut opening = None;
        let mut puzzle_turn = None;
        for chunk in path.chunks(64) {
            let ids: Vec<i32> = chunk.iter().map(|p| p.0).collect();
            let rows=tx.query("SELECT rev,parent,frame FROM native_steps WHERE id=$1 AND rev=ANY($2) ORDER BY rev",
                &[&self.id,&ids]).await.map_err(database)?;
            if rows.len() != ids.len() {
                return Err(ARCHIVE.into());
            }
            for row in rows {
                let rev = row.get(0);
                let bytes: &[u8] = row.get(2);
                if rev == 0 {
                    opening = Some(self.binding(0).anchor(bytes).map_err(|_| ARCHIVE)?);
                }
                let (game, point) =
                    self.unpack(rev, row.get(1), bytes, opening.as_ref().ok_or(ARCHIVE)?)?;
                if op == "history" {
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
                } else {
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
                                || matches!(
                                    d.kind.as_str(),
                                    "draw" | "credit" | "preference" | "concede"
                                ) {
                                d.kind.clone()
                            } else {
                                String::new()
                            };
                            (d.caption(viewer), kind)
                        })
                        .unwrap_or_default();
                    steps.push((rev, point.at, label, view, kind));
                }
            }
        }
        if op == "history" {
            return Ok(json!({"history":history}));
        }
        playback::reply(op, p, brief, steps)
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
