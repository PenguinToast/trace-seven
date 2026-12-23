//! A single write path for local play, automation and imported positions.
//! A seek authenticates a bounded parent chain. A sequential reader holds
//! only the preceding frame, including across SQL page boundaries.
use super::super::{events::Events, receipts::Anchors, store::database};
use super::{
    ARCHIVE, Command, Decision, Frame, ManualMatch, Match, Point, Result, SIDES, Side, Timing,
    board,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio_postgres::{Row, Transaction};
use trace7_live::manual::{Activity, MAX_DELTAS};

mod totals;

/// A stored action is interpreted against its actual parent, even across
/// a checkpoint or rewind. No offer, label, card reference or board is saved.
#[derive(Serialize, Deserialize)]
struct Played<C = Command> {
    by: Side,
    command: C,
}

#[derive(Serialize, Deserialize)]
struct Facts<C = Command, A = Activity> {
    at: u64,
    timing: Timing,
    decision: Option<Played<C>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    activity: Option<A>,
    seek: Offsets,
}

/// Prefix sums and live parent references, scoped to this authenticated
/// branch. A random seek never needs to scan back to an interrupted play.
#[derive(Serialize, Deserialize)]
struct Offsets {
    logs: [u64; 2],
    events: [u64; 2],
    #[serde(default, skip_serializing_if = "Anchors::empty")]
    anchors: [Anchors; 2],
}

pub(super) enum Mode {
    Playback,
    Resume,
}

fn action(decision: Option<&Decision>) -> (Side, &str) {
    decision.map_or((Side::Corp, "opening"), |d| (d.by, d.kind()))
}

fn boards(game: &ManualMatch) -> [Value; 2] {
    SIDES.map(|s| board::view(game, s))
}

impl Point {
    fn project(&mut self, game: &ManualMatch, events: Events) {
        let (actor, kind) = action(self.decision.as_ref());
        for (side, view) in SIDES.into_iter().zip(&mut self.views) {
            let caption = self
                .decision
                .as_ref()
                .map(|d| d.caption(side))
                .unwrap_or_default();
            self.anchors[side as usize] = events.project(game, side, actor, kind, caption, view);
        }
    }
}

fn valid_link(rev: i32, parent: i32) -> bool {
    (rev == 0 && parent == -1) || (parent >= 0 && parent < rev)
}

impl Match {
    pub(in super::super) async fn record(
        &self,
        tx: &Transaction<'_>,
        game: &ManualMatch,
        parent: i32,
        decision: Option<Decision>,
        previous: Option<&Point>,
        timing: Timing,
    ) -> Result<Point> {
        let base = previous.map(|p| &p.frame);
        if !valid_link(self.head, parent)
            || parent != base.map_or(-1, |f| f.step() as i32)
            || decision.is_none() != (self.head == 0)
        {
            return Err(ARCHIVE.into());
        }
        let views = boards(game);
        let (actor, kind) = action(decision.as_ref());
        let activity = game.trusted_game().activity();
        let mut events = Events::derive(
            game,
            actor,
            kind,
            previous.map(|p| &p.views),
            &views,
            activity,
        );
        if let Some(parent) = previous {
            events.anchors.clone_from(&parent.anchors);
        }
        let at = self.activity();
        let facts = Facts {
            at,
            timing: timing.clone(),
            decision: decision.as_ref().map(|d| Played {
                by: d.by,
                command: &d.command,
            }),
            activity: (!activity.is_empty()).then_some(activity),
            seek: Offsets {
                logs: events.log,
                events: events.counts,
                anchors: events.anchors.clone(),
            },
        };
        let (bytes, frame) = self
            .binding(self.head)
            .save_step(game, &facts, base)
            .map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO native_steps(id,rev,parent,frame) VALUES($1,$2,$3,$4)",
            &[&self.id, &self.head, &parent, &bytes],
        )
        .await
        .map_err(database)?;
        let mut point = Point {
            anchors: Default::default(),
            frame,
            parent,
            at,
            timing,
            decision,
            views,
        };
        point.project(game, events);
        Ok(point)
    }

    pub(super) fn open(&self, row: &Row, base: Option<&Frame>) -> Result<Frame> {
        let rev = row.get(0);
        let parent = row.get(1);
        let bytes: &[u8] = row.get(2);
        if !valid_link(rev, parent) {
            return Err(ARCHIVE.into());
        }
        let frame = self
            .binding(rev)
            .open_step(bytes, base)
            .map_err(|_| ARCHIVE)?;
        if frame.parent() != u32::try_from(parent).ok() {
            return Err(ARCHIVE.into());
        }
        Ok(frame)
    }

    /// Reuse a just-projected predecessor for streaming reads. A cold seek
    /// only decodes two games. No historical command is ever executed.
    pub(super) fn read(
        &self,
        frame: Frame,
        base: Option<&Frame>,
        cached: Option<&(ManualMatch, Point)>,
        mode: Mode,
    ) -> Result<(ManualMatch, Point)> {
        let rev = frame.step() as i32;
        if base.map(Frame::step) != frame.parent() {
            return Err(ARCHIVE.into());
        }
        let binding = self.binding(rev);
        let (game, facts): (_, Facts) = match mode {
            Mode::Playback => binding.read_step(&frame),
            Mode::Resume => binding.resume_step(&frame),
        }
        .map_err(|_| ARCHIVE)?;
        let cold;
        let prior = if let Some(base) = base {
            if let Some((previous, point)) = cached.filter(|(_, p)| p.frame.step() == base.step()) {
                Some((previous, &point.views))
            } else {
                let (previous, _): (_, serde::de::IgnoredAny) = self
                    .binding(base.step() as i32)
                    .read_step(base)
                    .map_err(|_| ARCHIVE)?;
                cold = (boards(&previous), previous);
                Some((&cold.1, &cold.0))
            }
        } else {
            None
        };
        let decision = match (facts.decision, prior) {
            (None, None) if rev == 0 => None,
            (Some(played), Some((before, views))) if rev > 0 => {
                let state = before.trusted_game();
                let mut decision = played.command.describe(played.by, before, views, None)?;
                decision.finish(&game, state.random_index, state.player(played.by).credits);
                Some(decision)
            }
            _ => return Err(ARCHIVE.into()),
        };
        let (actor, kind) = action(decision.as_ref());
        let views = boards(&game);
        let mut events = Events::derive(
            &game,
            actor,
            kind,
            prior.map(|(_, v)| v),
            &views,
            &facts.activity.unwrap_or_default(),
        );
        events.log = facts.seek.logs;
        events.counts = facts.seek.events;
        events.anchors = facts.seek.anchors;
        let mut point = Point {
            anchors: Default::default(),
            parent: frame.parent().map_or(-1, |id| id as i32),
            frame,
            timing: facts.timing,
            at: facts.at,
            decision,
            views,
        };
        point.project(&game, events);
        Ok((game, point))
    }

    pub(super) async fn branch(&self, tx: &Transaction<'_>) -> Result<Vec<(i32, i32)>> {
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

    /// Verify every edge of this branch, including across independent
    /// checkpoints and page boundaries, before publishing any result.
    pub(super) async fn visit_branch(
        &self,
        tx: &Transaction<'_>,
        path: &[(i32, i32)],
        mut visit: impl FnMut(usize, Frame, Option<&Frame>) -> Result<()>,
    ) -> Result<()> {
        let mut base: Option<Frame> = None;
        let mut index = 0;
        for chunk in path.chunks(64) {
            let ids: Vec<i32> = chunk.iter().map(|p| p.0).collect();
            let rows = tx.query(
                "SELECT rev,parent,frame FROM native_steps WHERE id=$1 AND rev=ANY($2) ORDER BY rev",
                &[&self.id, &ids],
            ).await.map_err(database)?;
            if rows.len() != ids.len() {
                return Err(ARCHIVE.into());
            }
            for row in rows {
                let frame = self.open(&row, base.as_ref())?;
                let parent = base.as_ref().map(Frame::step);
                if frame.parent() != parent
                    || path[index] != (frame.step() as i32, parent.map_or(-1, |s| s as i32))
                {
                    return Err(ARCHIVE.into());
                }
                visit(index, frame.clone(), base.as_ref())?;
                base = Some(frame);
                index += 1;
            }
        }
        Ok(())
    }

    pub(in super::super) async fn position(
        &self,
        tx: &(impl tokio_postgres::GenericClient + Sync),
        rev: i32,
    ) -> Result<(ManualMatch, Point)> {
        // The prefix is a hint for the query only. The codec separately
        // checks each signature, scope, revision and link before decoding.
        let rows = tx
            .query(
                "WITH RECURSIVE chain(rev,parent,frame,depth) AS (
                 SELECT rev,parent,frame,0 FROM native_steps WHERE id=$1 AND rev=$2
                 UNION ALL
                 SELECT s.rev,s.parent,s.frame,c.depth+1
                 FROM chain c JOIN native_steps s ON s.id=$1 AND s.rev=c.parent
                 WHERE c.parent>=0 AND c.parent<c.rev AND c.depth<$3
                   AND (c.depth=0 OR substring(c.frame FROM 1 FOR 4)=$4::bytea)
             ) SELECT rev,parent,frame FROM chain ORDER BY depth DESC",
                &[
                    &self.id,
                    &rev,
                    &(MAX_DELTAS as i32 + 1),
                    &Frame::DELTA_PREFIX,
                ],
            )
            .await
            .map_err(database)?;
        // At a full checkpoint also fetch its parent and, when necessary,
        // the bounded patch chain that authenticates that parent.
        let (head, parents) = rows.split_last().ok_or(ARCHIVE)?;
        let mut base = None;
        for row in parents {
            base = Some(self.open(row, base.as_ref())?);
        }
        let frame = self.open(head, base.as_ref())?;
        let (mut game, mut point) = self.read(frame, base.as_ref(), None, Mode::Resume)?;
        if rev == self.head
            && let Some(pending) = &self.pending_timing
        {
            point.timing = pending.clone();
            point.timing.resume_pending(&mut game)?;
        }
        Ok((game, point))
    }
}
