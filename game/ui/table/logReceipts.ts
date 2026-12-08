import type { StructuredLog } from '../../engine/logMessages.ts'
import type { ChangeRow, ChangeStep } from './changeSummary.ts'

export type Receipt = Pick<ChangeStep, 'step' | 'rows' | 'cascades'> & { standalone: boolean }

// Ordinals belong to the viewer. Work backwards from the same position for
// a short ribbon, a partial transcript, and a fully loaded match log.
export function logReceipts(lines: StructuredLog[], logCount: number | undefined, history: ChangeStep[]) {
  const receipts = new Map<number, Receipt[]>()
  for (const batch of history.toReversed()) {
    const newer = logCount !== undefined && batch.logCount !== undefined ? logCount - batch.logCount : 0
    const end = lines.length - newer
    const added = batch.newLines ?? 0
    if (end < 0 || end > lines.length || (!end && added)) continue
    const messages = lines.slice(Math.max(0, end - added), end)
    const parts = new Map<number, ChangeRow[]>()
    const separate: ChangeRow[] = []
    for (const row of batch.rows) {
      // A draw's caption already includes the count and source. Only the
      // drawing player's projection supplies links, even for repeated draws.
      if (row.drawAt !== undefined && !row.faces?.length) continue
      if (!row.destination && !row.faces?.length && !row.revealed && !row.award) {
        if (!row.deltas.length && messages.some(m => m.raw === row.label ||
          m.raw.toLowerCase() === row.side + ' ' + row.label.toLowerCase())) continue
        if (row.label === 'Gain credit' && row.deltas.length === 1 && row.deltas[0].amount === 1 &&
            messages.some(m => m.raw === row.side + ' gains 1 credit')) continue
      }
      // A change without a known cause can span several events. Give it
      // its own line so it cannot look like part of a later draw.
      const ordinal = row.logAt ?? row.drawAt
      if (ordinal === undefined && (added !== 1 || row.inferred)) {
        separate.push(row)
        continue
      }
      const at = ordinal !== undefined && batch.logCount !== undefined
        ? end - (batch.logCount - ordinal) : end
      if (at <= 0 || at > end) continue
      const rows = parts.get(at) ?? []
      rows.push(row)
      parts.set(at, rows)
    }
    function append(at: number, rows: ChangeRow[], standalone: boolean) {
      const list = receipts.get(at) ?? []
      const cascades = at === end && (!standalone || !parts.has(end)) ? batch.cascades : undefined
      list.push({ step: batch.step, rows, cascades, standalone })
      receipts.set(at, list)
    }
    for (const [at, rows] of parts) append(at, rows, false)
    if (separate.length || (batch.cascades?.length && !parts.has(end))) append(end, separate, true)
  }
  return receipts
}
