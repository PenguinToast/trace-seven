import type { Client } from 'pg'
import { isCommunityPuzzle } from '../puzzles/author.ts'
import { guestExpired, openExpired, reopenWindow, replayExpired } from '../protocol.ts'
import { brief, isSolo, reopenDeadline, savedScorecards, seat, type Match, type Seat } from './model.ts'
import { readRecordings } from './boardStorage.ts'
import { preparePlayback, writePlayback } from './compactRecording.ts'

export const replayLifetime = 90 * 86400000
export const guestLifetime = 30 * 86400000

// One transaction per recording. Exclude competing compactors but let
// players use the result throughout verification and compression.
export async function compactFinished(db: Client, id: string, now = Date.now()) {
  const { rows } = await db.query(`SELECT data, xmin::text FROM matches WHERE id=$1
    AND pg_try_advisory_xact_lock(hashtext(current_schema() || ':compact'), hashtext(id))`, [id])
  if (!rows.length) return false
  const m: Match = JSON.parse(rows[0].data)
  const deadline = reopenDeadline(m)
  if (deadline === undefined || deadline > now || m.playbackOnly || guestExpired(m, now) || replayExpired(m, now))
    return false
  const batches = await preparePlayback(db, m)
  // As with scorecard backfill, any change to the result invalidates the
  // prepared write. Bug report pins may change independently. Preserve them.
  const locked = await db.query('SELECT 1 FROM matches WHERE id=$1 AND xmin=$2::xid FOR UPDATE SKIP LOCKED',
    [id, rows[0].xmin])
  if (!locked.rowCount) return false
  await writePlayback(db, id, batches)
  await db.query('DELETE FROM decisions WHERE id=$1', [id])
  // Demonstrations use the selected line. The bot's scripts, observations
  // and per-move checkpoints are no longer needed.
  const line = m.memory?.puzzle?.line ?? m.puzzlePlan?.tieBreak
  m.memory = line === undefined ? {} : { puzzle: { line, next: 0 } }
  delete (m as Match & { adaptive?: unknown }).adaptive
  delete m.puzzlePlan
  delete m.puzzleOpeningThrough
  delete m.lessonRepeats
  delete m.setup
  if (!m.lesson) m.seed = ''
  delete m.rewardCandidates
  delete m.hedgeTurns
  delete m.responseTurns
  delete m.diveSteals
  delete m.pendingTiming
  delete m.nextAction
  delete m.rewind
  delete m.freeRewind
  m.playbackOnly = true
  m.recordingEpoch = (m.recordingEpoch ?? 0) + 1
  await db.query('UPDATE matches SET data=$2 WHERE id=$1', [id, JSON.stringify(m)])
  return true
}

// Guests also have a separate lifetime for results and personal solve credit.
export function openDeadline(m: Match, now: number) {
  const short = !m.room && !m.heist && (m.puzzle || m.lesson || m.chapter || m.campaign || m.runId)
  return now + (short ? 7 : 30) * 86400000
}

// Signup holds the exclusive owner lock. Lock matches too so a pending bot
// move cannot restore a guest deadline.
export async function claimGuestGames(db: Client, owner: string, name: string) {
  const now = Date.now()
  let after = ''
  for (;;) {
    const { rows } = await db.query<{ id: string; data: string }>(`
      SELECT id, data FROM matches WHERE (c=$1 OR r=$1) AND id>$2
        AND (summary).guest_expires IS NOT NULL ORDER BY id LIMIT 128 FOR UPDATE`, [owner, after])
    const ids: string[] = [], data: string[] = []
    for (const row of rows) {
      const m: Match = JSON.parse(row.data)
      const side = seat(m, owner)
      if (!side || !isSolo(m) || guestExpired(m, now)) continue
      if (openExpired(m, now) && !m.solved) continue
      delete m.guestExpiresAt
      m.seats[side].account = true
      m.seats[side].name = name
      ids.push(row.id)
      data.push(JSON.stringify(m))
    }
    if (ids.length) await db.query(`
      UPDATE matches SET data=claimed.data FROM unnest($1::text[], $2::text[]) AS claimed(id,data)
      WHERE matches.id=claimed.id`, [ids, data])
    if (rows.length < 128) return
    after = rows.at(-1)!.id
  }
}

async function removeRecording(db: Client, m: Match, expiredRooms: string[]) {
  const { id } = m
  await db.query('DELETE FROM steps WHERE id=$1', [id])
  await db.query('DELETE FROM decisions WHERE id=$1', [id])
  if (m.puzzle && isCommunityPuzzle(m.puzzle))
    await db.query('DELETE FROM puzzle_snapshots WHERE match_id=$1', [id])
  // A reused room belongs to its new occupants.
  if (m.room && (await db.query("DELETE FROM rooms WHERE id=$1 AND data::json->>'match'=$2", [m.room, id])).rowCount)
    expiredRooms.push(m.room)
}

function player({ owner, name, account, cardBack, cardAnimations }: Seat): Seat {
  return { owner, name, account, cardBack, cardAnimations, ready: false }
}

// Keep the same history and progression fields as the lobby. Recovery
// inputs, private decks, chat, invitations and pending votes stop here.
function historyOnly(m: Match): Match {
  const { side, opponent, shared, share, rematch, rematched, swapSides, reopenExpiresAt, ...result } = brief(m, 'corp')
  return {
    // A registered player may still advance a completed prep after its
    // recording expires. Keep the private package seed for the next job.
    ...(m.heist && m.winner && m.heist.job !== 'hq' && { heistSeed: m.heistSeed }),
    ...result, replayExpired: true, version: m.version,
    // Preserve the finish time and seat category for admin history.
    lastActiveAt: m.winner ? m.lastActiveAt : undefined, publicSeats: m.listed || m.publicSeats,
    puzzleRewinds: m.puzzleRewinds, puzzleRestarts: m.puzzleRestarts,
    scorecards: savedScorecards(m),
    seats: { corp: player(m.seats.corp), runner: player(m.seats.runner) },
    head: -1, seed: '', memory: {}, shares: [], votes: [],
  }
}

// Run in the game writer's transaction. Traverse the primary key in small
// pages, yielding to players between pages and after at most four changes.
// Recheck the locked row: another replica may have reopened or pruned it.
export async function sweepReplays(db: Client, after = '', now = Date.now(), queueTotals?: (id: string) => void,
  expiredRooms: string[] = [], queueCompaction?: (id: string, at: number) => void) {
  // Only the applicable recording deadline is set. A legacy recording
  // without one needs an initial window, even if its guest deadline is later.
  const page = await db.query<{ id: string; due: boolean; missing: boolean; finished: string | null }>(`
    SELECT id, (g.guest_expires <= $2) IS TRUE OR
      (NOT g.pruned AND coalesce(g.open_expires, g.replay_expires, 0) <= $2) AS due,
      g.missing_totals AS missing,
      CASE WHEN g.finished AND NOT g.pruned AND (m.data::json->>'playbackOnly') IS NULL
        THEN coalesce(g.activity, 0) END AS finished
    FROM matches m CROSS JOIN LATERAL (SELECT (m.summary).*) g
    WHERE id > $1 ORDER BY id LIMIT 128`, [after, now])
  let changed = 0
  for (const { id, due, missing, finished } of page.rows) {
    if (missing) queueTotals?.(id)
    if (finished !== null) queueCompaction?.(id, Number(finished) + reopenWindow)
    if (!due) continue
    const { rows } = await db.query('SELECT data FROM matches WHERE id=$1 FOR UPDATE SKIP LOCKED', [id])
    if (!rows.length) continue
    let m: Match = JSON.parse(rows[0].data)
    const guestDue = guestExpired(m, now)
    if (guestDue || (openExpired(m, now) && !m.replayExpired)) {
      if (m.guestExpiresAt !== undefined) {
        const human = m.seats.corp.owner === 'AI' ? m.seats.runner : m.seats.corp
        if (!isSolo(m) || human.account) continue
        await db.query("DELETE FROM receipts WHERE owner=$1 AND result::json->>'guestMatch'=$2", [human.owner, id])
      }
      await removeRecording(db, m, expiredRooms)
      if (guestDue) {
        await db.query('DELETE FROM matches WHERE id=$1', [id])
        if (++changed === 4) return id
        continue
      }
      // Keep the open deadline and any earned puzzle credit. No winner
      // means the expired game cannot count as a win or loss.
      m = historyOnly(m)
      // An earlier completed raid must not become the current job again.
      if (m.heist) m.heistAbandoned = true
    } else if (m.replayExpired) continue
    else if (!m.winner) {
      // Old boards have a start date but no reliable last move. Give
      // them a full window and never extend it on a later sweep.
      if (m.openExpiresAt !== undefined) continue
      m.openExpiresAt = openDeadline(m, now)
    } else if (m.replayExpiresAt === undefined) {
      // Old saves have only a start date. Allow a full export window
      // from the first sweep.
      m.replayExpiresAt = now + replayLifetime
    } else if (replayExpired(m, now)) {
      if (!m.score) {
        try {
          const v = (await readRecordings(db, id, [m.head])).get(m.head)!.frame.corp
          m.score = { turn: v.turn, corp: v.corp.points, runner: v.runner.points }
          m.reason ??= v.reason
        } catch {
          // An unreadable legacy frame must not block cleanup of later
          // matches. Keep the metadata that was saved on the match.
          console.warn('Could not recover the score of an expired recording.')
        }
      }
      await removeRecording(db, m, expiredRooms)
      m = historyOnly(m)
    } else continue
    await db.query('UPDATE matches SET data=$2 WHERE id=$1', [id, JSON.stringify(m)])
    if (++changed === 4) return id
  }
  return page.rows.length === 128 ? page.rows.at(-1)!.id : undefined
}
