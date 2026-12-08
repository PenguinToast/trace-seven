// One-time v3 conversion. No serving path imports this module.
import { pathToFileURL } from 'node:url'
import { isDeepStrictEqual } from 'node:util'
import pg from 'pg'
import { english } from '../engine/messages.ts'
import { restoreLog } from '../engine/logMessages.ts'
import { captureFacts, projectFacts } from '../engine/observables.ts'
import { visitCaptions } from '../engine/recordedMessages.ts'
import { sameJSON } from '../engine/playbackDelta.ts'
import { winLabels, type WinCondition } from '../outcomes.ts'
import type { View } from '../types.ts'
import { encodePosition, expandArchive, readStored, verifyPosition, type ArchiveBase } from './boardStorage.ts'
import { Blocked, historicalLabel, historicalOutcome, messageMigration } from './historicalMessages.ts'
import type { Match } from './model.ts'
import { check } from './validation.ts'
import { captionPrefix } from './decisionCaptions.ts'

type Row = { rev: number; parent: number; frame: Buffer }
type Label = { rev: number; label: string }
type Snapshot = { data: string; frames: Row[]; labels: Label[] }

function migrateBoards(before: ArchiveBase, convert: ReturnType<typeof messageMigration>) {
  // Start with the unfiltered facts so a rewrite preserves unrelated fields.
  // Modify each perspective separately, then check every reconstructed board.
  const boards = projectFacts(before.state.facts)
  check(boards.corp && boards.runner)
  let changed = false
  for (const board of Object.values(boards)) {
    if (board.winner && !board.winCondition) {
      board.winCondition = historicalOutcome(board.reason)
      delete board.reason
      changed = true
    }
    check(!Object.hasOwn(board, 'actions'))
    const view = board as unknown as View
    view.actions = []
    visitCaptions(view, (row, text, key, required) => {
      check(row[text] === undefined)
      if (!required && row[key] === undefined) return
      const value = convert(row[key])
      if (value !== row[key]) {
        Object.assign(row, { [key]: value })
        changed = true
      }
    })
    delete board.actions
    for (const entry of view.logMessages!) {
      const value = convert(entry.message)
      if (value === entry.message) continue
      const original = restoreLog({ ...entry }).raw
      entry.message = value
      check(restoreLog({ ...entry }).raw === original)
      changed = true
    }
  }
  if (!changed) return before.state
  const facts = { ...before.state.facts, ...captureFacts(boards) }
  check(facts.audience === before.state.facts.audience && sameJSON(projectFacts(facts), boards))
  return { ...before.state, facts }
}

function plan(match: Match, source: Snapshot) {
  const convert = messageMigration(match.heist)
  // Let the players finish any pending agreement. Never edit a quoted action
  // or rewind context while someone is deciding whether to accept it.
  if (match.nextAction || match.rewind) throw new Blocked('pending proposal')
  const needsOutcome = match.winner && !match.winCondition
  const outcome = needsOutcome && match.reason ? historicalOutcome(match.reason) : undefined
  const result = { frames: [] as Row[], labels: [] as Label[], outcome, rebased: 0 }
  for (const { rev, label } of source.labels) {
    const original = historicalLabel(label)
    const value = convert(original)
    if (label.startsWith(captionPrefix) && value === original) continue
    check(english(value) === (label.startsWith(captionPrefix) ? english(original) : label))
    result.labels.push({ rev, label: captionPrefix + JSON.stringify(value) })
  }
  // An expired match may have only its result. Follow every retained fork,
  // including reports pinned before a rewind. Never recreate a pruned frame.
  const lastChild = new Map(source.frames.map(row => [row.parent, row.rev]))
  const parents = new Map<number, { before: ArchiveBase; after: ArchiveBase }>()
  check(match.replayExpired && match.head === -1 || source.frames.some(row => row.rev === match.head))
  for (const { rev, parent, frame } of source.frames) {
    const saved = readStored(frame)
    if (saved.playback.kind === 'legacy') throw new Blocked('missing move facts')
    const prior = parents.get(parent)
    check(rev === 0 ? parent === -1 : prior && saved.base === parent)
    const before = expandArchive(saved, rev, prior?.before)
    verifyPosition(before, saved)
    const state = migrateBoards(before, convert)
    if (needsOutcome && rev === match.head) {
      // Some old match summaries omit the outcome recorded on the final board.
      for (const board of Object.values(projectFacts(state.facts))) {
        const code = board.winCondition as WinCondition
        if (board.winner !== match.winner || !Object.hasOwn(winLabels, code) ||
            (result.outcome && result.outcome !== code)) throw new Blocked('conflicting outcome')
        result.outcome = code
      }
    }
    const caption = saved.caption && convert(saved.caption)
    let after = before
    const changed = state !== before.state || caption !== saved.caption
    if (changed || prior?.before !== prior?.after) {
      const bytes = encodePosition({ ...saved, caption }, rev, state, prior?.after)
      const encoded = readStored(bytes)
      const checked = expandArchive(encoded, rev, prior?.after)
      // Materializing also verifies the checksum and the serving projection.
      check(checked.boards.corp && checked.boards.runner)
      check(sameJSON(checked.state, state))
      if (state !== before.state) after = checked
      if (changed || !sameJSON(encoded.delta, saved.delta)) {
        result.frames.push({ rev, parent, frame: bytes })
        if (!changed) result.rebased++
      }
    }
    if (lastChild.get(parent) === rev) parents.delete(parent)
    if (lastChild.has(rev)) parents.set(rev, { before, after })
  }
  if (needsOutcome && !result.outcome) throw new Blocked('unknown outcome')
  return result
}

async function read(db: pg.Client, id: string, locked = false): Promise<Snapshot | undefined> {
  const lock = locked ? ' FOR UPDATE' : ''
  const { rows: [match] } = await db.query<{ data: string }>('SELECT data FROM matches WHERE id=$1' + lock, [id])
  if (!match) return
  const { rows: frames } = await db.query<Row>(
    'SELECT rev,parent,frame FROM steps WHERE id=$1 AND octet_length(frame)>0 ORDER BY rev' + lock, [id])
  const { rows: labels } = await db.query<Label>(
    'SELECT rev,label FROM decisions WHERE id=$1 AND label IS NOT NULL ORDER BY rev' + lock, [id])
  return { data: match.data, frames, labels }
}

// Players can keep playing during the scan. Use the same match lock as the
// server and compare all source rows before making a single atomic change.
async function apply(db: pg.Client, match: Match, source: Snapshot, changes: ReturnType<typeof plan>) {
  const { id } = match
  await db.query('BEGIN')
  try {
    if (!isDeepStrictEqual(await read(db, id, true), source)) {
      await db.query('ROLLBACK')
      return false
    }
    match.recordingEpoch = (match.recordingEpoch ?? 0) + 1
    if (changes.outcome) match.winCondition = changes.outcome
    await db.query('UPDATE matches SET data=$2 WHERE id=$1', [id, JSON.stringify(match)])
    for (let i = 0; i < changes.frames.length; i += 64) {
      const batch = changes.frames.slice(i, i + 64)
      const r = await db.query(`UPDATE steps SET frame=f.bytes
        FROM unnest($2::int[], $3::bytea[]) AS f(rev,bytes)
        WHERE steps.id=$1 AND steps.rev=f.rev`, [id, batch.map(r => r.rev), batch.map(r => r.frame)])
      check(r.rowCount === batch.length)
    }
    for (const { rev, label } of changes.labels) {
      const r = await db.query('UPDATE decisions SET label=$3 WHERE id=$1 AND rev=$2', [id, rev, label])
      check(r.rowCount === 1)
    }
    await db.query('COMMIT')
    return true
  } catch (error) {
    await db.query('ROLLBACK')
    throw error
  }
}

export async function migrateMessages(db: pg.Client, write = false) {
  const counts = { unchanged: 0, changed: 0, retained: 0, frames: 0, rebased: 0, labels: 0, outcomes: 0,
    stale: 0, blocked: [] as { id: string; reason: string }[] }
  let after = ''
  for (;;) {
    const { rows } = await db.query<{ id: string }>('SELECT id FROM matches WHERE id>$1 ORDER BY id LIMIT 64', [after])
    if (!rows.length) return counts
    for (const { id } of rows) {
      after = id
      let source: Snapshot | undefined
      await db.query('BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY')
      try { source = await read(db, id) }
      finally { await db.query('ROLLBACK') }
      if (!source) { counts.stale++; continue }
      let match: Match, changes: ReturnType<typeof plan>
      try {
        match = JSON.parse(source.data)
        check(match.id === id)
        changes = plan(match, source)
      } catch (error) {
        counts.blocked.push({ id, reason: error instanceof Blocked ? error.message : 'invalid recording' })
        continue
      }
      counts.retained += source.frames.length
      if (!changes.frames.length && !changes.labels.length && !changes.outcome) { counts.unchanged++; continue }
      if (write && !await apply(db, match, source, changes)) { counts.stale++; continue }
      counts.changed++
      counts.frames += changes.frames.length
      counts.rebased += changes.rebased
      counts.labels += changes.labels.length
      if (changes.outcome) counts.outcomes++
    }
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const connectionString = process.env.DATABASE_URL
    const args = process.argv.slice(2)
    if (!connectionString || args.length > 1 || (args.length && !['--dry-run', '--apply'].includes(args[0]))) throw Error()
    const write = args[0] === '--apply'
    const db = new pg.Client({ connectionString, application_name: 'trace7-migrate-messages' })
    db.on('error', () => { process.exitCode = 2 })
    await db.connect()
    try {
      const counts = await migrateMessages(db, write)
      console.log(JSON.stringify({ apply: write, ...counts }))
      if ((counts.stale || counts.blocked.length) && !process.exitCode) process.exitCode = 1
    } finally { await db.end() }
  } catch {
    // Database errors can contain private hands, captions or credentials.
    console.error('Could not migrate messages. Check DATABASE_URL, access and arguments (--dry-run or --apply).')
    process.exitCode = 2
  }
}
