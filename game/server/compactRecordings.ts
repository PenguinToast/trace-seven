import pg from 'pg'
import { pathToFileURL } from 'node:url'
import { setTimeout as pause } from 'node:timers/promises'
import { deflateSync, inflateSync } from 'node:zlib'

type Position = {
  rev: number | null; parent: number; bytes: number; has_key: boolean; legacy: Buffer | null
  decision: number | null; memory: string | null; memory_rev: number | null; reported: boolean | null
}
type MatchRow = { version: string; head: number; revision: number; expired: boolean }
const totals = () => ({
  matches: 0, busyMatches: 0, framesRecompressed: 0, framesCleared: 0, frameBytesSaved: 0,
  checkpointsDeduplicated: 0, checkpointsRetargeted: 0, checkpointsCleared: 0,
})

function planMatch(match: MatchRow, positions: Position[]) {
  const stats = totals()
  if (!Number.isSafeInteger(match.revision) || match.revision < 0 || !Number.isSafeInteger(match.head)) {
    throw Error('Invalid recording head or revision')
  }
  const steps = new Map<number, Position>()
  for (const p of positions) {
    if (p.rev === null || p.rev < 0 || p.rev > match.revision ||
        (p.rev === 0 ? p.parent !== -1 : p.parent >= p.rev || !steps.has(p.parent))) {
      throw Error('Invalid recording ancestry or decision without a step')
    }
    steps.set(p.rev, p)
  }
  const active = new Set<number>()
  if (match.expired) {
    if (match.head !== -1 || steps.size) throw Error('Expired summary still has recording data')
  } else {
    if (!steps.has(match.head)) throw Error('Recording head is missing')
    for (let rev = match.head; rev !== -1; rev = steps.get(rev)!.parent) active.add(rev)
  }

  const frames = new Map<number, Buffer>()
  const checkpoints = new Map<number, number | null>()
  // For each active position, keep its original effective checkpoint and the
  // revision that will hold that text after deduplication. Compare exact text.
  const anchors = new Map<number, number>()
  const expected = new Map<number, string | null>()
  for (const [rev, p] of steps) {
    if (!active.has(rev)) {
      if (!p.reported && (p.bytes || p.has_key)) {
        frames.set(rev, Buffer.alloc(0))
        stats.framesCleared++
        stats.frameBytesSaved += p.bytes
      }
      if (p.memory !== null || p.memory_rev !== null) {
        checkpoints.set(rev, null)
        stats.checkpointsCleared++
      }
      continue
    }
    if (!p.bytes) throw Error('Missing active recording payload')
    if (p.legacy) {
      // Never reserialize a replay. A change in key order can change a game.
      const raw = inflateSync(p.legacy, { maxOutputLength: 64 * 1024 * 1024 })
      const compressed = deflateSync(raw, { level: 6 })
      if (!inflateSync(compressed, { maxOutputLength: raw.length || 1 }).equals(raw)) {
        throw Error('Recompressed recording did not round-trip')
      }
      frames.set(rev, compressed)
      stats.framesRecompressed++
      stats.frameBytesSaved += p.bytes - compressed.length
    }
    if (p.decision === null) continue // Older saves did not index every step.
    const parent = anchors.get(p.parent)
    if (p.memory_rev !== null) {
      const source = steps.get(p.memory_rev)
      const anchor = anchors.get(p.memory_rev)
      // Every earlier active position is an ancestor. The live reader follows
      // exactly one pointer, so its target must currently hold the full value.
      if (p.memory !== null || anchor === undefined || !source || source.memory === null || source.memory_rev !== null) {
        throw Error('Invalid active checkpoint reference')
      }
      anchors.set(rev, anchor)
      expected.set(rev, source.memory)
      if (anchor !== p.memory_rev) {
        checkpoints.set(rev, anchor)
        stats.checkpointsRetargeted++
      }
    } else {
      expected.set(rev, p.memory)
      if (p.memory === null) continue
      if (parent !== undefined && expected.get(p.parent) === p.memory) {
        checkpoints.set(rev, parent)
        anchors.set(rev, parent)
        stats.checkpointsDeduplicated++
      } else anchors.set(rev, rev)
    }
  }
  return { stats, frames, checkpoints, expected }
}

async function readMatch(db: pg.Client, id: string) {
  // Take the metadata and rows from the same short snapshot. Compression runs
  // after COMMIT, without holding either a player lock or a database snapshot.
  await db.query('BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY')
  try {
    const { rows } = await db.query<MatchRow>(`
      SELECT xmin::text AS version, (data::json->>'head')::integer AS head,
        (data::json->>'revision')::integer AS revision,
        coalesce((data::json->>'replayExpired')::boolean, false) AS expired
      FROM matches WHERE id=$1`, [id])
    if (!rows.length) {
      await db.query('COMMIT')
      return
    }
    const positions = await db.query<Position>(`
      SELECT s.rev, s.parent, s.reported, octet_length(s.frame) AS bytes, s.key IS NOT NULL AS has_key,
        CASE WHEN substring(s.frame FROM 1 FOR 2)=decode('7801','hex') THEN s.frame END AS legacy,
        d.rev AS decision, d.memory, d.memory_rev
      FROM (SELECT * FROM steps WHERE id=$1) s FULL JOIN
        (SELECT * FROM decisions WHERE id=$1) d ON d.rev=s.rev
      ORDER BY s.rev`, [id])
    await db.query('COMMIT')
    return { match: rows[0], positions: positions.rows }
  } catch (error) {
    await db.query('ROLLBACK')
    throw error
  }
}

async function applyMatch(db: pg.Client, id: string, version: string, plan: ReturnType<typeof planMatch>) {
  await db.query('BEGIN')
  try {
    const { rows } = await db.query('SELECT xmin::text AS version FROM matches WHERE id=$1 FOR UPDATE NOWAIT', [id])
    if (rows[0]?.version !== version) {
      await db.query('ROLLBACK')
      return false // A player or the expiry sweep changed the match. Replan.
    }
    const frames = [...plan.frames]
    // A report can pin a previously abandoned path without changing
    // matches.xmin. Its writer also takes the match lock held above.
    const clearing = frames.filter(([, frame]) => !frame.length).map(([rev]) => rev)
    if (clearing.length && (await db.query(
      'SELECT 1 FROM steps WHERE id=$1 AND reported AND rev=ANY($2::int[]) LIMIT 1', [id, clearing],
    )).rowCount) {
      await db.query('ROLLBACK')
      return false
    }
    for (let offset = 0; offset < frames.length; offset += 64) {
      const batch = frames.slice(offset, offset + 64)
      const updated = await db.query<{ rev: number; frame: Buffer }>(`
        UPDATE steps s SET frame=b.frame, key=CASE WHEN octet_length(b.frame)=0 THEN NULL ELSE s.key END
        FROM unnest($2::int[], $3::bytea[]) AS b(rev,frame)
        WHERE s.id=$1 AND s.rev=b.rev RETURNING s.rev,s.frame`, [id, batch.map(e => e[0]), batch.map(e => e[1])])
      if (updated.rowCount !== batch.length || updated.rows.some(row => !row.frame.equals(plan.frames.get(row.rev)!))) {
        throw Error('Stored recording differs from its verified replacement')
      }
    }
    if (plan.checkpoints.size) {
      const changes = [...plan.checkpoints]
      const updated = await db.query(`UPDATE decisions d SET memory=NULL, memory_rev=b.ref
        FROM unnest($2::int[], $3::int[]) AS b(rev,ref)
        WHERE d.id=$1 AND d.rev=b.rev`, [id, changes.map(e => e[0]), changes.map(e => e[1])])
      if (updated.rowCount !== changes.length) throw Error('Incomplete checkpoint update')
      // Use the same one-hop lookup as rewind, including unchanged live refs.
      const readback = await db.query<{ rev: number; value: string | null }>(`
        SELECT d.rev, coalesce(d.memory, source.memory) AS value FROM decisions d
        LEFT JOIN decisions source ON source.id=d.id AND source.rev=d.memory_rev WHERE d.id=$1`, [id])
      for (const row of readback.rows) {
        if (row.value !== (plan.expected.get(row.rev) ?? null)) throw Error('Stored checkpoint differs from its original')
      }
    }
    await db.query('COMMIT')
    return true
  } catch (error) {
    await db.query('ROLLBACK')
    if ((error as pg.DatabaseError).code === '55P03') return false
    throw error
  }
}

// Use a dedicated connection. Player writers serialize on the matches row;
// the additional session lock prevents two operators preparing the same data.
export async function compactRecordings(db: pg.Client, { apply }: { apply: boolean }) {
  const stats = totals()
  const lock = "hashtext('netrunner-compact-recordings'),hashtext(current_schema())"
  if (apply && !(await db.query('SELECT pg_try_advisory_lock(' + lock + ') AS ok')).rows[0].ok) {
    throw Error('Another recording compaction is in progress')
  }
  try {
    let after = ''
    for (;;) {
      const { rows } = await db.query<{ id: string }>('SELECT id FROM matches WHERE id>$1 ORDER BY id LIMIT 64', [after])
      if (!rows.length) return stats
      for (const { id } of rows) {
        for (let attempt = 1; attempt <= 3; attempt++) {
          const data = await readMatch(db, id)
          if (!data) break
          const plan = planMatch(data.match, data.positions)
          if (apply && (plan.frames.size || plan.checkpoints.size) && !await applyMatch(db, id, data.match.version, plan)) {
            if (attempt === 3) stats.busyMatches++
            else await pause(100 * attempt)
            continue
          }
          plan.stats.matches = 1
          for (const key of Object.keys(stats) as (keyof typeof stats)[]) stats[key] += plan.stats[key]
          break
        }
        after = id
      }
    }
  } finally {
    if (apply) await db.query('SELECT pg_advisory_unlock(' + lock + ')')
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const mode = process.argv[2]
  if (process.argv.length !== 3 || (mode !== '--dry-run' && mode !== '--apply')) {
    throw Error('Supply --dry-run or --apply')
  }
  const connectionString = process.env.DATABASE_URL
  if (!connectionString) throw Error('Set DATABASE_URL')
  const db = new pg.Client({ connectionString, application_name: 'trace7-recording-compaction',
    statement_timeout: 15000, lock_timeout: 1000, idle_in_transaction_session_timeout: 10000 })
  await db.connect()
  try {
    await db.query('SET search_path = public')
    const { rows } = await db.query(`SELECT
      pg_try_advisory_lock_shared(hashtext('netrunner'), hashtext(current_schema())) AS compatible,
      EXISTS(SELECT 1 FROM netrunner_migrations WHERE version=10) AS upgraded`)
    if (!rows[0].compatible || !rows[0].upgraded) {
      throw Error('Recording compaction requires schema migration 10 and a compatible Netrunner deployment')
    }
    const stats = await compactRecordings(db, { apply: mode === '--apply' })
    console.log(JSON.stringify({ mode, ...stats }))
    if (stats.busyMatches) process.exitCode = 1
  } finally {
    await db.end()
  }
}
