import { createHash } from 'node:crypto'
import { pathToFileURL } from 'node:url'
import pg from 'pg'
import { guestExpired, rewindBlock } from '../protocol.ts'
import { matchHistory } from './history.ts'
import { withOriginalSetup } from './legacyUpgrade.ts'
import { brief, type Match } from './model.ts'
import { decode, moveFrom, type Step } from './recording.ts'
import { upgradeRecoveryPath } from './upgradeRecovery.ts'
import { check } from './validation.ts'

// Unlike an archived side branch, the playable branch must also reproduce
// the result recorded on the match itself.
export async function upgradeBranch(m: Match, steps: Step[]) {
  const changes = await upgradeRecoveryPath(m, steps, { checkWinner: true })
  return steps.map(step => changes.get(step.rev) ?? step)
}

// Read one consistent branch, then release the snapshot before simulation.
// Every normal writer, including retention and rewind, updates matches.xmin.
async function snapshot(db: pg.Client, id: string) {
  await db.query('BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY')
  try {
    const { rows: [row] } = await db.query<{ stamp: string; data: string }>(
      'SELECT xmin::text AS stamp, data FROM matches WHERE id=$1', [id])
    if (!row) return
    const m: Match = JSON.parse(row.data)
    check(m.id === id)
    if (m.heistAbandoned || m.replayExpired || guestExpired(m) || (m.winner && rewindBlock(brief(m, 'corp')))) return
    if (m.winner && m.room && !(await db.query(
      "SELECT 1 FROM rooms WHERE id=$1 AND data::json->>'match'=$2", [m.room, id])).rowCount) return
    const { timeline, frames } = matchHistory(db)
    const path = await timeline(m)
    check(path[0]?.rev === 0 && path.at(-1)?.rev === m.head)
    // Each outgoing move copies its parent's digest. A fully linked branch
    // needs no migration, even if the rules have changed since it was played.
    const head = (await frames(m, [m.head])).get(m.head)!
    if (decode(head).digest !== undefined && path.slice(1).every(d => moveFrom(d.key).parentDigest !== undefined))
      return 'current'
    const tape = await frames(m, path.slice(0, -1).map(d => d.rev))
    tape.set(m.head, head)
    return { m, stamp: row.stamp, steps: path.map(d => tape.get(d.rev)!) }
  } finally {
    await db.query('ROLLBACK')
  }
}

async function replace(db: pg.Client, id: string, stamp: string, changes: Step[], corrected?: Match) {
  await db.query('BEGIN')
  try {
    const { rows } = await db.query('SELECT xmin::text AS stamp FROM matches WHERE id=$1 FOR UPDATE NOWAIT', [id])
    if (rows[0]?.stamp !== stamp) {
      await db.query('ROLLBACK')
      return false
    }
    for (let i = 0; i < changes.length; i += 64) {
      const batch = changes.slice(i, i + 64)
      const expected = new Map(batch.map(s => [s.rev, s]))
      const result = await db.query<{ rev: number; key: string; frame: Buffer }>(`
        UPDATE steps s SET key=b.key, frame=b.frame
        FROM unnest($2::int[], $3::text[], $4::bytea[]) AS b(rev,key,frame)
        WHERE s.id=$1 AND s.rev=b.rev RETURNING s.rev,s.key,s.frame`,
      [id, batch.map(s => s.rev), batch.map(s => s.key), batch.map(s => s.frame)])
      check(result.rowCount === batch.length)
      for (const row of result.rows) {
        const wanted = expected.get(row.rev)!
        check(row.key === wanted.key && row.frame.equals(wanted.frame))
      }
    }
    if (corrected) {
      const data = JSON.stringify(corrected)
      const updated = await db.query('UPDATE matches SET data=$2 WHERE id=$1 RETURNING data', [id, data])
      check(updated.rows[0]?.data === data)
    }
    await db.query('COMMIT')
    return true
  } catch (error) {
    await db.query('ROLLBACK')
    if ((error as pg.DatabaseError).code === '55P03') return false
    throw error
  }
}

// Use a dedicated connection. Compaction also changes steps without touching
// matches, so both tools must hold the same maintenance lock when writing.
export async function migrateSaves(db: pg.Client, { apply, onBlocked }: {
  apply: boolean
  onBlocked?: (reference: string) => void
}) {
  const counts = { skipped: 0, current: 0, eligible: 0, positions: 0, migrated: 0, blocked: 0, blockedFinished: 0, busy: 0 }
  const lock = "hashtext('netrunner-compact-recordings'),hashtext(current_schema())"
  if (apply && !(await db.query('SELECT pg_try_advisory_lock(' + lock + ') AS ok')).rows[0].ok)
    throw Error('A recording maintenance job is already running')
  try {
    let after = ''
    for (;;) {
      const { rows } = await db.query<{ id: string }>('SELECT id FROM matches WHERE id>$1 ORDER BY id LIMIT 64', [after])
      if (!rows.length) return counts
      for (const { id } of rows) {
        after = id
        let stamp: string, corrected: Match | undefined, changes: Step[]
        let finished = false
        try {
          const data = await snapshot(db, id)
          if (!data) { counts.skipped++; continue }
          if (data === 'current') { counts.current++; continue }
          stamp = data.stamp
          finished = !!data.m.winner
          const m = withOriginalSetup(data.m)
          if (m !== data.m) corrected = m
          const upgraded = await upgradeBranch(m, data.steps)
          changes = upgraded.filter((s, i) => s !== data.steps[i])
        } catch (error) {
          if (error instanceof pg.DatabaseError) throw error
          counts.blocked++
          if (finished) counts.blockedFinished++
          onBlocked?.(createHash('sha256').update(id).digest('hex').slice(0, 16))
          continue
        }
        counts.eligible++
        counts.positions += changes.length
        if (!apply) continue
        if (await replace(db, id, stamp, changes, corrected)) counts.migrated++
        else counts.busy++
      }
    }
  } finally {
    if (apply) await db.query('SELECT pg_advisory_unlock(' + lock + ')')
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const mode = process.argv[2] ?? '--dry-run'
  if (process.argv.length > 3 || (mode !== '--dry-run' && mode !== '--apply') || !process.env.DATABASE_URL) {
    console.error('Set DATABASE_URL and supply --dry-run or --apply.')
    process.exitCode = 2
  } else try {
    const db = new pg.Client({ connectionString: process.env.DATABASE_URL, application_name: 'trace7-migrate-saves',
      statement_timeout: 15000, lock_timeout: 1000, idle_in_transaction_session_timeout: 10000 })
    db.on('error', () => { process.exitCode = 2 })
    await db.connect()
    try {
      if (mode === '--apply') {
        const lock = await db.query("SELECT pg_try_advisory_lock_shared(hashtext('netrunner'), hashtext(current_schema())) AS ok")
        if (!lock.rows[0].ok) throw Error('Exclusive writer active')
      }
      const counts = await migrateSaves(db, { apply: mode === '--apply',
        onBlocked: reference => console.error('Blocked save', reference) })
      console.log(JSON.stringify({ mode, ...counts }))
      if ((counts.blocked || counts.busy) && !process.exitCode) process.exitCode = 1
    } finally {
      await db.end()
    }
  } catch {
    // Driver, parser and engine messages may contain credentials or private cards.
    console.error('Save migration failed. Check database access, schema and active maintenance locks.')
    process.exitCode = 2
  }
}
