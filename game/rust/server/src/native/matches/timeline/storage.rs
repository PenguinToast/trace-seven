//! A single write path for local play, automation and imported positions.
//! A seek authenticates a bounded parent chain. A sequential reader holds
//! only the preceding frame, including across SQL page boundaries.
use super::super::{events::Events, store::database};
use super::{
    ARCHIVE, Decision, Frame, ManualMatch, Match, Point, Result, SIDES, Side, Timing, board,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio_postgres::{Row, Transaction};
use trace7_live::manual::MAX_DELTAS;

/// Only historical information that is absent from the game itself.
#[derive(Serialize, Deserialize)]
struct Facts {
    at: u64,
    timing: Timing,
    decision: Option<Decision>,
    events: Events,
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

impl Facts {
    fn project(self, game: &ManualMatch, frame: Frame, mut views: [Value; 2]) -> Point {
        let (actor, kind) = action(self.decision.as_ref());
        for (side, view) in SIDES.into_iter().zip(&mut views) {
            let label = self
                .decision
                .as_ref()
                .map(|d| d.caption(side))
                .unwrap_or_default();
            self.events.project(game, side, actor, kind, label, view);
        }
        Point {
            parent: frame.parent().map_or(-1, |r| r as i32),
            frame,
            timing: self.timing,
            at: self.at,
            decision: self.decision,
            views,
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
        let facts = Facts {
            at: self.activity(),
            timing,
            events: Events::capture(game, actor, kind, previous.map(|p| &p.views), &views),
            decision,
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
        Ok(facts.project(game, frame, views))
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

    pub(super) fn read(&self, frame: Frame, mode: Mode) -> Result<(ManualMatch, Point)> {
        let rev = frame.step() as i32;
        let binding = self.binding(rev);
        let (game, facts): (_, Facts) = match mode {
            Mode::Playback => binding.read_step(&frame),
            Mode::Resume => binding.resume_step(&frame),
        }
        .map_err(|_| ARCHIVE)?;
        if facts.decision.is_none() != (rev == 0) {
            return Err(ARCHIVE.into());
        }
        let point = facts.project(&game, frame, boards(&game));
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
        mut visit: impl FnMut(usize, Frame) -> Result<()>,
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
                base = Some(frame.clone());
                visit(index, frame)?;
                index += 1;
            }
        }
        Ok(())
    }

    pub(in super::super) async fn position(
        &self,
        tx: &Transaction<'_>,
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
                   AND substring(c.frame FROM 1 FOR 4)=$4::bytea
             ) SELECT rev,parent,frame FROM chain ORDER BY depth DESC",
                &[&self.id, &rev, &(MAX_DELTAS as i32), &Frame::DELTA_PREFIX],
            )
            .await
            .map_err(database)?;
        let mut base = None;
        for row in &rows {
            base = Some(self.open(row, base.as_ref())?);
        }
        let (mut game, mut point) = self.read(base.ok_or(ARCHIVE)?, Mode::Resume)?;
        if rev == self.head
            && let Some(pending) = &self.pending_timing
        {
            point.timing = pending.clone();
            point.timing.resume_pending(&mut game)?;
        }
        Ok((game, point))
    }
}
