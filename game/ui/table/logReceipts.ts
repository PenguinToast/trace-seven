import { cardAlias, creditMessage, joinMessages, labeled, msg } from '../../engine/messages.ts'
import { clicks, line, plays, type StructuredLog } from '../../engine/logMessages.ts'
import { stableJSON } from '../../stableJSON.ts'
import type { ChangeRow, ChangeStep } from './changeSummary.ts'

export type Receipt = Pick<ChangeStep, 'step' | 'rows' | 'cascades'> & { standalone: boolean }

export type PricedLog = StructuredLog & { clickCost?: number }
export const clickCostLabel = (cost: number) => msg('Spend {0}', clicks(cost))

// Show the cost on the action itself, even with details collapsed. Apply
// it after folding play notes and before grouping identical captions.
export function clickCaptions(history: ChangeStep[]) {
  const costs = new Map(history.flatMap(batch => batch.clickCosts ?? []))
  return (entry: StructuredLog, at: number): PricedLog => {
    const clickCost = costs.get(at)
    return clickCost && clickCost > 0 ? { ...entry, clickCost } : entry
  }
}

// Keep both ordinals in the recording. Fold a later note only while its
// play is in this window and its own row has no attached receipt to show.
export function playCaptions(lines: StructuredLog[], logCount: number | undefined, receipts: Map<number, Receipt[]>) {
  const captions = new Map<number, StructuredLog | null>()
  if (logCount === undefined) return captions
  const first = logCount - lines.length + 1
  for (const [i, note] of lines.entries()) {
    const at = note.playAt
    if (at === undefined || at < first || at >= first + i || receipts.get(i + 1)?.some(r => !r.standalone)) continue
    const play = lines[at - first]
    // Require a two-part source caption and the matching public card reference.
    const { 0: card, 1: suffix, 2: extra } = note.message.args ?? {}
    if (!play.side || note.side !== play.side || note.message.key !== '@join' ||
        typeof card !== 'object' || card.key !== '@card' || typeof suffix !== 'object' || extra !== undefined) continue
    // A card can grant another play. The note belongs to the played
    // card, never to the granting card at the end of the caption.
    const source = play.message.args?.[1]
    const action = plays(play.side, card)
    const expected = typeof source === 'object' && source.key === '@card' ? joinMessages([action, source]) : action
    if (stableJSON(play.message) !== stableJSON(expected)) continue
    const previous = captions.get(at) ?? play
    captions.set(at, line(play.side, play.kind, previous.message, suffix))
    captions.set(first + i, null)
  }
  return captions
}

// Keep the effect cue together on the board. In the transcript a cost
// belongs to the play or payment, even if the same card later pays out.
function details(row: ChangeRow): ChangeRow[] {
  if (row.drawAt !== undefined && !row.faces?.length) return []
  // A legacy balance can still animate, but has no verified caption.
  if (row.captioned || row.standalone === 'legacy') return []
  if (!row.activations || row.activations.length < 2) return [row]
  return [{ ...row, ...labeled(joinMessages([row.labelMessage ?? cardAlias(row.label), msg('Total paid')])) }]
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
    for (const price of batch.prices ?? []) {
      if (batch.logCount === undefined) continue
      const index = end - (batch.logCount - price.at)
      if (index <= 0 || index > end) continue
      const side = lines[index - 1].side
      if (!side) continue
      const total = creditMessage(price.paid)
      const change = price.base === price.paid ? total : joinMessages([creditMessage(price.base), total], ' → ')
      const labels = [joinMessages([msg('Cost'), change], ' ')]
      for (const { label, amount } of price.parts)
        labels.push(joinMessages([label, msg('{0}₡', (amount > 0 ? '+' : '−') + Math.abs(amount))], ' '))
      if (price.extra) labels.push(price.extra)
      at(index).rows.push({ side, ...labeled(joinMessages(labels)), price: true, logAt: price.at, deltas: [] })
    }
    const rows = batch.rows.flatMap(details)
    for (const [i, row] of rows.entries()) {
      const ordinal = row.logAt ?? row.drawAt
      // Multiple deposits can share the run caption or happen after an
      // order prompt. Keep each with its payout in ledger order, even
      // when the caption precedes another copy's payout.
      const next = rows[i + 1], deposit = row.deltas[0]
      if (batch.logCount !== undefined && next?.logAt &&
          (row.standalone === 'bank' || ordinal !== undefined && (rows[i - 1]?.logAt ?? 0) > ordinal) &&
          deposit?.kind === 'storedCredits' && deposit.amount > 0 &&
          next.deltas.some(d => d.kind === 'storedCredits' && d.amount < 0 && !d.reason && d.bank === deposit.bank) &&
          next.deltas.some(d => d.kind === 'credits' && d.amount > 0)) {
        const before = end - (batch.logCount - next.logAt) - 1
        if (before >= 0) append(before, { step: batch.step, rows: [row], standalone: true })
        continue
      }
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
      const ordinal = typeof cascade.owner === 'number' ? cascade.owner : undefined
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
