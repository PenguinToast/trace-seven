import { boostKey, breakKeys, captionOrdinal, paymentKey, resourceBank } from '../../engine/recordedLinks.ts'
import { eventByRef } from '../../engine/eventWindow.ts'
import type { BoardEvent, BoardReceipt, BreakerBoost, Face, ResourceChange, RunOutcome, Side, SubroutineBreak, View } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { boardEvents } from '../../logEvents.ts'
import { gain, type StructuredLog } from '../../engine/logMessages.ts'
import { sameJSON } from '../../engine/playbackDelta.ts'
import { sides } from '../../protocol.ts'
import { text } from '../symbols.ts'
import { canonicalSpelling, originalIdentityName } from '../cards/names.ts'
import type { Award } from './agendaFeedback.ts'
import { boardChanges, recordedStats, type BoardChange } from './boardChanges.ts'
import { discardName, extraPiles } from './piles.ts'
import { catalogKey, signedValue, cardAlias, cardName, english, joinMessages, labeled, msg, type Message } from '../../engine/messages.ts'
import { cardLocations, fundingMessage } from './choiceLabels.ts'

type Activation = { at: number; cost: number; boost?: BreakerBoost }
type CreditSource = Pick<Face, 'recurringCredit' | 'stealthCredit'>
export type ChangeRow = {
  archiveFacedown?: boolean
  inlineMessage?: Message
  side: Side
  label: string
  labelMessage?: Message
  compactLabel?: string
  logMessage?: BoardChange['logMessage']
  compactMessage?: BoardChange['compactMessage']
  deltas: (ResourceChange & CreditSource)[]
  price?: import('./logPrice.ts').LogPrice
  privateCost?: true
  inferred?: boolean
  standalone?: string
  break?: SubroutineBreak
  bypass?: boolean
  award?: Award
  outcome?: RunOutcome
  bidResult?: boolean
  prevention?: boolean
  psi?: BoardChange['psi']
  blockedSteal?: string
  drawAt?: number
  logAt?: number
  movement?: BoardChange['movement']
  activations?: Activation[]
  captioned?: boolean
  faces?: Face[]
  revealed?: readonly string[]
  advanceSource?: string
  destination?: BoardChange['destination']
}
export type ChangeStep = {
  step: number
  recordedAt?: number
  logCount?: number
  newLines?: number
  turn: number
  rows: ChangeRow[]
  prices?: Extract<BoardReceipt, { kind: 'price' }>[]
  clickCosts?: [at: number, cost: number][]
  activationClicks?: Extract<BoardReceipt, { kind: 'clicks' }>[]
  cascades?: View['cascades']
  breaks?: import('./breakLog.ts').BreakLog[]
  mode: 'live' | 'replay' | 'history'
}

// A receipt beside a subroutine must describe that instruction on that copy.
// Leave other changes separate, including old records without a public source.
export function subroutineReceipt(view: Pick<View, 'cascades' | 'eventCount' | 'events'>, rows: ChangeRow[]) {
  const { cascades } = view
  if (cascades?.length !== 1 || rows.length !== 1) return
  const [cascade] = cascades
  const [row] = rows
  const [delta] = row.deltas
  if (row.deltas.length !== 1 || row.destination || delta.sourceUid !== cascade.ice.uid ||
      delta.sourceId !== cascade.ice.id || row.labelMessage?.key !== '@card') return
  if (cascade.action && cascade.action.key !== delta.action?.key) return
  if (typeof cascade.event === 'string') {
    if (delta.cause?.kind !== 'event') return
    // The delta can belong to the instruction itself or its effect.
    const owner = eventByRef(view, delta.cause.event)?.cause
    if (delta.cause.event !== cascade.event && !(owner?.kind === 'event' && owner.event === cascade.event)) return
  }
  const current = cascade.rows.find(s => s.status === 'resolving')
  if (current?.effects?.some(e => e.kind === delta.kind && e.side === delta.side &&
      e.after - e.before === delta.amount)) return row
}

export function hasDetails(batch: ChangeStep) {
  return batch.rows.length || batch.prices?.length || batch.clickCosts?.length || batch.cascades?.length || batch.breaks?.length
}

export function hasLogMetadata(batch: ChangeStep) {
  return hasDetails(batch) || batch.activationClicks?.length || batch.recordedAt !== undefined && (batch.newLines || !batch.step)
}

// Keep receipts and times from this perspective, including caption-only moves.
export function changeHistory(history: ChangeStep[], batch: ChangeStep) {
  const changed = hasLogMetadata(batch)
  if (batch.mode !== 'live') return changed ? [batch] : []
  if (!changed) return history
  // Keep the projected rows, never the full board snapshots. A seat,
  // branch or match change starts a fresh history above.
  return [batch, ...history]
}

// The refund remains a separate log entry. Fold its duplicate detail only
// when that very caption states the gain after this copy's full break.
function captionedGain(view: View, { logAt, deltas }: ChangeRow) {
  if (!logAt || deltas.length !== 1) return false
  const [d] = deltas
  if (d.kind !== 'credits' || d.amount <= 0 || d.reason) return false
  // Basic credit actions and system rewards include the gain in their text.
  if (d.activation === 'credit' || d.activation === 'system') return true
  if (d.activation !== 'refund' || !d.sourceId || !d.sourceUid || view.logCount === undefined || !view.logMessages) return false
  const line = view.logMessages[logAt - view.logCount + view.logMessages.length - 1]
  return reportsGain(line, d)
}

export function reportsGain(line: StructuredLog | undefined, d: ResourceChange) {
  return d.kind === 'credits' && d.amount > 0 && !d.reason && line?.side === d.side && line.kind === 'economy' &&
    sameJSON(line.message, joinMessages([gain(d.side, d.amount), d.sourceMessage ?? cardAlias(d.source)]))
}

// Consecutive payments can share a line, but never net gains against
// losses, or card balances against the pool. Keep the engine's order.
function resourceRows(previous: View | undefined, current: View, targets: BoardChange[]) {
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
    // One caption can have many accounts. Never combine two actions
    // simply because the same copy paid the same amount twice.
    const first = row?.deltas[0]
    const key = paymentKey(r)
    const sameOwner = !inferred && key && first && key === paymentKey(first)
    if (!row || !!row.inferred !== inferred || row.side !== r.side || !r.sourceMessage || !sameJSON(first?.sourceMessage, r.sourceMessage) ||
        row.deltas[0]?.sourceId !== r.sourceId || row.deltas[0]?.identity !== r.identity ||
        !sameOwner) {
      const labelMessage = r.sourceMessage ?? (r.sourceId ? cardAlias(r.source) : msg(catalogKey(r.source)))
      row = { side: r.side, label: r.source, labelMessage, deltas: [] }
      if (inferred) {
        row.inferred = true
        row.standalone = 'balance'
      } else if (r.cause?.kind === 'event' && typeof r.owner !== 'string') {
        row.logAt = captionOrdinal(current, r.cause.event) ??
          (typeof r.cause.event === 'number' && typeof r.owner === 'number' ? r.owner : undefined)
        if (!row.logAt) row.standalone = 'payment'
      } else if (typeof r.owner === 'number') row.logAt = r.owner
      else row.standalone = r.owner ?? 'legacy'
      if (r.identity) {
        row.compactLabel = originalIdentityName(r.source)
        row.compactMessage = cardAlias(row.compactLabel)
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
  if (previous) activationRows(rows, current, boardEvents(previous, current), targets)
  const board = previous ?? current
  let places: ReturnType<typeof cardLocations> | undefined
  for (const row of rows) {
    if (captionedGain(current, row)) row.captioned = true
    for (const d of row.deltas) {
      const uid = resourceBank(d)
      if (!uid) continue
      const bank = fundingMessage(board, uid, places ??= cardLocations(board))
      if (bank) {
        d.bankMessage = bank
        d.bank = english(bank)
        // Use the public copy at payment time, including one that left
        // play. Older or anonymous receipts keep the ordinary credit gem.
        if (d.reason === 'paid') {
          const source = places.get(uid)?.face
          if (source?.recurringCredit) d.recurringCredit = true
          if (source?.stealthCredit) d.stealthCredit = true
        }
      }
    }
  }
  return rows
}

// Only compact exactly the activations resolved by this breaker on this
// ice. The debit already owns its line even if a trigger delays the boost.
function activationRows(rows: ChangeRow[], view: View, events: BoardEvent[], targets: BoardChange[]) {
  const hit = targets.find(t => t.break)?.break
  if (!hit) return
  const payments = new Map<string, ChangeRow>()
  for (const row of rows) {
    const key = paymentKey(row.deltas[0])
    if (!key || !row.deltas.every(d => d.reason === 'paid' && d.sourceId === hit.source.id &&
        (!d.sourceUid || d.sourceUid === hit.source.uid))) continue
    if (payments.has(key)) return
    payments.set(key, row)
  }
  const matched = new Map<ChangeRow, Activation>()
  for (const event of events) {
    if (event.kind !== 'run' || !(event.boost || event.break)) continue
    const { boost, break: broken } = event
    if (boost ? boost.source !== hit.source.uid || boost.ice !== hit.ice.uid :
        broken?.source.uid !== hit.source.uid || broken.ice.uid !== hit.ice.uid) return
    const keys = boost ? [boostKey(event)] : breakKeys(view, event)
    const key = keys.find(k => k !== undefined && payments.has(k))
    const row = key && payments.get(key)
    if (!row || matched.has(row)) return
    matched.set(row, { at: row.logAt ?? 0, cost: row.deltas.reduce((n, d) => n - d.amount, 0), boost })
  }
  for (const [row, activation] of matched) row.activations = [activation]
}

export type CardPayout = { side: Side; source: Message; uid: string; amount: number }

// A withdrawal can be recorded in either order. Pair the two accounts by
// public slot, never by title or by the net change in counters (Pennyshaver
// loads one first). Direct payments and expiring credits have a reason.
export function cardPayouts(rows: ChangeRow[], cascades?: View['cascades']) {
  const payouts = new Map<string, CardPayout>()
  const withdrawals = new Set<Side>()
  for (const { deltas } of rows) {
    for (const { side, kind, amount, source, sourceMessage, sourceUid: uid, reason } of deltas) {
      if (!uid || kind !== 'credits' || amount <= 0 || reason || cascades?.some(c => c.ice.uid === uid)) continue
      const withdrawal = deltas.some(d => d.side === side && d.kind === 'storedCredits' &&
        resourceBank(d) === uid && d.amount === -amount && !d.reason)
      if (withdrawal) withdrawals.add(side)
      const key = side + '/' + uid
      const payout = payouts.get(key)
      if (payout) payout.amount += amount
      else payouts.set(key, { side, source: sourceMessage ?? cardAlias(source), uid, amount })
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
  const value = signedValue(amount)
  const message = kind === 'badPub' ? remaining ? msg('{0} bad publicity', value) : msg('Bad publicity cleared')
    : remaining ? msg(Math.abs(amount) === 1 ? '{0} tag' : '{0} tags', value)
    : amount === -1 ? msg('Last tag cleared') : msg('{0} tags cleared', -amount)
  return { amount, label: render(message), source }
}

export function summarizeChanges(previous: View | undefined, current: View, consecutive = true) {
  const targets = previous ? boardChanges(previous, current, consecutive) : []
  const rows = resourceRows(previous, current, targets)
  const clickCosts: [at: number, cost: number][] = []
  const details = previous ? targets.flatMap(t => t.parts ?? [t]) : recordedStats(current)
  for (const { side, label, labelMessage, logMessage, inlineMessage, compactMessage, compactLabel, played, playedEvent, break: hit, bypass, award, outcome, prevention, bidResult, psi, blockedSteal, drawAt, logAt, movement, captioned, clickCost, faces, archiveFacedown, revealed, advanceFrom, destination, standalone } of details) {
    if (clickCost && logAt) clickCosts.push([logAt, clickCost])
    if (!label) continue
    // A paid play already has its own line. Keep other effects of that card.
    const paid = played && rows.find(r => r.side === side && r.deltas.some(d => d.reason === 'paid' && typeof d.owner !== 'string' &&
      (d.cause?.kind === 'event' ? d.cause.event === playedEvent :
        typeof playedEvent !== 'string' && logAt && r.logAt === logAt)))
    if (paid) {
      if (destination) paid.destination = destination
      continue
    }
    const row: ChangeRow = { side, label, labelMessage, compactLabel, compactMessage, deltas: [], break: hit, award, faces }
    if (archiveFacedown !== undefined) row.archiveFacedown = archiveFacedown
    // Reuse the same formatting as the match log for verbatim event lines.
    if (logMessage && !played) row.logMessage = logMessage
    if (inlineMessage) row.inlineMessage = inlineMessage
    if (standalone) row.standalone = standalone
    if (captioned) row.captioned = true
    if (drawAt !== undefined) row.drawAt = drawAt
    if (logAt !== undefined) row.logAt = logAt
    if (movement) row.movement = movement
    if (revealed) row.revealed = revealed
    if (destination) {
      row.destination = destination
      if (played) Object.assign(row, labeled(cardName(cards[played])))
    }
    if (outcome) row.outcome = outcome
    if (bypass) row.bypass = true
    if (prevention) row.prevention = true
    if (bidResult) row.bidResult = true
    if (psi) row.psi = psi
    if (blockedSteal) row.blockedSteal = blockedSteal
    if (advanceFrom && advanceFrom !== 'pool' && advanceFrom.id) {
      const source = cardName(cards[advanceFrom.id])
      Object.assign(row, labeled(joinMessages([source, labelMessage ?? msg(catalogKey(label))], ' → ')))
      if (compactLabel) {
        row.compactMessage = joinMessages([source, compactMessage ?? msg(catalogKey(compactLabel))], ' → ')
        row.compactLabel = english(row.compactMessage)
      }
      row.advanceSource = advanceFrom.uid
    }
    rows.push(row)
  }
  return { rows, targets, clickCosts }
}

export function signedResource({ kind, amount, bank, reason }: Pick<ResourceChange, 'kind' | 'amount' | 'bank' | 'reason'>, compact = false) {
  if (kind === 'tags') return signedTags(amount)
  const value = signedValue(amount)
  if (kind === 'badPub') return value + ' bad publicity'
  const unit = compact ? '₡' : Math.abs(amount) === 1 ? ' credit' : ' credits'
  if (reason === 'expired') return Math.abs(amount) + unit + ' expired'
  if (reason === 'paid' && !compact) return value + unit + ' from ' +
    (kind === 'storedCredits' ? bank : kind === 'runCredits' ? 'run credits' : 'the pool')
  if (kind === 'storedCredits') return value + unit + (compact ? ' held' : ' on ' + bank)
  if (kind === 'runCredits') return value + unit + (compact ? ' run' : ' for this run')
  return value + unit
}

type PaymentShare = CreditSource & { name: string; amount: number; message: Message }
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
    const message = d.bankMessage ?? (d.bank ? cardAlias(d.bank) : msg(d.kind === 'runCredits' ? 'Run' : 'Pool'))
    const share: PaymentShare = shares.get(key) ?? { name, message, amount: 0 }
    if (d.recurringCredit) share.recurringCredit = true
    if (d.stealthCredit) share.stealthCredit = true
    share.amount -= d.amount
    total -= d.amount
    shares.set(key, share)
  }
  return { total, shares: [...shares.values()] }
}

// The ribbon can explain one split at a time. Keep distinct costs in
// the match log instead of making them look like one larger payment.
export function paymentTally(rows: ChangeRow[]) {
  let tally: PaymentTally | undefined
  const payments = rows.filter(row => row.activations)
  // The board can animate one total for a shortcut. Keep the underlying
  // payments separate in the transcript, even when they share a bank.
  if (payments.length > 1) rows = [
    ...rows.filter(row => !row.activations),
    { ...payments[0], deltas: payments.flatMap(r => r.deltas) },
  ]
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

export function describeChange(row: ChangeRow) {
  const names = row.revealed?.map(id => canonicalSpelling(cards[id])) ?? row.faces?.map(f => canonicalSpelling(f) ?? canonicalSpelling(cards[f.id!])) ?? []
  const parts = [text(row.label), ...names, ...row.deltas.map(d => signedResource(d))]
  if (row.destination) parts.push(destinationName(row))
  return parts.join(' · ')
}

export const destinationName = (row: ChangeRow) =>
  row.destination === 'removed' ? extraPiles.removed.title : discardName(row.side)
