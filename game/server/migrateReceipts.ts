import { pathToFileURL } from 'node:url'
import pg from 'pg'
import { captureFacts, projectFacts } from '../engine/observables.ts'
import { sameJSON } from '../engine/playbackDelta.ts'
import type { Frame, View } from '../types.ts'
import { encodePosition, expandArchive, readStored, verifyPosition, type ArchiveBase } from './boardStorage.ts'
import { enrichReceipts, recoveryFailures, type RecoveryFailure } from './enrichReceipts.ts'
import type { Match } from './model.ts'
import { check } from './validation.ts'

type Row = { rev: number; parent: number; frame: Buffer }
type Snapshot = { data: string; rows: Row[] }

// Only add attribution to the original compact records. Never replace a
// historical hand, balance, event, caption, build or private engine snapshot
// with a freshly simulated one. Audience masks are derived per perspective.
function enrich(base: ArchiveBase, frame: Frame) {
  const boards = projectFacts(base.state.facts)
  let attributed = 0
  for (const seat of ['corp', 'runner', 'omni', 'spectator'] as const) {
    const raw = boards[seat]
    const view = frame[seat]
    if (!raw) { check(!view); continue }
    check(view?.receipts && Number.isSafeInteger(view.logCount) && view.logCount === raw.logCount)
    const board = raw as Partial<View>
    board.receipts = true
    if (view.boardReceipts) board.boardReceipts = view.boardReceipts
    if (view.runner.memorySources) board.runner!.memorySources = view.runner.memorySources
    for (const [i, change] of (board.resources ?? []).entries()) {
      const link = view.resources?.[i]
      check(link?.owner && change.kind === link.kind && change.side === link.side && change.amount === link.amount)
      if (typeof link.owner === 'number') attributed++
      change.owner = link.owner
      if (link.fundingAt !== undefined) change.fundingAt = link.fundingAt
    }
    for (const [i, cascade] of (board.cascades ?? []).entries()) {
      const link = view.cascades?.[i]
      check(link?.owner && cascade.seq === link.seq)
      if (typeof link.owner === 'number') attributed++
      cascade.owner = link.owner
    }
    for (const [i, event] of (board.events ?? []).entries()) {
      const link = view.events?.[i]
      check(link && event.at === link.at && event.offset === link.offset && event.kind === link.kind)
      if ((link.kind === 'play' || link.kind === 'purge') && link.clickCost !== undefined)
        Object.assign(event, { clickCost: link.clickCost })
      if (link.kind === 'resolve' && link.owner !== undefined) Object.assign(event, { owner: link.owner })
      if (link.kind === 'transfer' && link.revealAt !== undefined) Object.assign(event, { revealAt: link.revealAt })
      if (event.kind === 'run' && event.boost && link.kind === 'run' && link.boost?.paymentAt !== undefined)
        Object.assign(event.boost, { paymentAt: link.boost.paymentAt })
    }
  }
  const facts = captureFacts(boards)
  check(facts.audience === base.state.facts.audience && sameJSON(projectFacts(facts), boards))
  return { facts, attributed }
}

function failures() {
  return Object.fromEntries(recoveryFailures.map(reason => [reason, 0])) as Record<RecoveryFailure, number>
}

// A reported fork may outlive the branch on which it was played. Follow
// real parent links, retaining each pair of bases only until its last child.
function plan(match: Match, rows: Row[]) {
  const lastChild = new Map(rows.map(row => [row.parent, row.rev]))
  const parents = new Map<number, { before: ArchiveBase; after: ArchiveBase }>()
  const changes: Row[] = []
  const skipped = failures()
  let upgraded = 0, attributed = 0
  check(rows.some(row => row.rev === match.head))
  for (const { rev, parent, frame } of rows) {
    const saved = readStored(frame)
    const prior = parents.get(parent)
    check(rev === 0 ? parent === -1 : prior && saved.base === parent)
    const before = expandArchive(saved, rev, prior?.before)
    // Materializing verifies the original hash and every audience mask.
    const current = before.boards.corp.receipts === true
    check(current || before.boards.corp.receipts === undefined)
    check(Object.values(before.boards).every(board => board.receipts === before.boards.corp.receipts))
    let after = before
    let state = before.state
    const recovery = current ? undefined : enrichReceipts(prior?.after, before, saved, match)
    if (typeof recovery === 'string') skipped[recovery]++
    const recovered = typeof recovery === 'object'
    if (recovered) {
      const result = enrich(before, recovery)
      state = { ...before.state, facts: result.facts }
      upgraded++
      attributed += result.attributed
    }
    // Even an already-current child needs its delta rebased when its parent
    // was enriched. Later descendants use exactly the same parent state.
    if (recovered || prior?.before !== prior?.after) {
      const bytes = encodePosition(saved, rev, state, prior?.after)
      const encoded = readStored(bytes)
      const checked = expandArchive(encoded, rev, prior?.after)
      verifyPosition(checked, encoded)
      check(sameJSON(checked.state, state))
      if (recovered) after = checked
      changes.push({ rev, parent, frame: bytes })
    }
    if (lastChild.get(parent) === rev) parents.delete(parent)
    if (lastChild.has(rev)) parents.set(rev, { before, after })
  }
  return { changes, upgraded, skipped, attributed }
}

async function snapshot(db: pg.Client, id: string): Promise<Snapshot | undefined> {
  await db.query('BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY')
  try {
    const { rows: [row] } = await db.query<{ data: string }>('SELECT data FROM matches WHERE id=$1', [id])
    if (!row) return
    const { rows } = await db.query<Row>(
      'SELECT rev,parent,frame FROM steps WHERE id=$1 AND octet_length(frame)>0 ORDER BY rev', [id])
    return { data: row.data, rows }
  } finally {
    await db.query('ROLLBACK')
  }
}

// Do expensive work outside the writer's row lock. A move, rewind, expiry
// or another migrator invalidates the candidate, including on other replicas.
async function apply(db: pg.Client, match: Match, source: Snapshot, changes: Row[]) {
  await db.query('BEGIN')
  try {
    const data = JSON.stringify({ ...match, recordingEpoch: (match.recordingEpoch ?? 0) + 1 })
    const locked = await db.query('UPDATE matches SET data=$3 WHERE id=$1 AND data=$2', [match.id, source.data, data])
    if (!locked.rowCount) {
      await db.query('ROLLBACK')
      return false
    }
    const { rows } = await db.query<Row>(
      'SELECT rev,parent,frame FROM steps WHERE id=$1 AND octet_length(frame)>0 ORDER BY rev FOR UPDATE', [match.id])
    if (rows.length !== source.rows.length || rows.some(({ rev, parent, frame }, i) =>
      rev !== source.rows[i].rev || parent !== source.rows[i].parent || !frame.equals(source.rows[i].frame))) {
      await db.query('ROLLBACK')
      return false
    }
    for (let i = 0; i < changes.length; i += 64) {
      const batch = changes.slice(i, i + 64)
      const updated = await db.query(`UPDATE steps SET frame=f.bytes
        FROM unnest($2::int[], $3::bytea[]) AS f(rev,bytes)
        WHERE steps.id=$1 AND steps.rev=f.rev`, [match.id, batch.map(r => r.rev), batch.map(r => r.frame)])
      check(updated.rowCount === batch.length)
    }
    await db.query('COMMIT')
    return true
  } catch (error) {
    await db.query('ROLLBACK')
    throw error
  }
}

export async function migrateReceipts(db: pg.Client, write = false) {
  const counts = { unchanged: 0, changed: 0, frames: 0, upgraded: 0, unresolved: 0, attributed: 0,
    skipped: failures(), expired: 0, stale: 0, blocked: 0, blockedIds: [] as string[] }
  let after = ''
  for (;;) {
    const { rows } = await db.query<{ id: string }>(
      'SELECT id FROM matches WHERE id>$1 ORDER BY id LIMIT 64', [after])
    if (!rows.length) return counts
    for (const { id } of rows) {
      after = id
      const source = await snapshot(db, id)
      if (!source) continue
      let match: Match, candidate: ReturnType<typeof plan>
      try {
        match = JSON.parse(source.data)
        check(match.id === id)
        if (match.replayExpired && match.head === -1 && !source.rows.length) {
          counts.expired++
          continue
        }
        candidate = plan(match, source.rows)
      } catch {
        counts.blocked++
        counts.blockedIds.push(id)
        continue
      }
      if (write && candidate.changes.length && !await apply(db, match, source, candidate.changes)) {
        counts.stale++
        continue
      }
      for (const reason of recoveryFailures) {
        counts.skipped[reason] += candidate.skipped[reason]
        if (reason !== 'preference') counts.unresolved += candidate.skipped[reason]
      }
      if (candidate.changes.length) counts.changed++
      else counts.unchanged++
      counts.frames += candidate.changes.length
      counts.upgraded += candidate.upgraded
      counts.attributed += candidate.attributed
    }
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const connectionString = process.env.DATABASE_URL
    const args = process.argv.slice(2)
    const apply = args.length === 1 && args[0] === '--apply'
    if (!connectionString || (args.length && !apply)) throw Error()
    const db = new pg.Client({ connectionString, application_name: 'trace7-migrate-receipts' })
    db.on('error', () => { process.exitCode = 2 })
    await db.connect()
    try {
      const counts = await migrateReceipts(db, apply)
      console.log(JSON.stringify({ apply, ...counts }))
      // The same gaps must give the same status after a successful partial write.
      if ((counts.blocked || counts.stale || counts.unresolved) && !process.exitCode) process.exitCode = 1
    } finally {
      await db.end()
    }
  } catch {
    // Do not print private boards, SQL details or connection credentials.
    console.error('Could not migrate recordings. Check DATABASE_URL, database access and arguments (optional --apply).')
    process.exitCode = 2
  }
}
