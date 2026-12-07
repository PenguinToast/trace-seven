import type { BoardEvent, Face, ResourceChange, RunOutcome, Side, SubroutineBreak, View } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { sides } from '../../protocol.ts'
import { text } from '../symbols.ts'
import { identityName } from '../cards/names.ts'
import { awardMessage, type Award } from './agendaFeedback.ts'
import { breakMessage } from './breakFeedback.ts'
import { boardChanges, type BoardChange } from './boardChanges.ts'
import { discardName, extraPiles } from './piles.ts'
import { cardName, english, joinMessages, labeled, msg, type Message } from '../../engine/messages.ts'
import { cardLocations, fundingMessage } from './choiceLabels.ts'

export type ChangeRow = {
  side: Side
  label: string
  labelMessage?: Message
  compactLabel?: string
  logMessage?: BoardChange['logMessage']
  compactMessage?: BoardChange['compactMessage']
  deltas: ResourceChange[]
  inferred?: boolean
  break?: SubroutineBreak
  bypass?: boolean
  award?: Award
  outcome?: RunOutcome
  bidResult?: boolean
  prevention?: boolean
  psi?: BoardChange['psi']
  blockedSteal?: string
  faces?: Face[]
  revealed?: readonly string[]
  advanceSource?: string
  destination?: BoardChange['destination']
}
export type ChangeStep = {
  step: number
  turn: number
  rows: ChangeRow[]
  cascades?: View['cascades']
  mode: 'live' | 'replay' | 'history'
}

function latestForSeat(history: ChangeStep[], side: Side) {
  return history.find(batch => batch.rows.some(row => row.side === side))
}

// Keep the 20 most recent changes plus either player's last change if
// older. The same decision can explain both seats and belongs in the list once.
export function changeHistory(history: ChangeStep[], batch: ChangeStep) {
  const changed = batch.rows.length || batch.cascades?.length
  if (batch.mode !== 'live') return changed ? [batch] : []
  if (!changed) return history
  const all = [batch, ...history]
  if (all.length <= 20) return all
  const latest = sides.map(side => latestForSeat(all, side))
  return all.filter((b, i) => i < 20 || latest.includes(b))
}

// Consecutive payments can share a line, but never net gains against
// losses, or card balances against the pool. Keep the engine's order.
function resourceRows(previous: View | undefined, current: View) {
  const receipts = current.resources ?? []
  const missing: ResourceChange[] = []
  if (previous) {
    // An old recording or a reconnect can skip receipts. Show only the
    // unaccounted-for difference, never attribute it to the last action.
    for (const side of sides) {
      for (const kind of ['credits', side === 'corp' ? 'badPub' : 'tags'] as const) {
        const change = (current[side][kind] ?? 0) - (previous[side][kind] ?? 0)
        const recorded = receipts.reduce((sum, r) => sum + (r.side === side && r.kind === kind ? r.amount : 0), 0)
        if (change !== recorded) missing.push({ side, kind, amount: change - recorded, source: 'Balance change' })
      }
    }
  }
  const rows: ChangeRow[] = []
  function append(r: ResourceChange, inferred = false) {
    let row = rows.at(-1)
    if (!row || !!row.inferred !== inferred || row.side !== r.side || row.label !== r.source ||
        row.deltas[0]?.sourceId !== r.sourceId || row.deltas[0]?.identity !== r.identity ||
        (r.reason === 'paid' && row.deltas.at(-1)?.reason !== 'paid') ||
        (r.sourceUid && row.deltas.some(d => d.sourceUid && d.sourceUid !== r.sourceUid))) {
      const labelMessage = r.sourceMessage ?? (r.sourceId ? cardName(r.source) : msg(r.source))
      row = { side: r.side, label: r.source, labelMessage, deltas: [] }
      if (inferred) row.inferred = true
      if (r.identity) {
        row.compactLabel = identityName(r.source)
        row.compactMessage = cardName(row.compactLabel)
      }
      rows.push(row)
    }
    const last = row.deltas.at(-1)
    if (last?.kind === r.kind && last.reason === r.reason && last.bankUid === r.bankUid && last.sourceUid === r.sourceUid &&
        last.bank === r.bank && Math.sign(last.amount) === Math.sign(r.amount))
      last.amount += r.amount
    else row.deltas.push({ ...r })
  }
  for (const r of missing) append(r, true)
  for (const r of receipts) append(r)
  const board = previous ?? current
  let places: ReturnType<typeof cardLocations> | undefined
  for (const row of rows) {
    for (const d of row.deltas) {
      if (!d.bankUid) continue
      const bank = fundingMessage(board, d.bankUid, places ??= cardLocations(board))
      if (bank) {
        d.bankMessage = bank
        d.bank = english(bank)
      }
    }
  }
  return rows
}

export type CardPayout = { side: Side; source: string; uid: string; amount: number }

// A withdrawal can be recorded in either order. Pair the two accounts by
// public slot, never by title or by the net change in counters (Pennyshaver
// loads one first). Direct payments and expiring credits have a reason.
export function cardPayouts(rows: ChangeRow[], cascades?: View['cascades']) {
  const payouts = new Map<string, CardPayout>()
  const withdrawals = new Set<Side>()
  for (const { deltas } of rows) {
    for (const { side, kind, amount, source, sourceUid: uid, reason } of deltas) {
      if (!uid || kind !== 'credits' || amount <= 0 || reason || cascades?.some(c => c.ice.uid === uid)) continue
      const withdrawal = deltas.some(d => d.side === side && d.kind === 'storedCredits' &&
        d.sourceUid === uid && d.amount === -amount && !d.reason)
      if (withdrawal) withdrawals.add(side)
      const key = side + '/' + uid
      const payout = payouts.get(key)
      if (payout) payout.amount += amount
      else payouts.set(key, { side, source, uid, amount })
    }
  }
  // A single refund follows the break signal. Concurrent income shares
  // one route into each pool, including mixtures of withdrawals and gains.
  const deposits: CardPayout[] = [], gains: CardPayout[] = []
  if (!payouts.size) return { deposits, gains }
  const all = [...payouts.values()]
  for (const side of sides) {
    const income = all.filter(p => p.side === side)
    if (income.length > 1 || withdrawals.has(side)) deposits.push(...income)
    else if (income.length) gains.push(income[0])
  }
  return { deposits, gains }
}

export type RunCreditCue =
  | { kind: 'open'; badPub: number }
  | { kind: 'change'; amount: number }
  | { kind: 'close'; reason: 'expired' | 'spent'; amount: number }

// The displayed balance includes general-purpose credits on the run
// event. A recurring card or a trash-only discount isn't part of it.
export function runCreditChange(previous: View, current: View, events: readonly BoardEvent[]): RunCreditCue | undefined {
  const before = previous.run?.credits ?? 0, remaining = current.run?.credits ?? 0
  if (!before && !remaining) return
  // A run event can load before the server is chosen, or carry credits
  // into a second run. Only the actual start can attribute a trail.
  if (remaining) {
    const starts = events.flatMap(e => e.kind === 'run' && e.start ? [e.start] : [])
    if (starts.length) return { kind: 'open', badPub: starts.length === 1 ? starts[0].badPub ?? 0 : 0 }
  }
  if (before === remaining) return
  const source = previous.runSource ?? current.runSource
  const event = source && cards[source.id].type === 'event' ? source.uid : undefined
  let granted = 0, paid = 0, expired = 0
  for (const r of current.resources ?? []) {
    if (r.side !== 'runner' || !(r.kind === 'runCredits' ||
        (r.kind === 'storedCredits' && event && r.bankUid === event))) continue
    if (r.amount > 0) granted += r.amount
    else if (r.reason === 'paid') paid -= r.amount
    else if (r.reason === 'expired') expired -= r.amount
  }
  // A missed step, a suspended run or an older recording may not have
  // all the receipts. Never describe a disappearing balance as a cost.
  if (before + granted - paid - expired !== remaining) return
  if (!remaining) return { kind: 'close', reason: expired ? 'expired' : 'spent', amount: expired || paid }
  if (!before) return { kind: 'open', badPub: 0 }
  if (!expired && !(paid && granted)) return { kind: 'change', amount: granted || -paid }
}

function signedTags(amount: number) {
  return (amount > 0 ? '+' : '−') + Math.abs(amount) + (Math.abs(amount) === 1 ? ' tag' : ' tags')
}

// A reconnect can include several decisions but just the last receipt.
// Point at a card only when it accounts for the entire change.
export function statusChange(previous: View, current: View, kind: 'tags' | 'badPub', render = english) {
  const side = kind === 'badPub' ? 'corp' : 'runner'
  const remaining = current[side][kind] ?? 0
  const amount = remaining - (previous[side][kind] ?? 0)
  if (!amount) return
  const changes = current.resources?.filter(d => d.kind === kind && d.side === side)
  const source = changes?.length === 1 && changes[0].amount === amount && changes[0].sourceId ? changes[0] : undefined
  const value = (amount > 0 ? '+' : '−') + Math.abs(amount)
  const message = kind === 'badPub' ? remaining ? msg('{0} bad publicity', value) : msg('Bad publicity cleared')
    : remaining ? msg(Math.abs(amount) === 1 ? '{0} tag' : '{0} tags', value)
    : amount === -1 ? msg('Last tag cleared') : msg('{0} tags cleared', -amount)
  return { amount, label: render(message), source }
}

export function summarizeChanges(previous: View | undefined, current: View) {
  const targets = previous ? boardChanges(previous, current) : []
  const rows = resourceRows(previous, current)
  // A printed ID doesn't disambiguate copies. If a skipped decision or
  // nested play repeats it, keep their destinations separate. Older
  // recordings without an ID keep both captions.
  const plays = targets.filter(t => t.played)
  for (const { side, label, labelMessage, logMessage, compactMessage, compactLabel, played, break: hit, bypass, award, outcome, prevention, bidResult, psi, blockedSteal, faces, revealed, advanceFrom, destination } of targets) {
    if (!label) continue
    // A paid play already has its own line. Keep other effects of that card.
    const paid = played && plays.filter(p => p.played === played).length === 1 &&
      rows.find(r => r.side === side && r.deltas[0]?.sourceId === played)
    if (paid) {
      if (destination) paid.destination = destination
      continue
    }
    const row: ChangeRow = { side, label, labelMessage, compactLabel, compactMessage, deltas: [], break: hit, award, faces }
    // Reuse the same formatting as the match log for verbatim event lines.
    if (logMessage && !played) row.logMessage = logMessage
    if (revealed) row.revealed = revealed
    if (destination) {
      row.destination = destination
      if (played) Object.assign(row, labeled(cardName(cards[played].title)))
    }
    if (outcome) row.outcome = outcome
    if (bypass) row.bypass = true
    if (prevention) row.prevention = true
    if (bidResult) row.bidResult = true
    if (psi) row.psi = psi
    if (blockedSteal) row.blockedSteal = blockedSteal
    if (advanceFrom && advanceFrom !== 'pool' && advanceFrom.id) {
      const source = cardName(cards[advanceFrom.id].title)
      Object.assign(row, labeled(joinMessages([source, labelMessage ?? msg(label)], ' → ')))
      if (compactLabel) {
        row.compactMessage = joinMessages([source, compactMessage ?? msg(compactLabel)], ' → ')
        row.compactLabel = english(row.compactMessage)
      }
      row.advanceSource = advanceFrom.uid
    }
    rows.push(row)
  }
  return { rows, targets }
}

export function signedResource({ kind, amount, bank, reason }: Pick<ResourceChange, 'kind' | 'amount' | 'bank' | 'reason'>, compact = false) {
  if (kind === 'tags') return signedTags(amount)
  const value = (amount > 0 ? '+' : '−') + Math.abs(amount)
  if (kind === 'badPub') return value + ' bad publicity'
  const unit = compact ? '₡' : Math.abs(amount) === 1 ? ' credit' : ' credits'
  if (reason === 'expired') return Math.abs(amount) + unit + ' expired'
  if (reason === 'paid' && !compact) return value + unit + ' from ' +
    (kind === 'storedCredits' ? bank : kind === 'runCredits' ? 'run credits' : 'the pool')
  if (kind === 'storedCredits') return value + unit + (compact ? ' held' : ' on ' + bank)
  if (kind === 'runCredits') return value + unit + (compact ? ' run' : ' for this run')
  return value + unit
}

type PaymentShare = { name: string; amount: number; message: Message }
export type PaymentTally = { side: Side; shares: PaymentShare[] }

// Only consecutive, settled payments share a total. A refund, loss
// or withdrawal after paying remains its own signed change.
export function paymentReceipt({ deltas }: ChangeRow) {
  if (!deltas.some(d => d.reason === 'paid' && d.kind !== 'credits')) return
  const shares = new Map<string, PaymentShare>()
  let total = 0
  for (const d of deltas) {
    if (d.reason !== 'paid') break
    const name = d.bank ?? (d.kind === 'runCredits' ? 'Run' : 'Pool')
    const key = d.bankUid ?? name
    const message = d.bankMessage ?? (d.bank ? cardName(d.bank) : msg(d.kind === 'runCredits' ? 'Run' : 'Pool'))
    const share = shares.get(key) ?? { name, message, amount: 0 }
    share.amount -= d.amount
    total -= d.amount
    shares.set(key, share)
  }
  return { total, shares: [...shares.values()] }
}

// The ribbon can explain one split at a time. Keep distinct costs in
// Recent changes instead of making them look like one larger payment.
export function paymentTally(rows: ChangeRow[]) {
  let tally: PaymentTally | undefined
  for (const row of rows) {
    if (row.outcome) return // The run result owns the ribbon.
    const receipt = paymentReceipt(row)
    if (!receipt || receipt.shares.length < 2) continue
    if (tally) return
    const { shares } = receipt
    // Run credits come first and the pool comes last. Preserve both
    // ends of a large payment and account for every credit in between.
    if (shares.length > 6) {
      const middle = shares.slice(2, -2)
      const message = msg('{0} others', middle.length)
      shares.splice(2, middle.length, { name: english(message), message, amount: middle.reduce((sum, s) => sum + s.amount, 0) })
    }
    tally = { side: row.side, shares }
  }
  return tally
}

export const isStatus = (d: ResourceChange) => d.kind === 'tags' || d.kind === 'badPub'

// A payment can span several accounts before changing a status.
export function compactDeltas(deltas: ResourceChange[]) {
  if (deltas.length <= 2) return deltas
  const status = deltas.findIndex(isStatus)
  return [deltas[0], deltas[Math.max(status, 1)]]
}

export function describeChange(row: ChangeRow) {
  const names = row.revealed?.map(id => cards[id].title) ?? row.faces?.map(f => f.title ?? cards[f.id!].title) ?? []
  const parts = [text(row.label), ...names, ...row.deltas.map(d => signedResource(d))]
  if (row.destination) parts.push(destinationName(row))
  return parts.join(' · ')
}

export const destinationName = (row: ChangeRow) =>
  row.destination === 'removed' ? extraPiles.removed.title : discardName(row.side)

// Both lines must describe one decision. An earlier payment beside a
// later draw looks like the cost of drawing the card.
export function seatSummary(history: ChangeStep[], side: Side) {
  const batch = latestForSeat(history, side)
  const rows = batch?.rows.filter(r => r.side === side) ?? []
  // Several payouts can arrive in one update. Total only credits entering
  // the pool. Preserve every transfer and card name in the expanded receipt.
  if (rows.length > 2 && rows.every(r => !r.inferred && r.deltas.some(d => d.kind === 'credits') &&
      r.deltas.every(d => !d.reason && ((d.kind === 'credits' && d.amount > 0) ||
        (d.kind === 'storedCredits' && d.amount < 0))))) {
    const amount = rows.flatMap(r => r.deltas).reduce((sum, d) => sum + (d.kind === 'credits' ? d.amount : 0), 0)
    const income: ChangeRow = { side, ...labeled(msg('Income')), deltas: [{ side, amount, kind: 'credits', source: 'Income' }] }
    const sources = new Map(rows.map(r => [r.label, r.labelMessage ?? msg(r.label)]))
    const names: ChangeRow = { side, ...labeled(joinMessages([...sources.values()])), deltas: [] }
    return { batch, rows, visible: [income, names], extra: 0 }
  }
  const named = rows.filter(r => !r.inferred)
  // Two awards can offset each other. Show the individual values together
  // so a payout doesn't conceal why the total changed by only one point.
  const awards = named.filter(r => r.award)
  const primary = (awards.length > 1 ? awards.at(-2) : undefined) ?? named.find(r => r.deltas.some(isStatus)) ??
    named.findLast(r => r.bidResult || r.prevention || r.blockedSteal) ?? named[0] ?? rows[0]
  const resolved = named.findLast(r => (r.break || r.bypass || r.award) && r !== primary)
    ?? named.findLast(r => r.outcome && r !== primary)
    ?? named.findLast(r => r.revealed && r !== primary)
    ?? named.findLast(r => r.advanceSource && r !== primary)
  // Give the blocked agenda and its cost both lines instead of repeating the access.
  const second = primary?.blockedSteal ? undefined : resolved ?? named.find(r => r !== primary && r.deltas.length) ?? rows.find(r => r !== primary)
  const visible = second ? [primary, second] : primary ? [primary] : []
  if (second?.break && primary.deltas[0]?.sourceId === second.break.source.id)
    visible[1] = { ...second, ...labeled(breakMessage(second.break, true)) }
  for (const [i, row] of visible.entries()) {
    if (row.award?.points === undefined) continue
    const { id } = row.award
    const paid = visible.some(r => r.deltas[0]?.sourceId === id)
    const award = awardMessage(row.award)
    visible[i] = { ...row, ...labeled(paid ? award : joinMessages([award, cardName(cards[id].title)])) }
  }
  return { batch, rows, visible, extra: rows.length - visible.length }
}
