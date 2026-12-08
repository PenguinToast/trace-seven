import { cards } from '../../catalog.ts'
import { cardName, joinMessages, labeled, msg } from '../../engine/messages.ts'
import type { StructuredLog } from '../../engine/logMessages.ts'
import type { ChangeRow, ChangeStep } from './changeSummary.ts'

export type Receipt = Pick<ChangeStep, 'step' | 'rows' | 'cascades'> & { standalone: boolean }

// Keep the effect cue together on the board. In the transcript a cost
// belongs to the play or payment, even if the same card later pays out.
function details(row: ChangeRow): ChangeRow[] {
  if (row.drawAt !== undefined && !row.faces?.length) return []
  const cost = row.activations && row.activations.length > 1
    ? { ...row, ...labeled(joinMessages([row.labelMessage ?? cardName(row.label), msg('Total paid')])) }
    : row
  const split = row.costAt !== row.logAt && row.deltas.some(d => d.reason === 'paid') &&
    (row.costAt !== undefined || row.deltas.some(d => d.kind === 'credits' && !d.reason))
  if (!split) return row.captioned ? [] : [cost]
  const payment = { ...cost, logAt: row.costAt, deltas: row.deltas.filter(d => d.reason === 'paid') }
  if (row.captioned) return [payment]
  return [payment, { ...row, destination: undefined, deltas: row.deltas.filter(d => d.reason !== 'paid') }]
}

// Ordinals belong to the viewer. Work backwards from the same position for
// a short ribbon, a partial transcript, and a fully loaded match log.
export function logReceipts(lines: StructuredLog[], logCount: number | undefined, history: ChangeStep[]) {
  const receipts = new Map<number, Receipt[]>()
  for (const batch of history.toReversed()) {
    const newer = logCount !== undefined && batch.logCount !== undefined ? logCount - batch.logCount : 0
    const end = lines.length - newer
    const added = batch.newLines ?? 0
    if (end < 0 || end > lines.length || (!end && added)) continue
    const parts = new Map<number, Receipt>()
    const separate: Receipt = { step: batch.step, rows: [], standalone: true }
    function at(index: number) {
      let part = parts.get(index)
      if (!part) parts.set(index, part = { step: batch.step, rows: [], standalone: false })
      return part
    }
    for (const row of batch.rows.flatMap(details)) {
      const ordinal = row.logAt ?? row.drawAt
      if (ordinal === undefined || batch.logCount === undefined) {
        // A silent movement or an inferred change is not a consequence
        // of an unrelated draw, even if that is the only visible line.
        separate.rows.push(row)
        continue
      }
      const index = end - (batch.logCount - ordinal)
      if (index <= 0 || index > end) continue
      const line = lines[index - 1]
      if (!row.destination && !row.faces?.length && !row.revealed && !row.award && !row.deltas.length &&
          (line.raw === row.label || line.raw.toLowerCase() === row.side + ' ' + row.label.toLowerCase())) continue
      at(index).rows.push(row)
    }
    for (const cascade of batch.cascades ?? []) {
      let ordinal = typeof cascade.owner === 'number' ? cascade.owner : undefined
      // Older recordings predate seat-local instruction ownership.
      if (cascade.owner === undefined) {
        const fired = cascade.rows.findLast(r => r.status === 'fired' || r.status === 'resolving')
        const caption = fired && cards[cascade.ice.id]?.title + ' · ' + fired.label
        const matches = batch.rows.filter(r => r.logAt && r.logMessage?.kind === 'ice' && r.logMessage.raw === caption)
        if (matches.length === 1) ordinal = matches[0].logAt
      }
      const index = ordinal && batch.logCount !== undefined ? end - (batch.logCount - ordinal) : undefined
      if (index !== undefined && (index <= 0 || index > end)) continue
      const part = index === undefined ? separate : at(index)
      const cascades = part.cascades ??= []
      cascades.push(cascade)
    }
    function append(index: number, receipt: Receipt) {
      const list = receipts.get(index) ?? []
      const earlier = !receipt.standalone && list.find(r => !r.standalone)
      if (earlier) {
        earlier.rows.push(...receipt.rows)
        if (receipt.cascades) (earlier.cascades ??= []).push(...receipt.cascades)
      } else if (receipt.standalone) list.push(receipt)
      else list.unshift(receipt)
      receipts.set(index, list)
    }
    for (const [index, part] of parts) append(index, part)
    if (separate.rows.length || separate.cascades?.length) append(end, separate)
  }
  return receipts
}
