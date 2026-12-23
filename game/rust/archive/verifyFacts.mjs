// Independent TypeScript oracle for retained v3 branches. Run offline in
// a private directory. Only anonymous ordinals and hashes leave this process.
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { createInterface } from 'node:readline'
import { factReader, viewerBit } from '../../engine/observables.ts'
import { restoreView } from '../../engine/recordedMessages.ts'
import { readStored, expandArchive, positionRecord, projectedBoardReader } from '../../server/boardStorage.ts'
import { positionEncoder } from '../../server/positionJSON.ts'

const expandedFields = [
  'logMessages', 'log', 'events', 'resources', 'clickChanges', 'statChanges',
  'advancements', 'boardReceipts', 'receipts', 'resultCause', 'resultAction',
  'cascades', 'run', 'agendaWin', 'failedDraw', 'incomingDamage', 'flatline',
]

function transcript(compact) {
  // Consecutive positions share subtrees. The browser expands in place.
  const view = restoreView({ ...structuredClone(compact), actions: [] })
  return Object.fromEntries(expandedFields.filter(k => k in view).map(k => [k, view[k]]))
}

function proof(path, expanded) {
  const [header, ...lines] = readFileSync(path, 'utf8').trimEnd().split('\n')
  const { head, replayExpired, winner } = JSON.parse(header)
  if (!lines.length) {
    if (head !== -1 || !replayExpired) throw Error('Missing head')
    return []
  }
  const rows = lines.map(line => {
    const [rev, parent, side, frame] = line.split('\t')
    return { rev: Number(rev), parent: Number(parent), side, frame }
  })
  const lastChild = new Map(rows.map(({parent, rev}) => [parent, rev]))
  const bases = new Map()
  const canonical = positionEncoder()
  const views = Object.entries(viewerBit).map(([seat, bit]) => ({
    bit, read: factReader(seat), validate: projectedBoardReader(),
  }))
  let found = false, previous = -1
  return rows.map(({rev, parent, side, frame}) => {
    const saved = readStored(Buffer.from(frame, 'base64'))
    if (rev <= previous || (saved.base ?? -1) !== parent || (rev && saved.playback.actor !== side))
      throw Error('Branch')
    const base = expandArchive(saved, rev, bases.get(parent))
    const { state } = base
    const record = canonical(positionRecord(rev, state, saved)).bytes
    if (createHash('sha256').update(record).digest('base64url') !== saved.hash)
      throw Error('Checksum')
    if (lastChild.has(rev)) bases.set(rev, base)
    if (lastChild.get(parent) === rev) bases.delete(parent)
    const { audience } = state.facts
    if ((audience & 3) !== 3) throw Error('Players')
    const hash = createHash('sha256')
    for (const { bit, read, validate } of views) {
      const board = read(state.facts)
      if (!board) continue
      hash.update(Uint8Array.of(bit))
      if (expanded) {
        hash.update(canonical(transcript(validate(board))).bytes)
      } else {
        // Include every audience-selected fact before either runtime
        // transforms captions, redacts handles or trims any fields.
        hash.update(canonical(board).bytes)
        validate(board)
      }
      if (rev === head && (board.winner ?? null) !== (winner ?? null)) throw Error('Outcome')
    }
    previous = rev
    found ||= rev === head
    if (rev === rows.at(-1).rev && !found) throw Error('Head')
    return [rev, parent, audience, hash.digest('base64url')]
  })
}

const [directory, mode, ...extra] = process.argv.slice(2)
if (!directory || (mode !== undefined && mode !== '--expanded') || extra.length)
  throw Error('Usage: verifyFacts.mjs DIRECTORY [--expanded] with numeric ordinals on stdin')
for await (const id of createInterface({ input: process.stdin })) {
  if (!/^\d+$/.test(id)) throw Error('Expected a snapshot ordinal')
  try {
    console.log(JSON.stringify([id, proof(join(directory, id + '.play'), mode === '--expanded')]))
  } catch (error) {
    const kind = ['Missing head', 'Branch', 'Checksum', 'Players', 'Outcome', 'Head'].includes(error.message)
      ? error.message : 'TypeScript reader'
    console.error(id, kind)
    process.exitCode = 1
  }
}
