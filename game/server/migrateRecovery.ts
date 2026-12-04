import pg from 'pg'
import { pathToFileURL } from 'node:url'
import { releaseNumber, replaySchema, version } from '../version.ts'
import { withOriginalSetup } from './legacyUpgrade.ts'
import type { Match } from './model.ts'
import type { Step } from './recording.ts'
import { needsRecoveryUpgrade, upgradeRecoveryPath } from './upgradeRecovery.ts'

type StoredStep = Step & { row_version: string }
type Source = { data: string; row_version: string }
type Upgrade = { changes: Map<number, Step>; positions: number; stamp: boolean }

async function readRecording(db: pg.Client, id: string) {
  await db.query('BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY')
  try {
    const { rows: [source] } = await db.query<Source>(
      'SELECT data,xmin::text AS row_version FROM matches WHERE id=$1', [id])
    if (!source) return
    const { rows: steps } = await db.query<StoredStep>(
      'SELECT rev,parent,side,key,frame,xmin::text AS row_version FROM steps WHERE id=$1 ORDER BY rev', [id])
    return { source, steps }
  } finally {
    await db.query('ROLLBACK')
  }
}

async function plan(m: Match, steps: StoredStep[], verifyAll: boolean): Promise<Upgrade> {
  const changes = new Map<number, Step>()
  if (m.replayExpired && m.head === -1 && !steps.length) return { changes, positions: 0, stamp: false }
  const schema = /^last-address\/(\d+)-/.exec(m.version)
  if (!schema || Number(schema[1]) > replaySchema) throw Error('Unsupported source schema')
  const stamp = Number(schema[1]) < replaySchema
  const retained = new Map(steps.filter(s => s.frame.length > 0).map(s => [s.rev, s]))
  if (!retained.has(m.head) || retained.get(0)?.parent !== -1) throw Error('Missing recording head or opening')
  const parents = new Set<number>()
  for (const step of retained.values()) {
    if (step.rev < 0 || step.rev > m.revision || (step.rev && (step.parent >= step.rev || !retained.has(step.parent))))
      throw Error('Missing retained ancestor')
    parents.add(step.parent)
  }
  if (!verifyAll && !stamp && !needsRecoveryUpgrade([...retained.values()])) return { changes, positions: retained.size, stamp }
  // Some older rewinds retained playable side branches. Each leaf must pass
  // independently, including its outstanding menu and original wire keys.
  for (const leaf of retained.values()) {
    if (parents.has(leaf.rev) && leaf.rev !== m.head) continue
    const path: StoredStep[] = []
    for (let rev = leaf.rev; rev !== -1; rev = retained.get(rev)!.parent) path.push(retained.get(rev)!)
    for (const [rev, next] of await upgradeRecoveryPath({ ...m, head: leaf.rev }, path.reverse())) {
      const previous = changes.get(rev)
      if (previous && (previous.key !== next.key || !Buffer.from(previous.frame).equals(next.frame)))
        throw Error('Conflicting replacements for shared ancestor')
      changes.set(rev, next)
    }
  }
  return { changes, positions: retained.size, stamp }
}

async function writeRecording(db: pg.Client, m: Match, source: Source, steps: StoredStep[], { changes, stamp }: Upgrade) {
  const before = new Map(steps.map(s => [s.rev, s.row_version]))
  await db.query('BEGIN')
  try {
    const { rows: [locked] } = await db.query(
      'SELECT xmin::text AS row_version FROM matches WHERE id=$1 FOR UPDATE NOWAIT', [m.id])
    if (locked?.row_version !== source.row_version) throw Error('Recording changed during verification')
    const updates = [...changes.values()]
    for (let i = 0; i < updates.length; i += 32) {
      const batch = updates.slice(i, i + 32)
      const result = await db.query<{ rev: number; key: string | null; frame: Buffer }>(
        'UPDATE steps s SET frame=p.frame,key=p.key FROM unnest($2::int[],$3::text[],$4::bytea[],$5::text[]) p(rev,key,frame,ver) ' +
        'WHERE s.id=$1 AND s.rev=p.rev AND s.xmin::text=p.ver RETURNING s.rev,s.key,s.frame',
        [m.id, batch.map(s => s.rev), batch.map(s => s.key), batch.map(s => s.frame), batch.map(s => before.get(s.rev))])
      if (result.rowCount !== batch.length || result.rows.some(s => {
        const expected = changes.get(s.rev)!
        return expected.key !== s.key || !s.frame.equals(expected.frame)
      })) throw Error('Stored replay differs from the verified conversion')
    }
    // Advance the recovery stamp only after all branches verify. Writing the
    // match also invalidates metadata snapshots held by online maintenance.
    if (stamp) {
      m.version = version
      m.rulesRelease = releaseNumber
    }
    const data = stamp ? JSON.stringify(m) : source.data
    const result = await db.query('UPDATE matches SET data=$2 WHERE id=$1 RETURNING data', [m.id, data])
    if (result.rows[0]?.data !== data) throw Error('Stored match metadata differs')
    await db.query('COMMIT')
  } catch (error) {
    await db.query('ROLLBACK')
    throw error
  }
}

export async function migrateRecovery(db: pg.Client, apply: boolean, verifyAll = false) {
  const stats = { matches: 0, retainedPositions: 0, matchesToUpgrade: 0, positionsToUpgrade: 0 }
  const { rows: ids } = await db.query<{ id: string }>('SELECT id FROM matches ORDER BY id')
  for (const { id } of ids) {
    const recording = await readRecording(db, id)
    if (!recording) continue
    const { source, steps } = recording
    const m = withOriginalSetup(JSON.parse(source.data))
    if (m.id !== id) throw Error('Mismatched recording ID')
    const upgrade = await plan(m, steps, verifyAll)
    stats.matches++
    stats.retainedPositions += upgrade.positions
    if (upgrade.stamp || upgrade.changes.size) {
      if (apply) await writeRecording(db, m, source, steps, upgrade)
      stats.matchesToUpgrade++
      stats.positionsToUpgrade += upgrade.changes.size
    }
  }
  return stats
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const mode = process.argv[2]
  if (process.argv.length !== 3 || !['--dry-run', '--apply', '--verify'].includes(mode) || !process.env.DATABASE_URL)
    throw Error('Set DATABASE_URL and supply --dry-run, --apply or --verify')
  const db = new pg.Client({ connectionString: process.env.DATABASE_URL, application_name: 'trace7-migrate-recovery',
    lock_timeout: 1000, statement_timeout: 15000, idle_in_transaction_session_timeout: 15000 })
  try {
    await db.connect()
    await db.query('SET search_path=public')
    const { rows: [lock] } = await db.query("SELECT pg_try_advisory_lock_shared(hashtext('netrunner'),hashtext(current_schema())) AS compatible, " +
      "pg_try_advisory_lock(hashtext('netrunner-compact-recordings'),hashtext(current_schema())) AS exclusive")
    if (!lock.compatible || !lock.exclusive) throw Error('Conflicting maintenance in progress')
    const stats = await migrateRecovery(db, mode === '--apply', mode === '--verify')
    console.log(JSON.stringify({ mode, ...stats }))
    if (mode === '--verify' && stats.matchesToUpgrade) process.exitCode = 1
  } finally {
    await db.end()
  }
}
