import type { Client } from 'pg'
import { replayExpired } from '../protocol.ts'
import { brief, type Match, type Seat } from './model.ts'
import { decode, type Step } from './recording.ts'

export const replayLifetime = 90 * 86400000

function player({ owner, name, account, cardBack }: Seat): Seat {
  return { owner, name, account, cardBack, ready: false }
}

// Keep the same history and progression fields as the lobby. Recovery
// inputs, private decks, chat, invitations and pending votes stop here.
function resultOnly(m: Match): Match {
  const { side, opponent, shared, share, rematch, rematched, swapSides, ...result } = brief(m, 'corp')
  return {
    ...result, replayExpired: true, version: m.version, rulesRelease: m.rulesRelease,
    seats: { corp: player(m.seats.corp), runner: player(m.seats.runner) },
    head: -1, seed: '', memory: {}, shares: [], votes: [],
    adaptiveFinished: m.adaptiveFinished,
    adaptive: m.adaptiveFinished && m.adaptive ? { ...m.adaptive, observer: {} } : undefined,
  }
}

// Run in the game writer's transaction. Traverse the primary key in small
// pages, yielding to players between pages and after at most four changes.
// Recheck the locked row: another replica may have reopened or pruned it.
export async function sweepReplays(db: Client, after = '', now = Date.now()) {
  const page = await db.query<{ id: string; due: boolean }>(`
    SELECT id, data::json->>'winner' IS NOT NULL
       AND data::json->>'replayExpired' IS DISTINCT FROM 'true'
       AND coalesce((data::json->>'replayExpiresAt')::bigint, 0) <= $2 AS due
    FROM matches WHERE id > $1 ORDER BY id LIMIT 128`, [after, now])
  let changed = 0
  for (const { id, due } of page.rows) {
    if (!due) continue
    const { rows } = await db.query('SELECT data FROM matches WHERE id=$1 FOR UPDATE SKIP LOCKED', [id])
    if (!rows.length) continue
    let m: Match = JSON.parse(rows[0].data)
    if (!m.winner || m.replayExpired) continue
    if (m.replayExpiresAt === undefined) {
      // Old saves have only a start date. Preserve deck key order for
      // recovery and allow a full export window from the first sweep.
      m.replayExpiresAt = now + replayLifetime
    } else if (replayExpired(m, now)) {
      if (!m.score) {
        const last = await db.query<Step>('SELECT frame FROM steps WHERE id=$1 AND rev=$2', [id, m.head])
        if (last.rows.length) {
          try {
            const v = decode(last.rows[0]).frame.corp
            m.score = { turn: v.turn, corp: v.corp.points, runner: v.runner.points }
            m.reason ??= v.reason
          } catch {
            // An unreadable legacy frame must not block cleanup of later
            // matches. Keep the metadata that was saved on the match.
            console.warn('Could not recover the score of an expired recording.')
          }
        }
      }
      // Delete abandoned branches too. A room reused for a rematch belongs
      // to its new occupants, even while they are still choosing decks.
      await db.query('DELETE FROM steps WHERE id=$1', [id])
      await db.query('DELETE FROM decisions WHERE id=$1', [id])
      if (m.room) await db.query("DELETE FROM rooms WHERE id=$1 AND data::json->>'match'=$2", [m.room, id])
      m = resultOnly(m)
    } else continue
    await db.query('UPDATE matches SET data=$2 WHERE id=$1', [id, JSON.stringify(m)])
    if (++changed === 4) return id
  }
  return page.rows.length === 128 ? page.rows.at(-1)!.id : undefined
}
