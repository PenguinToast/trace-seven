//! A single write path for local play, automation and imported positions.
//! A seek authenticates a bounded parent chain. A sequential reader holds
//! only the preceding frame, including across SQL page boundaries.
use super::super::{
    events::{Events, Slots},
    receipts::Anchors,
    store::database,
};
use super::{
    ARCHIVE, Command, Decision, Frame, ManualMatch, Match, Point, Result, SIDES, Side, Timing,
    board,
};
use futures_util::TryStreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio_postgres::{GenericClient, Row, Transaction, types::ToSql};
use trace7_live::manual::{Activity, MAX_DELTAS};

mod cache;
mod totals;

/// A stored action is interpreted against its actual parent, even across
/// a checkpoint or rewind. No offer, label, card reference or board is saved.
#[derive(Serialize, Deserialize)]
pub(super) struct Played<C = Command> {
    by: Side,
    command: C,
    // A queued answer is committed as a pass at this boundary. Never
    // re-evaluate today's automation to decide whether it was disclosed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pass: bool,
}

impl<'a> From<&'a Decision> for Played<&'a Command> {
    fn from(decision: &'a Decision) -> Self {
        Self {
            by: decision.by,
            command: &decision.command,
            pass: matches!(decision.choice, super::Chosen::Pass),
        }
    }
}

impl Played {
    pub(super) fn restore(
        self,
        before: &ManualMatch,
        views: Option<&[Value; 2]>,
        game: &ManualMatch,
    ) -> Decision {
        let resolution = if self.pass {
            super::Resolution::RecordedPass
        } else {
            super::Resolution::RecordedMove
        };
        let mut decision = self.command.materialize(self.by, before, views, resolution);
        decision.evaluate_undo(game, before.trusted_game().disclosure());
        decision
    }
}

#[derive(Serialize, Deserialize)]
struct Facts<C = Command, A = Activity> {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    memory: Option<Box<trace7_ai::Memory>>,
    at: u64,
    timing: Timing,
    decision: Option<Played<C>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    activity: Option<A>,
    /// Only pending funding has consent that must survive a rules upgrade.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    payment: Option<u128>,
    seek: Offsets,
}

/// Prefix sums and live parent references, scoped to this authenticated
/// branch. A random seek never needs to scan back to an interrupted play.
#[derive(Serialize, Deserialize)]
struct Offsets {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    observers: Option<Box<super::observers::Cursors>>,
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

fn payment_guard(game: &ManualMatch) -> Option<u128> {
    let g = game.trusted_game();
    let action = g.funding.as_ref()?.committed_action()?;
    let mut digest = sha2::Sha256::default();
    // Same named terms as ordinary clicks, including the physical
    // activation source. Never hash the order of the surrounding menu.
    use sha2::Digest;
    trace7_live::manual::write_offer(g, action, &mut digest);
    Some(u128::from_be_bytes(
        digest.finalize()[..16].try_into().unwrap(),
    ))
}

fn boards(game: &ManualMatch) -> [Value; 2] {
    SIDES.map(|s| board::view(game, s))
}

impl Point {
    fn project(
        &mut self,
        game: &ManualMatch,
        events: Events<'_>,
        previous: Option<Box<super::observers::Cursors>>,
    ) {
        let mut sparse = previous.is_some();
        let (actor, kind) = action(self.decision.as_ref());
        for (side, view) in SIDES.into_iter().zip(&mut self.views) {
            let i = side as usize;
            let projected = events.project(game, side, actor, kind, view);
            self.anchors[i] = projected.anchors;
            self.masked[i] = projected.masked;
            self.resources[i] = projected.resources;
            sparse |= projected.sparse;
        }
        if sparse {
            self.observers = Some(super::observers::project(
                game,
                events,
                actor,
                kind,
                &self.views,
                previous,
            ));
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
        previous: Option<(&Point, &Slots)>,
        timing: Timing,
    ) -> Result<Point> {
        let base = previous.map(|(p, _)| &p.frame);
        if !valid_link(self.head, parent)
            || parent != base.map_or(-1, |f| f.step() as i32)
            || decision.is_none() != (self.head == 0)
        {
            return Err(ARCHIVE.into());
        }
        let views = boards(game);
        let activity = game.trusted_game().activity();
        let mut events = Events::capture(game);
        if let Some((parent, slots)) = previous {
            events.bind_slots(slots);
            events.offsets(&parent.views);
            events.anchors.clone_from(&parent.anchors);
        }
        let at = self.activity();
        let facts = Facts {
            memory: previous.and_then(|(p, _)| p.memory.clone()),
            at,
            timing: timing.clone(),
            decision: decision.as_ref().map(Played::from),
            activity: (!activity.is_empty()).then_some(activity),
            payment: payment_guard(game),
            seek: Offsets {
                observers: previous
                    .and_then(|(p, _)| p.observers.as_deref().map(super::observers::cursors)),
                logs: events.log,
                events: events.counts,
                anchors: events.anchors.clone(),
            },
        };
        let binding = self.binding(self.head);
        let save = || binding.save_step(game, &facts, base);
        #[cfg(test)]
        let save = || {
            super::tests::PATCH_LIMIT
                .try_with(|limit| binding.save_periodic_step(game, &facts, base, *limit))
                .unwrap_or_else(|_| save())
        };
        let (bytes, frame) = save().map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO native_steps(id,rev,parent,frame) VALUES($1,$2,$3,$4)",
            &[&self.id, &self.head, &parent, &bytes],
        )
        .await
        .map_err(database)?;
        cache::remember(self, &frame, base);
        let observers = facts.seek.observers;
        let mut point = Point {
            memory: facts.memory,
            masked: Default::default(),
            observers: None,
            resources: Default::default(),
            anchors: Default::default(),
            frame,
            parent,
            at,
            timing,
            decision,
            views,
        };
        point.project(game, events, observers);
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
        if matches!(mode, Mode::Resume) && facts.payment != payment_guard(&game) {
            return Err(ARCHIVE.into());
        }
        let cold;
        let prior = if let Some(base) = base {
            if let Some((previous, point)) = cached.filter(|(_, p)| p.frame.step() == base.step()) {
                Some((previous, Some(&point.views)))
            } else {
                let (previous, _): (_, serde::de::IgnoredAny) = self
                    .binding(base.step() as i32)
                    .read_step(base)
                    .map_err(|_| ARCHIVE)?;
                cold = previous;
                Some((&cold, None))
            }
        } else {
            None
        };
        let decision = match (facts.decision, prior) {
            (None, None) if rev == 0 => None,
            (Some(played), Some((before, views))) if rev > 0 => {
                Some(played.restore(before, views, &game))
            }
            _ => return Err(ARCHIVE.into()),
        };
        let views = boards(&game);
        let activity = facts.activity.unwrap_or_default();
        let mut events = Events::derive(&game, &activity);
        if let Some((before, _)) = prior {
            events.bind_previous(before);
        }
        events.log = facts.seek.logs;
        events.counts = facts.seek.events;
        events.anchors = facts.seek.anchors;
        let mut point = Point {
            memory: facts.memory,
            masked: Default::default(),
            observers: None,
            resources: Default::default(),
            anchors: Default::default(),
            parent: frame.parent().map_or(-1, |id| id as i32),
            frame,
            timing: facts.timing,
            at: facts.at,
            decision,
            views,
        };
        point.project(&game, events, facts.seek.observers);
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
              WHERE s.id=$1 AND p.parent>=0 AND p.parent<p.rev)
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
        for chunk in path.chunks(256) {
            let ids: Vec<i32> = chunk.iter().map(|p| p.0).collect();
            let params: [&(dyn ToSql + Sync); 3] =
                [&self.id, &ids, &(Frame::MAX_ENCODED_BYTES as i32)];
            let rows = tx
                .query_raw(
                    "SELECT rev,parent,frame FROM native_steps
                 WHERE id=$1 AND rev=ANY($2) AND octet_length(frame)<=$3 ORDER BY rev",
                    params,
                )
                .await
                .map_err(database)?;
            tokio::pin!(rows);
            while let Some(row) = rows.try_next().await.map_err(database)? {
                let frame = self.open(&row, base.as_ref())?;
                let parent = base.as_ref().map(Frame::step);
                if frame.parent() != parent
                    || path.get(index)
                        != Some(&(frame.step() as i32, parent.map_or(-1, |s| s as i32)))
                {
                    return Err(ARCHIVE.into());
                }
                visit(index, frame.clone(), base.as_ref())?;
                base = Some(frame);
                index += 1;
            }
        }
        if index != path.len() {
            return Err(ARCHIVE.into());
        }
        Ok(())
    }

    /// Fetch the signed chain in application order, streaming the rows so
    /// even a long branch needs only the last two materialized positions.
    /// For a full record we also need its parent to project the decision.
    /// The prefix is a routing hint only. A missing or truncated chain fails
    /// the codec's base checks or the final logical parent check in read().
    async fn load_pair(&self, tx: &(impl GenericClient + Sync), rev: i32) -> Result<cache::Pair> {
        let params: [&(dyn ToSql + Sync); 5] = [
            &self.id,
            &rev,
            &(MAX_DELTAS as i32 + 1),
            &Frame::DELTA_PREFIX,
            &(Frame::MAX_ENCODED_BYTES as i32),
        ];
        let rows = tx
            .query_raw(
                "WITH RECURSIVE chain(rev,parent,frame,depth) AS (
                 SELECT rev,parent,frame,0 FROM native_steps
                  WHERE id=$1 AND rev=$2 AND octet_length(frame)<=$5
                 UNION ALL
                 SELECT s.rev,s.parent,s.frame,c.depth+1
                 FROM chain c JOIN native_steps s ON s.id=$1 AND s.rev=c.parent
                 WHERE c.parent>=0 AND c.parent<c.rev AND c.depth<$3
                   AND (c.depth=0 OR substring(c.frame FROM 1 FOR 4)=$4::bytea)
                   AND octet_length(s.frame)<=$5
             ) SELECT rev,parent,frame FROM chain ORDER BY depth DESC",
                params,
            )
            .await
            .map_err(database)?;
        tokio::pin!(rows);
        let mut base: Option<Frame> = None;
        while let Some(row) = rows.try_next().await.map_err(database)? {
            let frame = self.open(&row, base.as_ref())?;
            if let Some(prior) = &base
                && frame.parent() != Some(prior.step())
            {
                return Err(ARCHIVE.into());
            }
            if frame.step() as i32 == rev {
                if rows.try_next().await.map_err(database)?.is_some() {
                    return Err(ARCHIVE.into());
                }
                return Ok(cache::Pair {
                    frame,
                    parent: base,
                });
            }
            base = Some(frame);
        }
        Err(ARCHIVE.into())
    }

    pub(in super::super) async fn position(
        &self,
        tx: &(impl GenericClient + Sync),
        rev: i32,
    ) -> Result<(ManualMatch, Point)> {
        self.restore_position(tx, rev, true).await
    }

    /// Traversing a branch is read-only. An obsolete pending payment
    /// may block playing forward, but never hides a historical decision.
    pub(in super::super) async fn historical_point(
        &self,
        tx: &(impl GenericClient + Sync),
        rev: i32,
    ) -> Result<Point> {
        let cache::Pair { frame, parent } = self.load_pair(tx, rev).await?;
        let (_, point) = self.read(frame, parent.as_ref(), None, Mode::Playback)?;
        Ok(point)
    }

    #[cfg(test)]
    pub(super) async fn cold_position(
        &self,
        tx: &(impl GenericClient + Sync),
        rev: i32,
    ) -> Result<(ManualMatch, Point)> {
        self.restore_position(tx, rev, false).await
    }

    async fn restore_position(
        &self,
        tx: &(impl GenericClient + Sync),
        rev: i32,
        use_cache: bool,
    ) -> Result<(ManualMatch, Point)> {
        #[cfg(feature = "native-metrics")]
        let restore = crate::native::metrics::observe::Restore::new();
        let cached = if use_cache {
            cache::load(self, tx, rev).await?
        } else {
            None
        };
        let warm = cached.is_some();
        let cache::Pair { frame, parent } = match cached {
            Some(pair) => pair,
            None => self.load_pair(tx, rev).await?,
        };
        let (mut game, mut point) = self.read(frame, parent.as_ref(), None, Mode::Resume)?;
        if use_cache && !warm {
            cache::remember(self, &point.frame, parent.as_ref());
        }
        if rev == self.head
            && let Some(pending) = &self.pending_timing
        {
            point.timing = pending.clone();
            point.timing.resume_pending(&mut game)?;
        }
        #[cfg(feature = "native-metrics")]
        if warm {
            restore.warm();
        } else {
            restore.success();
        }
        Ok((game, point))
    }
}
