import { isDeepStrictEqual } from 'node:util'
import { pathToFileURL } from 'node:url'
import { deflateSync, inflateSync } from 'node:zlib'
import type pg from 'pg'
import { validMessage } from '../engine/legacyMessages.ts'
import { english, validMessageData, type Message } from '../engine/messages.ts'
import { compactFrame, restoreFrame, restoreView } from '../engine/recordedMessages.ts'
import { compactReplayVersion } from '../protocol.ts'
import { promoteFrame, promoteView, replayCaption } from '../engine/promoteReplay.ts'
import { fullyStructured, unresolvedSelection } from '../engine/replaySelection.ts'
import type { Side } from '../types.ts'
import { isStored } from './boardStorage.ts'
import { actionMessage } from './history.ts'
import { privateBoard } from './model.ts'
import type { Move } from './recording.ts'
import { runRecordingMaintenance, withRecordingLock } from './recordingMaintenance.ts'

type Row = { id: string; rev: number; parent: number; side: Side | null; frame: Buffer; key: string | null; label: string | null }
type Change = Row & { updated: Buffer; nextKey: string | null; clearLabel: boolean; parentFrame?: Buffer }

// Older recovery inputs can still be watched. Only extend a supported
// semantic move. Keep the original JSON bytes of its private payload.
function readMove(key: string): Move | undefined {
  let move: Move
  try { move = JSON.parse(key) } catch { return }
  const input = move?.input
  if (typeof move?.key !== 'string' || !input || !Array.isArray(input.route)) return
  if ('choice' in input ? typeof input.choice === 'string' : typeof input.control === 'string') return move
}

// Only the top-level display field can change. Scanning JSON delimiters outside
// string tokens preserves every byte of any private input and unknown fields.
function replaceLabelMessage(key: string, replacement: string) {
  let depth = 0, start = -1, end = -1
  for (const match of key.matchAll(/"(?:\\.|[^"\\])*"|[{}\[\]]/g)) {
    const [token] = match
    if (token[0] === '"') {
      if (depth !== 1 || JSON.parse(token) !== 'labelMessage') continue
      const after = match.index! + token.length
      const colon = /^\s*:\s*/.exec(key.slice(after))
      if (!colon) continue
      if (start !== -1) throw Error('Duplicate recorded decision message')
      start = after + colon[0].length
      if (key[start] !== '{') throw Error('Invalid recorded decision message')
    } else if (token === '{' || token === '[') {
      depth++
    } else {
      depth--
      if (depth === 1 && start !== -1 && end === -1) end = match.index! + 1
    }
  }
  if (end === -1) throw Error('Missing recorded decision message')
  return key.slice(0, start) + replacement + key.slice(end)
}

type DecisionRow = Pick<Row, 'rev' | 'parent' | 'side' | 'key' | 'label'>
type LoadParent = () => Buffer | undefined | Promise<Buffer | undefined>

async function recoverSelection(loadParent: LoadParent, row: DecisionRow, move: Move, original: Message) {
  const { side, parent } = row
  const input = move.input
  if ((side !== 'corp' && side !== 'runner') || parent < 0 || parent >= row.rev ||
      !('choice' in input) || !Array.isArray(input.picks) || !input.picks.length ||
      input.picks[0] !== input.choice || new Set(input.picks).size !== input.picks.length) return
  const generation = /^\d+\./.exec(move.key)?.[0]
  if (!generation) return
  const frame = await loadParent()
  if (!frame || isStored(frame)) return
  const recording = JSON.parse(inflateSync(frame).toString())
  const compact = recording.formatVersion === compactReplayVersion
  if (recording.formatVersion !== undefined && !compact) return
  if (move.parentDigest !== undefined && move.parentDigest !== recording.digest) return
  const menu: unknown = recording.menu
  if (!Array.isArray(menu) || !menu.every(id => typeof id === 'string')) return
  const own = recording.frame?.[side]
  if (!own || own.side !== side || own.decision !== side) return
  const view = privateBoard(compact ? restoreView(own) : own, side)
  promoteView(view, true)
  const { actions, pickGroup, pickProgress } = view
  if (!pickGroup || (pickGroup.commit !== 'Trash' && pickGroup.commit !== 'Advance') || pickProgress?.orderedPrints ||
      (pickProgress && input.picks.length > pickProgress.limit - pickProgress.picked.length) ||
      actions.length !== menu.length) return
  const byKey = new Map(actions.map(action => [action.key, action]))
  const byId = new Map<string, (typeof actions)[number]>()
  for (const [index, id] of menu.entries()) {
    const action = byKey.get(generation + index)
    if (!action || byId.has(id)) return
    byId.set(id, action)
  }
  // The archived picks are semantic menu identities. Only emit the displayed
  // labels of their matching actions, in the recorded selection order.
  const keys: string[] = []
  for (const id of input.picks) {
    const action = byId.get(id)
    if (!action || action.triggerIncome || (action.kind !== 'select' && !action.cardPick)) return
    keys.push(action.key)
  }
  if (keys[0] !== move.key) return
  const message = actionMessage(view, move.key, { pickKeys: keys })
  if (message.key === '@join' && validMessage(message, english(original)) && fullyStructured(message))
    return { message, frame }
}

// Shared by standalone caption promotion and the one-pass board migration.
// Only read the original parent when resolving an ambiguous group selection.
export async function promoteDecision(row: DecisionRow, loadParent: LoadParent,
    serialize: (value: Message) => string = JSON.stringify) {
  const { key, label } = row
  const move = key && readMove(key)
  if (!move || (move.labelMessage === undefined && label === null))
    return { nextKey: key, clearLabel: false, retired: !!key && !move }
  const saved = move.labelMessage
  if (saved !== undefined && (!validMessageData(saved) || label !== null && !validMessage(saved, label)))
    throw Error('Inconsistent recorded decision')
  const mapped = replayCaption(label ?? english(saved!), saved)
  const selected = unresolvedSelection(mapped) || mapped.key === '@legacy'
    ? await recoverSelection(loadParent, row, move, mapped) : undefined
  const message = selected?.message ?? mapped
  const json = serialize(message)
  let nextKey = key
  if (saved === undefined) {
    const at = key.lastIndexOf('}')
    nextKey = key.slice(0, at) + ',"labelMessage":' + json + key.slice(at)
  } else if (message !== saved) nextKey = replaceLabelMessage(key, json)
  return { nextKey, clearLabel: label !== null, parentFrame: selected?.frame, retired: false }
}

// Use the same lock order as rewind and retention. A frame cleared after
// planning must stay cleared, even if the match lock is available again.
async function writeBatch(db: pg.Client, changes: Change[]) {
  const result = await db.query(`
    WITH locked AS MATERIALIZED (
      SELECT id FROM matches WHERE id = ANY($1::text[]) ORDER BY id FOR UPDATE SKIP LOCKED
    ), written AS (
      UPDATE steps s SET frame=b.updated,key=b.next_key
      FROM unnest($1::text[], $2::int[], $3::bytea[], $4::bytea[], $5::text[], $6::text[], $7::text[], $8::boolean[],
        $9::bytea[], $10::int[], $11::text[]) AS b(id,rev,original,updated,old_key,next_key,label,clear_label,parent_frame,parent_rev,actor)
      JOIN locked USING (id)
      LEFT JOIN decisions d USING (id,rev)
      WHERE s.id=b.id AND s.rev=b.rev AND s.frame=b.original
        AND s.key IS NOT DISTINCT FROM b.old_key AND d.label IS NOT DISTINCT FROM b.label
        AND (b.parent_frame IS NULL OR (s.side=b.actor AND s.parent=b.parent_rev AND EXISTS (
          SELECT 1 FROM steps p WHERE p.id=s.id AND p.rev=s.parent AND p.frame=b.parent_frame)))
      RETURNING s.id,s.rev,b.clear_label
    ), stripped AS (
      UPDATE decisions d SET label=NULL FROM written w
      WHERE w.clear_label AND d.id=w.id AND d.rev=w.rev
    )
    SELECT id,rev FROM written`,
  [changes.map(c => c.id), changes.map(c => c.rev), changes.map(c => c.frame), changes.map(c => c.updated),
    changes.map(c => c.key), changes.map(c => c.nextKey), changes.map(c => c.label), changes.map(c => c.clearLabel),
    changes.map(c => c.parentFrame ?? null), changes.map(c => c.parent), changes.map(c => c.side)])
  return result.rowCount!
}

export async function promoteReplays(db: pg.Client, { apply }: { apply: boolean }) {
  return withRecordingLock(db, apply, async () => {
    const stats = { scanned: 0, needsPromotion: 0, updated: 0, busy: 0, invalid: 0,
      decisionMessages: 0, redundantLabels: 0, retiredMoves: 0, unknownMessages: 0, plannedByteChange: 0 }
    const serialize = (value: unknown) => JSON.stringify(value, (_, item) => {
      if (item?.key === '@legacy') stats.unknownMessages++
      return item
    })
    let id = '', rev = -1
    for (;;) {
      const { rows } = await db.query<Row>(`
        SELECT id,rev,steps.parent,steps.side,frame,key,label FROM steps LEFT JOIN decisions USING (id,rev)
        WHERE (id,rev)>($1,$2) AND octet_length(frame)>0
        ORDER BY id,rev LIMIT 64`, [id, rev])
      if (!rows.length) return stats
      const changes: Change[] = []
      for (const row of rows) {
        id = row.id
        rev = row.rev
        if (isStored(row.frame)) continue
        stats.scanned++
        try {
          // Keep the full envelope, including unknown recovery fields and the
          // writer stamp. Never rewrite a version we don't understand.
          const value = JSON.parse(inflateSync(row.frame).toString())
          let updated = row.frame
          const compact = value.formatVersion === compactReplayVersion
          if (value.formatVersion !== undefined && !compact) throw Error('Unsupported recording version')
          // restoreFrame expands its input in place. Count only messages in the
          // stored result, and keep the original compressed bytes on a no-op.
          const frame = compact ? restoreFrame(value.frame) : value.frame
          const changed = promoteFrame(frame, true)
          if (!compact || changed) {
            const json = serialize({ ...value, formatVersion: compactReplayVersion, frame: compactFrame(frame) })
            updated = deflateSync(json, { level: 6 })
            const check = JSON.parse(inflateSync(updated).toString())
            if (!isDeepStrictEqual(restoreFrame(check.frame), frame)) throw Error('Changed recorded board')
          } else serialize(value)
          const { nextKey, clearLabel, parentFrame, retired } = await promoteDecision(row, async () => {
            const { rows: [source] } = await db.query<{ frame: Buffer }>(
              'SELECT frame FROM steps WHERE id=$1 AND rev=$2 AND octet_length(frame)>0', [row.id, row.parent])
            return source?.frame
          }, serialize)
          if (retired) stats.retiredMoves++
          if (nextKey !== row.key) stats.decisionMessages++
          if (updated === row.frame && nextKey === row.key && !clearLabel) continue
          if (clearLabel) stats.redundantLabels++
          stats.needsPromotion++
          stats.plannedByteChange += updated.length - row.frame.length +
            Buffer.byteLength(nextKey ?? '') - Buffer.byteLength(row.key ?? '') -
            (clearLabel ? Buffer.byteLength(row.label!) : 0)
          if (apply) changes.push({ ...row, updated, nextKey, clearLabel, parentFrame })
        } catch {
          // Don't print private board data or permit one bad archive to
          // prevent independent recordings from being migrated.
          stats.invalid++
        }
      }
      if (!changes.length) continue
      const written = await writeBatch(db, changes)
      stats.updated += written
      stats.busy += changes.length - written
    }
  })
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  await runRecordingMaintenance('promotion', async (db, apply) => {
    const stats = await promoteReplays(db, { apply })
    if (stats.busy || stats.invalid) process.exitCode = 1
    return stats
  })
}
