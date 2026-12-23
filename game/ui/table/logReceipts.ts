import { cardAlias, joinMessages, labeled, msg } from '../../engine/messages.ts'
import { clicks, credits, line, text, type StructuredLog } from '../../engine/logMessages.ts'
import { sameJSON } from '../../engine/playbackDelta.ts'
import { logPrice } from './logPrice.ts'
import { reportsGain, type ChangeRow, type ChangeStep } from './changeSummary.ts'

export type Receipt = Pick<ChangeStep, 'step' | 'rows' | 'cascades'> & {
  standalone: boolean
  movements?: { offset: number; row: ChangeRow }[]
}

export type PricedLog = StructuredLog & { clickCost?: number }
export const clickCostLabel = (cost: number) => msg('Spend {0}', clicks(cost))

// In an expanded play receipt, show the debit and payout side by side.
// Fold only a pure gain from this exact play, never a triggered payout.
export function playWithGain(play: Receipt, at: number, line: StructuredLog, payout: Receipt) {
  if (line.cause?.kind !== 'card' || play.standalone || payout.standalone ||
      payout.cascades || payout.rows.length !== 1) return
  const { side, label, labelMessage, logAt, deltas, ...other } = payout.rows[0]
  const cost = play.rows.at(-1)
  if (!cost || cost.price || cost.side !== side || !labelMessage || !sameJSON(cost.labelMessage, labelMessage) ||
      Object.values(other).some(v => v !== undefined) || deltas.length !== 1 || !reportsGain(line, deltas[0])) return
  const { playEvent, playAt } = line.cause
  if (playEvent !== undefined) {
    if (!cost.deltas.some(d => d.reason === 'paid' && d.cause?.kind === 'event' && d.cause.event === playEvent)) return
  } else if (playAt !== at) return
  return { ...play, rows: [...play.rows.slice(0, -1), { ...cost, deltas: cost.deltas.concat(deltas) }] }
}

// Show the cost on the action itself, even with details collapsed. Apply
// it after folding play notes and before grouping identical captions.
export function clickCaptions(history: ChangeStep[]) {
  const costs = new Map(history.flatMap(batch => batch.clickCosts ?? []))
  return (entry: StructuredLog, at: number): PricedLog => {
    const clickCost = costs.get(at)
    return clickCost && clickCost > 0 ? { ...entry, clickCost } : entry
  }
}

// An ability may spend its click, stop for a target, then collect the
// credits. Keep both original captions and their receipt addresses. Fold
// only a fully disclosed direct payment of that exact activation. A gap,
// additional receipt or intervening caption must retain its own position.
export function activationCaptions(lines: StructuredLog[], logCount: number | undefined,
  history: ChangeStep[], receipts: Map<number, Receipt[]>) {
  const combined = new Map<number, StructuredLog>()
  if (logCount === undefined) return combined
  const start = logCount - lines.length + 1
  for (const batch of history) for (const { at, amount, action, side } of batch.activationClicks ?? []) {
    const index = at - start
    if (!action?.key || action.kind !== 'ability' || !action.uid || index < 0 || index + 1 >= lines.length ||
        receipts.has(index + 1)) continue
    const click = lines[index], paid = lines[index + 1]
    if (![click, paid].every(l => l.kind === 'economy' && l.side === side &&
        sameJSON(l.action, action) && l.cause?.kind === 'card' && l.cause.id === action.id && l.cause.uid === action.uid)) continue
    const parts = receipts.get(index + 2)
    if (parts?.length !== 1) continue
    const [receipt] = parts
    if (receipt.standalone || receipt.movements || receipt.cascades || !receipt.rows.length) continue
    const shares = receipt.rows.flatMap(row => row.deltas)
    const source = shares[0]?.sourceMessage
    if (!source || !receipt.rows.every(row => row.logAt === at + 1 && row.deltas.length && !row.inferred) ||
        !shares.every(d => d.reason === 'paid' && d.amount < 0 && d.side === side && d.owner === at + 1 &&
          d.cause?.kind === 'event' && sameJSON(d.action, action) && d.sourceId === action.id &&
          (!d.sourceUid || d.sourceUid === action.uid) && !d.activation && sameJSON(d.sourceMessage, source))) continue
    const total = -shares.reduce((n, share) => n + share.amount, 0)
    const cost = text(side === 'corp' ? 'Corp spends {clicks} and {credits}' : 'Runner spends {clicks} and {credits}',
      { clicks: clicks(-amount), credits: credits(total) })
    combined.set(index, { ...click, ...line(side, 'economy', cost, source) })
  }
  return combined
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
    // The transcript already resolved this copy's play in the viewer's
    // history. Strip just the note's repeated source, not the play's context.
    const { 0: card, 1: suffix, 2: extra } = note.message.args ?? {}
    if (!play.side || note.side !== play.side || note.message.key !== '@join' ||
        typeof card !== 'object' || card.key !== '@card' || typeof suffix !== 'object' || extra !== undefined) continue
    const previous = captions.get(at) ?? play
    captions.set(at, { ...previous, ...line(play.side, play.kind, previous.message, suffix) })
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
    const position = (ordinal: number) => end - (batch.logCount! - ordinal)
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
      const index = position(price.at)
      if (index <= 0 || index > end) continue
      const side = lines[index - 1].side
      if (!side) continue
      at(index).rows.push({ side, ...logPrice(price), logAt: price.at, deltas: [] })
    }
    // A silent bank change has no caption. Preserve its order in the
    // ledger without assigning it to a withdrawal. The same applies to
    // a triggered deposit whose run-start caption has already passed.
    let latest = 0
    const bank: ChangeRow[] = []
    function flushBank(index: number) {
      if (bank.length && index >= 0) append(index, { step: batch.step, rows: bank.slice(), standalone: true })
      bank.length = 0
    }
    for (const row of batch.rows.flatMap(details)) {
      const ordinal = row.logAt ?? row.drawAt
      if (batch.logCount !== undefined && row.deltas.length) {
        if (row.standalone === 'bank' || (ordinal !== undefined && ordinal < latest &&
            row.deltas.every(d => d.kind === 'storedCredits' && d.amount > 0 && !d.reason))) {
          if (ordinal === undefined || position(ordinal) > 0) bank.push(ordinal === undefined ? row : { ...row, logAt: undefined })
          continue
        }
        if (ordinal !== undefined && ordinal > latest) {
          flushBank(position(ordinal) - 1)
          latest = ordinal
        }
      }
      if (ordinal === undefined || batch.logCount === undefined) {
        // A silent movement or an inferred change is not a consequence
        // of an unrelated draw, even if that is the only visible line.
        separate.rows.push(row)
        continue
      }
      const index = position(ordinal)
      if (index <= 0 || index > end) continue
      // Link to the same seat-local ordinal as the debit. Keep the
      // original caption and receipt available until the action resolves.
      if (row.movement) {
        const owner = position(row.movement.owner)
        if (owner > 0 && owner < index) (at(owner).movements ??= []).push({ offset: index - owner, row })
      }
      const line = lines[index - 1]
      if (!row.destination && !row.faces?.length && !row.revealed && !row.award && !row.deltas.length &&
          sameJSON(line.message, row.logMessage?.message ?? row.labelMessage)) continue
      at(index).rows.push(row)
    }
    flushBank(end)
    for (const cascade of batch.cascades ?? []) {
      const ordinal = typeof cascade.owner === 'number' ? cascade.owner : undefined
      const index = ordinal && batch.logCount !== undefined ? position(ordinal) : undefined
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
        if (receipt.movements) (earlier.movements ??= []).push(...receipt.movements)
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
