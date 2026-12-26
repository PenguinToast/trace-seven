import { gain } from '../../engine/logMessages.ts'
import type { Message } from '../../engine/messages.ts'
import { sameJSON } from '../../engine/playbackDelta.ts'
import { reportsGain, type ChangeRow, type ChangeStep } from './changeSummary.ts'
import { playWithGain, type PricedLog } from './logReceipts.ts'

export type IncomingLog = PricedLog & { at: number }
export type RecapEntry = {
  entry: PricedLog
  at: number
  turn: number
  count: number
  server?: Message
  played?: Message
  encounter?: Message
  drawn?: number
  paid?: number
  gained?: number
  fullBreak?: boolean
  refund?: boolean
  payout?: PricedLog
  net?: number
}

// Use the slots in the visible announcement, never the installed card,
// its current position or the viewer's private draw details.
function caption(entry: RecapEntry) {
  const { message } = entry.entry
  const action = message.key === '@join' ? message.args?.[0] : message
  if (typeof action !== 'object') return
  const { server, card, n } = action.args ?? {}
  switch (action.key) {
    case 'Corp installs ice protecting {server}':
    case 'Corp installs a card in {server}':
    case 'Runner runs {server}':
      if (typeof server === 'object') entry.server = server
      break
    case 'Corp plays {card}':
    case 'Runner plays {card}':
      if (typeof card === 'object' && card.key === '@card') entry.played = card
      break
    case 'Encounter {card}':
      if (typeof card === 'object' && card.key === '@card') entry.encounter = card
      break
    case 'Corp draws {n} card':
    case 'Corp draws {n} cards':
    case 'Runner draws {n} card':
    case 'Runner draws {n} cards':
      if (typeof n === 'number' && n > 0) entry.drawn = n
  }
}

function amounts(item: RecapEntry, rows: ChangeRow[]) {
  for (const row of rows) {
    if (row.side !== item.entry.side) continue
    for (const d of row.deltas) {
      if (d.side !== row.side) continue
      if (d.reason === 'paid' && d.amount < 0 &&
          (d.kind === 'credits' || d.kind === 'runCredits' || d.kind === 'storedCredits')) {
        item.paid = (item.paid ?? 0) - d.amount
      } else if (d.kind === 'credits' && !d.reason && d.amount > 0 &&
          (sameJSON(item.entry.message, gain(d.side, d.amount)) || reportsGain(item.entry, d))) {
        item.gained = d.amount
        if (d.activation === 'refund' && row.captioned) item.refund = true
      }
    }
  }
}

// Match only a direct play and its own payout, just as in OpponentPlay.
// A card-funded cost is still a cost but does not leave the credit pool.
function foldPayout(item: RecapEntry, next: IncomingLog, rows: ChangeRow[], payout: ChangeRow[], step: number) {
  if (!item.paid || next.side !== item.entry.side || next.clickCost) return false
  if (item.entry.action && next.action && item.entry.action.key !== next.action.key) return false
  const play = { step, rows, standalone: false }
  const merged = playWithGain(play, item.at, next, { ...play, rows: payout })
  if (!merged) return false
  item.payout = next
  item.gained = payout[0].deltas[0].amount
  if (rows.every(r => r.deltas.every(d => d.side === next.side && d.kind === 'credits' && d.reason === 'paid')))
    item.net = item.gained - item.paid
  return true
}

// Only run when the log is hidden. Read this one projected decision and
// keep three compact entries, without retaining boards or receipt arrays.
export function appendRecap(previous: RecapEntry[], incoming: IncomingLog[], batch: ChangeStep) {
  if (!incoming.length) return []
  const byCaption = new Map<number, ChangeRow[]>()
  for (const row of batch.rows) {
    if (!row.logAt || row.standalone || row.inferred) continue
    const rows = byCaption.get(row.logAt)
    if (rows) rows.push(row)
    else byCaption.set(row.logAt, [row])
  }
  const result = previous.slice(-3)
  for (let i = 0; i < incoming.length; i++) {
    const { at, ...entry } = incoming[i]
    const item: RecapEntry = { entry, at, turn: batch.turn, count: 1 }
    caption(item)
    const rows = byCaption.get(at) ?? []
    const grouped = batch.breaks?.find(b => b.last === at)
    if (grouped) item.fullBreak = true
    amounts(item, grouped?.replaced ?? rows)
    const next = incoming[i + 1]
    if (item.played && next?.at === at + 1 && !batch.cascades?.length &&
        foldPayout(item, next, rows, byCaption.get(next.at) ?? [], batch.step)) i++

    // A different click price, a turn boundary, or a caption omitted from
    // this preview interrupts the run. Never coalesce triggered payouts.
    const last = result.at(-1)
    if (last && at > 0 && at === last.at + 1 && item.turn === last.turn &&
        entry.clickCost && !entry.action && entry.cause?.kind === 'rule' &&
        (entry.cause.rule === 'draw' || entry.cause.rule === 'credit') &&
        item.gained === last.gained && item.paid === last.paid && sameJSON(last.entry, entry)) {
      item.count += last.count
      result.pop()
    }
    if (result.length === 3) result.shift()
    result.push(item)
  }
  return result
}
