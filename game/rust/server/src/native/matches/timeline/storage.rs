//! A single write path for local play and automation.
//! A seek authenticates a bounded parent chain. A sequential reader holds
//! only the preceding frame, including across SQL page boundaries.
use super::super::{
    delivery::Player,
    events::{Events, Slots},
    receipts::Anchors,
    store::database,
};
use super::{
    ARCHIVE, Command, Decision, Frame, ManualMatch, Match, Point, Result, SIDES, Side, Timing,
    board,
};
use crate::native::spans::Span;
use futures_util::TryStreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio_postgres::{
    GenericClient, Row, Transaction,
    types::{ToSql, Type},
};
use trace7_live::manual::{Activity, DecisionMode as Mode, Failure, MAX_DELTAS};

mod cache;
#[cfg(test)]
mod payment_tests;
pub(crate) mod preflight;
mod reports;
mod seat;
pub(super) use seat::SeatReader;
mod totals;
pub(super) use totals::Progress;

/// A bad recording blocks one game during preflight. A failed query prevents
/// checking any further games. The live API still uses a safe public message.
#[derive(Debug)]
pub(super) enum BranchError {
    Database(tokio_postgres::Error),
    Invalid(String),
}

impl From<tokio_postgres::Error> for BranchError {
    fn from(error: tokio_postgres::Error) -> Self {
        Self::Database(error)
    }
}

impl From<BranchError> for String {
    fn from(error: BranchError) -> Self {
        match error {
            BranchError::Database(error) => database(error),
            BranchError::Invalid(reason) => reason,
        }
    }
}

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
    // Recording provenance only. Rebuilding a menu always uses current rules.
    #[serde(rename = "v", default, skip_serializing_if = "Option::is_none")]
    release: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at: Option<u64>,
    timing: Timing,
    decision: Option<Played<C>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    activity: Option<A>,
    /// Only pending funding has consent that must survive a rules upgrade.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    payment: Option<PaymentGuard>,
    seek: Offsets,
}

/// Prefix sums and live parent references, scoped to this authenticated
/// branch. A random seek never needs to scan back to an interrupted play.
#[derive(Serialize, Deserialize, Default)]
struct Offsets {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    observers: Option<Box<super::observers::Cursors>>,
    logs: [u64; 2],
    events: [u64; 2],
    #[serde(default, skip_serializing_if = "Anchors::empty")]
    anchors: [Anchors; 2],
}

impl Offsets {
    /// A seek may begin in the middle of a branch. Once the parent has
    /// been rendered, take all subsequent cursors from that rendering.
    /// A new caption or a different audience split may change its length.
    fn after(point: &Point) -> Self {
        Self {
            observers: point.observers.as_deref().map(super::observers::cursors),
            logs: point.cursors.map(|cursor| cursor.logs),
            events: point.cursors.map(|cursor| cursor.events),
            anchors: point.anchors.clone(),
        }
    }
    fn apply(&self, events: &mut Events<'_>) {
        events.log = self.logs;
        events.counts = self.events;
        events.anchors.clone_from(&self.anchors);
    }
}

/// Only a bound player can receive a concession-only head. Rewinds, bots
/// and release preflight require a live continuation. Historical readers
/// bypass continuation binding and have neither right.
pub(in super::super) enum Head {
    Current(ManualMatch, Point),
    RetiredHeist(ManualMatch, Point),
}

impl Head {
    fn current(self) -> Result<(ManualMatch, Point)> {
        match self {
            Self::Current(game, point) => Ok((game, point)),
            Self::RetiredHeist(..) => Err(ARCHIVE.into()),
        }
    }
}

impl Player<'_> {
    pub(in super::super) async fn head(self, tx: &Transaction<'_>) -> Result<Head> {
        let table = self.table();
        table
            .restore_position(tx, table.head, true, Some(self.seat()))
            .await
    }
}

fn action(decision: Option<&Decision>) -> (Side, &str) {
    decision.map_or((Side::Corp, "opening"), |d| (d.by, d.kind()))
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct PaymentGuard {
    version: u8,
    digest: u128,
}

fn payment_guard(game: &ManualMatch) -> Result<Option<PaymentGuard>> {
    if game.trusted_game().requires_payment_v2() {
        let guard = payment_guard_for(game, 2).ok_or(ARCHIVE)?;
        return Ok(Some(guard));
    }
    Ok(payment_guard_for(game, 1))
}

fn payment_guard_for(game: &ManualMatch, version: u8) -> Option<PaymentGuard> {
    use sha2::Digest;
    let mut digest = sha2::Sha256::default();
    match version {
        1 => game.write_payment_v1(&mut digest)?,
        2 => game.write_payment_v2(&mut digest)?,
        _ => return None,
    }
    Some(PaymentGuard {
        version,
        digest: u128::from_be_bytes(digest.finalize()[..16].try_into().unwrap()),
    })
}

fn boards(game: &ManualMatch) -> ([Value; 2], trace7_archive::CentralAliases) {
    let (runner, aliases) =
        trace7_live::manual::view::seat_board(game.trusted_game(), Side::Runner, None).into_parts();
    ([board::view(game, Side::Corp), runner], aliases)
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
            self.cursors[i] = projected.cursor;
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
        // Keep exact activity for timeouts. The public record has only
        // second precision and never dates a private timing preference.
        let at = (!decision
            .as_ref()
            .is_some_and(|d| matches!(d.command, Command::Preference(_))))
        .then(|| self.activity() / 1000 * 1000);
        let release = crate::native::releases::number().map_err(|_| ARCHIVE)?;
        let base = previous.map(|(p, _)| &p.frame);
        if !valid_link(self.head, parent)
            || parent != base.map_or(-1, |f| f.step() as i32)
            || decision.is_none() != (self.head == 0)
        {
            return Err(ARCHIVE.into());
        }
        let (views, aliases) = Span::PROJECT.sync(|| boards(game));
        let activity = game.trusted_game().activity();
        let mut events = Events::capture(game);
        let seek = previous
            .map(|(parent, slots)| {
                events.bind_slots(slots);
                Offsets::after(parent)
            })
            .unwrap_or_default();
        seek.apply(&mut events);
        let facts = Facts {
            release: (release != 0).then_some(release),
            memory: previous.and_then(|(p, _)| p.memory.clone()),
            at,
            timing: timing.clone(),
            decision: decision.as_ref().map(Played::from),
            activity: (!activity.is_empty()).then_some(activity),
            payment: payment_guard(game)?,
            seek,
        };
        let binding = self.binding(self.head);
        let save = || binding.save_step(game, &facts, base);
        #[cfg(test)]
        let save = || {
            super::tests::PATCH_LIMIT
                .try_with(|limit| binding.save_periodic_step(game, &facts, base, *limit))
                .unwrap_or_else(|_| save())
        };
        let (bytes, frame) = Span::ENCODE.sync_result(save).map_err(|e| e.to_string())?;
        Span::SAVE
            .run(tx.execute(
                "INSERT INTO native_steps(id,rev,parent,frame) VALUES($1,$2,$3,$4)",
                &[&self.id, &self.head, &parent, &bytes],
            ))
            .await
            .map_err(database)?;
        let progress = Progress::record(
            previous.and_then(|(prior, _)| prior.progress),
            game.trusted_game(),
            &facts,
        );
        cache::remember(self, &frame, base, progress);
        let observers = facts.seek.observers;
        let mut point = Point {
            source: game.projection_source(),
            progress,
            review: None,
            memory: facts.memory,
            masked: Default::default(),
            observers: None,
            resources: Default::default(),
            cursors: Default::default(),
            anchors: Default::default(),
            frame,
            parent,
            at,
            timing,
            decision,
            views,
            aliases,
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

    // Keep a missing proof or inconsistent summary distinct from an old
    // continuation. Preflight and live reads use the same classification.
    fn decode(
        &self,
        frame: &Frame,
        mode: Mode,
    ) -> std::result::Result<(ManualMatch, Facts), Failure> {
        let rev = frame.step() as i32;
        let (game, facts): (_, Facts) = self.binding(rev).load_step(frame, mode)?;
        // The summary may be read independently for profiles and rematches.
        // It cannot override the outcome sealed into this branch's head.
        if rev == self.head && game.trusted_game().result() != self.winner
            || facts.decision.is_none() != (rev == 0)
        {
            return Err(Failure::Corrupt);
        }
        // V1 still defines which families require evidence. Verify the
        // recorded version only. Never retry a stale v2 as a weaker v1.
        // A retired price is different from a missing proof, even if the
        // continuation itself also failed to bind.
        match (mode, &facts.payment) {
            (Mode::Playback, _) => {}
            (_, None) if game.trusted_game().payment_v1().is_some() => {
                return Err(Failure::Corrupt);
            }
            (Mode::Resume, Some(guard))
                if facts.payment != payment_guard_for(&game, guard.version) =>
            {
                return Err(Failure::Unsupported);
            }
            _ => {}
        }
        Ok((game, facts))
    }

    fn playback(&self, frame: &Frame) -> Result<(ManualMatch, Facts)> {
        self.decode(frame, Mode::Playback)
            .map_err(|_| ARCHIVE.into())
    }

    pub(super) fn check_playback(&self, frame: &Frame) -> Result<()> {
        self.playback(frame).map(|_| ())
    }

    /// Every reader binds a decision and its journal to the same authenticated
    /// predecessor. A page can start in the middle of a branch, in which case
    /// the first decision needs a cold read of its parent.
    fn transition<'a>(
        &self,
        frame: &Frame,
        base: Option<&Frame>,
        cached: Option<(&ManualMatch, Option<&[Value; 2]>)>,
        game: &ManualMatch,
        played: Option<Played>,
        activity: &'a Activity,
    ) -> Result<(Option<Decision>, Events<'a>)> {
        if base.map(Frame::step) != frame.parent() {
            return Err(ARCHIVE.into());
        }
        let cold;
        let mut events = Events::derive(game, activity);
        let decision = match (played, base) {
            (None, None) if frame.step() == 0 => None,
            (Some(played), Some(base)) if frame.step() > 0 => {
                let (before, views) = if let Some(prior) = cached {
                    prior
                } else {
                    (cold, _) = self
                        .binding(base.step() as i32)
                        .read_step::<serde::de::IgnoredAny>(base)
                        .map_err(|_| ARCHIVE)?;
                    (&cold, None)
                };
                events.bind_previous(before);
                Some(played.restore(before, views, game))
            }
            _ => return Err(ARCHIVE.into()),
        };
        Ok((decision, events))
    }

    /// Reuse a just-projected predecessor for streaming reads. A cold seek
    /// only decodes two games. No historical command is ever executed.
    pub(super) fn read(
        &self,
        frame: Frame,
        base: Option<&Frame>,
        cached: Option<&(ManualMatch, Point)>,
    ) -> Result<(ManualMatch, Point)> {
        let decoded = self.playback(&frame)?;
        self.project_position(frame, base, cached, decoded)
    }

    fn project_position(
        &self,
        frame: Frame,
        base: Option<&Frame>,
        cached: Option<&(ManualMatch, Point)>,
        (game, facts): (ManualMatch, Facts),
    ) -> Result<(ManualMatch, Point)> {
        let cached = cached.filter(|(_, point)| frame.parent() == Some(point.frame.step()));
        let prior = cached.map(|(before, point)| (before, Some(&point.views)));
        let activity = facts.activity.unwrap_or_default();
        let (decision, mut events) =
            self.transition(&frame, base, prior, &game, facts.decision, &activity)?;
        let (views, aliases) = boards(&game);
        let seek = cached.map_or(facts.seek, |(_, parent)| Offsets::after(parent));
        seek.apply(&mut events);
        let mut point = Point {
            source: game.projection_source(),
            progress: None,
            review: None,
            memory: facts.memory,
            masked: Default::default(),
            observers: None,
            resources: Default::default(),
            cursors: Default::default(),
            anchors: Default::default(),
            parent: frame.parent().map_or(-1, |id| id as i32),
            frame,
            timing: facts.timing,
            at: facts.at,
            decision,
            views,
            aliases,
        };
        point.project(&game, events, seek.observers);
        Ok((game, point))
    }

    pub(super) async fn branch(&self, tx: &Transaction<'_>) -> Result<Vec<(i32, i32)>> {
        self.branch_at(tx, self.head).await.map_err(Into::into)
    }

    /// Follow only the requested ancestry. A report may authorize a discarded
    /// head. It must not replace the active head or its sealed result check.
    pub(super) async fn branch_at(
        &self,
        tx: &Transaction<'_>,
        head: i32,
    ) -> std::result::Result<Vec<(i32, i32)>, BranchError> {
        // One ordered index range instead of a recursive lookup per step.
        // Only read link metadata here. A fork may leave arbitrarily many
        // unselected rows, so stream them and retain just the requested path.
        Span::TIMELINE
            .run(async {
                let params: [(&(dyn ToSql + Sync), Type); 2] =
                    [(&self.id, Type::TEXT), (&head, Type::INT4)];
                let rows = tx
                    .query_typed_raw(
                        "SELECT rev,parent FROM native_steps
                 WHERE id=$1 AND rev BETWEEN 0 AND $2 ORDER BY rev DESC",
                        params,
                    )
                    .await?;
                tokio::pin!(rows);
                let mut path = Vec::new();
                let mut expected = head;
                while let Some(row) = rows.try_next().await? {
                    let rev: i32 = row.get(0);
                    if rev > expected {
                        continue;
                    }
                    let parent = row.get(1);
                    if rev != expected || !valid_link(rev, parent) {
                        return Err(BranchError::Invalid(ARCHIVE.into()));
                    }
                    path.push((rev, parent));
                    expected = parent;
                }
                if path.last() != Some(&(0, -1)) {
                    return Err(BranchError::Invalid(ARCHIVE.into()));
                }
                path.reverse();
                Ok(path)
            })
            .await
    }

    /// Verify every edge of this branch, including across independent
    /// checkpoints and page boundaries, before publishing any result.
    pub(super) async fn visit_branch(
        &self,
        tx: &Transaction<'_>,
        path: &[(i32, i32)],
        mut visit: impl FnMut(usize, Frame, Option<&Frame>) -> Result<()>,
    ) -> std::result::Result<(), BranchError> {
        let mut base: Option<Frame> = None;
        let mut index = 0;
        let mut slice = crate::native::archive::Slice::start();
        for chunk in path.chunks(256) {
            let ids: Vec<i32> = chunk.iter().map(|p| p.0).collect();
            let params: [(&(dyn ToSql + Sync), Type); 3] = [
                (&self.id, Type::TEXT),
                (&ids, Type::INT4_ARRAY),
                (&(Frame::MAX_ENCODED_BYTES as i32), Type::INT4),
            ];
            let rows = Span::REPLAY
                .run(tx.query_typed_raw(
                    "SELECT rev,parent,frame FROM native_steps
                 WHERE id=$1 AND rev=ANY($2) AND octet_length(frame)<=$3 ORDER BY rev",
                    params,
                ))
                .await?;
            tokio::pin!(rows);
            // The server streams each page. Expansion includes waiting for
            // successive rows and verifying their parent links.
            Span::EXPAND
                .run(async {
                    while let Some(row) = rows.try_next().await? {
                        let frame = self
                            .open(&row, base.as_ref())
                            .map_err(BranchError::Invalid)?;
                        let parent = base.as_ref().map(Frame::step);
                        if frame.parent() != parent
                            || path.get(index)
                                != Some(&(frame.step() as i32, parent.map_or(-1, |s| s as i32)))
                        {
                            return Err(BranchError::Invalid(ARCHIVE.into()));
                        }
                        visit(index, frame.clone(), base.as_ref()).map_err(BranchError::Invalid)?;
                        base = Some(frame);
                        index += 1;
                        slice.checkpoint().await;
                    }
                    Ok::<(), BranchError>(())
                })
                .await?;
        }
        if index != path.len() {
            return Err(BranchError::Invalid(ARCHIVE.into()));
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
        let mut slice = crate::native::archive::Slice::start();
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
                    progress: cache::inherited_progress(self, rev, &row),
                });
            }
            base = Some(frame);
            slice.checkpoint().await;
        }
        Err(ARCHIVE.into())
    }

    pub(in super::super) async fn position(
        &self,
        tx: &(impl GenericClient + Sync),
        rev: i32,
    ) -> Result<(ManualMatch, Point)> {
        self.restore_position(tx, rev, true, None).await?.current()
    }

    /// Classify the continuation once, before any projection or timing work.
    /// Binding a continuation can change its game before failing. In that
    /// case use the pristine, already authenticated bytes for the recording.
    fn recover(&self, frame: Frame, parent: Option<&Frame>, player: Option<Side>) -> Result<Head> {
        match self.decode(&frame, Mode::Resume) {
            Ok(decoded) => {
                let (game, point) = self.project_position(frame, parent, None, decoded)?;
                Ok(Head::Current(game, point))
            }
            Err(Failure::Unsupported)
                if player == Some(Side::Runner)
                    && self.is_heist()
                    && self.winner.is_none()
                    && frame.step() as i32 == self.head =>
            {
                let decoded = self
                    .decode(&frame, Mode::ConcedeOnly(Side::Runner))
                    .map_err(|_| ARCHIVE)?;
                if decoded.0.trusted_game().heist.is_none()
                    || decoded.0.trusted_game().is_finished()
                {
                    return Err(ARCHIVE.into());
                }
                let (game, point) = self.project_position(frame, parent, None, decoded)?;
                Ok(Head::RetiredHeist(game, point))
            }
            Err(_) => Err(ARCHIVE.into()),
        }
    }

    /// An open vote references an authenticated edge. Both seat captions
    /// and its public pre-move context can be rebuilt without applying it.
    pub(in super::super) async fn rewind_review(
        &self,
        tx: &(impl GenericClient + Sync),
    ) -> Result<Option<Box<super::Review>>> {
        let Some(vote) = &self.rewind else {
            return Ok(None);
        };
        let cache::Pair { frame, parent, .. } =
            Span::REPLAY.run(self.load_pair(tx, vote.first)).await?;
        let base = parent
            .as_ref()
            .filter(|p| p.step() as i32 == vote.to)
            .ok_or(ARCHIVE)?;
        let (before, _): (_, serde::de::IgnoredAny) =
            self.binding(vote.to).read_step(base).map_err(|_| ARCHIVE)?;
        let (_, point) = self.read(frame, Some(base), None)?;
        Ok(Some(Box::new(super::Review::new(&before, &point)?)))
    }

    /// Traversing a branch is read-only. An obsolete pending payment
    /// may block playing forward, but never hides a historical decision.
    pub(in super::super) async fn historical_point(
        &self,
        tx: &(impl GenericClient + Sync),
        rev: i32,
    ) -> Result<Point> {
        let cache::Pair { frame, parent, .. } = Span::REPLAY.run(self.load_pair(tx, rev)).await?;
        let (_, point) = self.read(frame, parent.as_ref(), None)?;
        Ok(point)
    }

    #[cfg(test)]
    pub(super) async fn cold_position(
        &self,
        tx: &(impl GenericClient + Sync),
        rev: i32,
    ) -> Result<(ManualMatch, Point)> {
        self.restore_position(tx, rev, false, None).await?.current()
    }

    async fn restore_position(
        &self,
        tx: &(impl GenericClient + Sync),
        rev: i32,
        use_cache: bool,
        player: Option<Side>,
    ) -> Result<Head> {
        #[cfg(feature = "native-metrics")]
        let restore = crate::native::metrics::observe::Restore::new();
        let cached = if use_cache {
            cache::load(self, tx, rev).await?
        } else {
            None
        };
        let warm = cached.is_some();
        let cache::Pair {
            frame,
            parent,
            progress,
        } = match cached {
            Some(pair) => pair,
            None => Span::REPLAY.run(self.load_pair(tx, rev)).await?,
        };
        let head = Span::RECOVER.sync_result(|| self.recover(frame, parent.as_ref(), player))?;
        let Head::Current(mut game, mut point) = head else {
            return Ok(head);
        };
        point.progress = progress;
        if use_cache && !warm {
            cache::remember(self, &point.frame, parent.as_ref(), progress);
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
        if rev == self.head {
            point.review = self.rewind_review(tx).await?;
        }
        Ok(Head::Current(game, point))
    }
}
