import type { BoardEvent, BreakerBoost, Face, ResourceChange, RunOutcome, Side, SubroutineBreak, View } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { boardEvents, newLogMessages } from '../../logEvents.ts'
import { gain, type StructuredLog } from '../../engine/logMessages.ts'
import { sides } from '../../protocol.ts'
import { text } from '../symbols.ts'
import { identityName } from '../cards/names.ts'
import type { Award } from './agendaFeedback.ts'
import { boardChanges, type BoardChange } from './boardChanges.ts'
import { discardName, extraPiles } from './piles.ts'
import { cardName, english, joinMessages, labeled, mentionsCard, msg, type Message } from '../../engine/messages.ts'
import { cardLocations, fundingMessage } from './choiceLabels.ts'

type Activation = { at: number; cost: number; boost?: BreakerBoost }
export type ChangeRow = {
  side: Side
  label: string
  labelMessage?: Message
  compactLabel?: string
  logMessage?: BoardChange['logMessage']
  compactMessage?: BoardChange['compactMessage']
  deltas: ResourceChange[]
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
  costAt?: number
  activations?: Activation[]
  captioned?: boolean
  faces?: Face[]
  revealed?: readonly string[]
  advanceSource?: string
  destination?: BoardChange['destination']
}
export type ChangeStep = {
  step: number
  logCount?: number
  newLines?: number
  turn: number
  rows: ChangeRow[]
  cascades?: View['cascades']
  breaks?: import('./breakLog.ts').BreakLog[]
  mode: 'live' | 'replay' | 'history'
}

// Keep only receipts observed from this perspective. The transcript itself
// can be loaded independently, including turns before we joined.
export function changeHistory(history: ChangeStep[], batch: ChangeStep) {
  const changed = batch.rows.length || batch.cascades?.length || batch.breaks?.length
  if (batch.mode !== 'live') return changed ? [batch] : []
  if (!changed) return history
  // Keep observed break captions stable when the private detail window
  // rolls over. Retain only their public lines and breakdowns.
  const earlier = history.slice(19).filter(step => step.breaks?.length)
  if (earlier[0]?.rows.length) {
    const old = earlier[0]
    earlier[0] = { ...old, rows: [], cascades: undefined, breaks: old.breaks!.map(b => ({ ...b, replaced: [] })) }
  }
  return [batch, ...history.slice(0, 19), ...earlier]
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
    const sameOwner = current.receipts && !inferred && typeof r.owner === 'number' &&
      r.owner === first?.owner
    if (!row || !!row.inferred !== inferred || row.side !== r.side || row.label !== r.source ||
        row.deltas[0]?.sourceId !== r.sourceId || row.deltas[0]?.identity !== r.identity ||
        (current.receipts ? !sameOwner :
        (r.reason === 'paid' && row.deltas.at(-1)?.reason !== 'paid') ||
        (!r.reason && r.kind !== 'storedCredits' && row.deltas.some(d => !d.reason && d.kind !== 'storedCredits')) ||
        // Loading a bank and paying out from it can happen in one step,
        // with the pool gain recorded either before or after the withdrawal.
        (!r.reason && r.kind === 'credits' && row.deltas.some(d => d.kind === 'storedCredits' && !d.reason && d.amount > 0)) ||
        (r.kind === 'storedCredits' && !r.reason && r.amount < 0 && row.deltas.some(d => d.kind === r.kind && !d.reason)) ||
        (r.reason === 'paid' && row.deltas.some(d => d.kind === 'credits' || (d.kind === r.kind && d.bankUid === r.bankUid)) &&
          !targets.some(t => t.break && t.break.source.id === r.sourceId)) ||
        (r.sourceUid && row.deltas.some(d => d.sourceUid && d.sourceUid !== r.sourceUid)))) {
      const labelMessage = r.sourceMessage ?? (r.sourceId ? cardName(r.source) : msg(r.source))
      row = { side: r.side, label: r.source, labelMessage, deltas: [] }
      if (inferred) {
        row.inferred = true
        row.standalone = 'balance'
      } else if (current.receipts) {
        if (typeof r.owner === 'number') {
          row.logAt = r.owner
          if (r.reason === 'paid') row.costAt = r.owner
          if (r.activation === 'credit' || r.activation === 'system' || r.activation === 'refund') row.captioned = true
        } else row.standalone = r.owner
      }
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
  if (current.receipts && previous) activationRows(rows, boardEvents(previous, current), targets)
  else if (!current.receipts && rows.length && current.logCount !== undefined)
    locateResources(rows, newLogMessages(previous, current), current.logCount, previous && boardEvents(previous, current), targets)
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

// Only compact exactly the activations resolved by this breaker on this
// ice. The debit already owns its line even if a trigger delays the boost.
function activationRows(rows: ChangeRow[], events: BoardEvent[], targets: BoardChange[]) {
  const hit = targets.find(t => t.break)?.break
  if (!hit) return
  const payments = rows.filter(r => r.deltas[0]?.activation === 'boost' || r.deltas[0]?.activation === 'break')
  const resolved = events.flatMap(e => e.kind === 'run' && (e.boost || e.break) ? [e] : [])
  if (payments.length !== resolved.length) return
  const activations: Activation[] = []
  for (const [i, row] of payments.entries()) {
    const { boost, break: broken, at } = resolved[i]
    const debit = row.deltas[0]
    if (!row.logAt || !row.deltas.every(d => d.reason === 'paid' && d.sourceId === hit.source.id)) return
    if (boost ? debit.activation !== 'boost' || boost.source !== hit.source.uid || boost.ice !== hit.ice.uid :
        debit.activation !== 'break' || at !== row.logAt || broken?.source.uid !== hit.source.uid || broken.ice.uid !== hit.ice.uid) return
    activations.push({ at: row.logAt, cost: row.deltas.reduce((n, d) => n - d.amount, 0), boost })
  }
  for (const [i, row] of payments.entries()) row.activations = [activations[i]]
}

// Only pre-ownership recordings need the following caption matching.
// A payment lists the causes before its funding sources. A bank that
// paid the cost must never become the reason for the cost.
function clauses(message: Message): Message[] {
  if (message.key !== '@join') return [message]
  return Object.values(message.args ?? {}).filter((v): v is Message => typeof v === 'object')
}

function amount(message: Message, slot: string) {
  const value = message.args?.[slot]
  return typeof value === 'object' ? value.args?.n : undefined
}

// A trigger between boosts and breaks prevents collapsing the transcript.
// Require the exact same encounter, breaker and total before showing the
// combined debit with its final activation. Keep intervening rewards intact.
function activationCosts(events: BoardEvent[], lines: StructuredLog[], base: number, hit: SubroutineBreak, rows: ChangeRow[]) {
  const name = cards[hit.source.id].title
  const prices: Activation[] = []
  let last = 0
  for (const event of events) {
    if (event.kind !== 'run' || !(event.boost || event.break)) continue
    if (event.boost ? event.boost.source !== hit.source.uid || event.boost.ice !== hit.ice.uid
      : event.break?.source.uid !== hit.source.uid || event.break.ice.uid !== hit.ice.uid) return
    // A boost reports after its cost triggers. A break reports its own
    // priced caption. Never reuse the preceding activation's payment.
    let at = event.at
    if (event.boost) {
      at = 0
      for (let i = Math.max(last - base, 0); i < Math.min(lines.length, event.at - base); i++) {
        const { message } = lines[i]
        if (clauses(message)[0].key !== 'Runner pays {credits} for +{n} strength' || !mentionsCard(message, name)) continue
        if (at) return
        at = base + i + 1
      }
    } else if (event.offset) return
    const line = lines[at - base - 1]
    if (!line || line.side !== 'runner' || line.turn !== undefined || !mentionsCard(line.message, name)) return
    const [head, price] = clauses(line.message)
    const cost = event.boost ? amount(head, 'credits')
      : head.key.startsWith('{card} breaks ') && price ? amount(price, 'credits') : undefined
    if (typeof cost !== 'number' || cost <= 0 || at <= last) return
    prices.push({ at, cost, boost: event.boost })
    last = event.at
  }
  // A triggered payout can split the ledger into several debits of
  // identical value. Reconcile them in order before assigning any row.
  const assignments = []
  let next = 0
  for (const row of rows) {
    if (row.side !== 'runner' || row.deltas[0]?.sourceId !== hit.source.id) continue
    if (row.deltas.some(d => d.reason === 'paid' && d.sourceUid && d.sourceUid !== hit.source.uid)) return
    let cost = row.deltas.reduce((sum, d) => d.reason === 'paid' ? sum - d.amount : sum, 0)
    if (!cost) continue
    const start = next
    while (cost > 0 && next < prices.length) cost -= prices[next++].cost
    if (cost !== 0) return
    assignments.push({ row, activations: prices.slice(start, next) })
  }
  if (next !== prices.length) return
  for (const { row, activations } of assignments) {
    row.costAt = activations.at(-1)!.at
    row.activations = activations
  }
}

// Keep viewer-relative positions from the original projection, before the
// compact log can scroll away or a replay can load a wider transcript.
function locateResources(rows: ChangeRow[], lines: StructuredLog[], end: number, events: BoardEvent[] | undefined, targets: BoardChange[]) {
  const base = end - lines.length
  const entries = lines.map(line => {
    const parts = clauses(line.message)
    const [action, ...rest] = parts
    const sources = rest.filter(m => m.key === '@card').map(m => m.args?.[0]).join(' + ')
    return { line, action, sources, parts }
  })
  const hit = targets.find(t => t.break)?.break
  if (hit && events) activationCosts(events, lines, base, hit, rows)
  let before = lines.length
  for (const row of rows.toReversed()) {
    if (row.inferred) continue
    let bankAt: number | undefined
    const [first] = row.deltas
    const pool = row.deltas.findLast(d => d.kind === 'credits' && !d.reason)
    const status = row.deltas.find(d => d.kind === 'tags' || d.kind === 'badPub')
    const paid = row.deltas.reduce((total, d) => d.reason === 'paid' ? total - d.amount : total, 0)
    // A silent activation can leave the preceding boost as the last line
    // with exactly the same source and price. Joining gives no boundary.
    if (!events && paid && !pool) continue
    const breaking = targets.findLast(t => t.break && t.break.source.id === first.sourceId)?.break
    // On arrival the preceding decision boundary is unknown. A completed
    // payment followed by a break can look just like an earlier boost.
    // Only a paired withdrawal can reach back past the final line.
    const withdrawal = pool && row.deltas.some(d => d.kind === 'storedCredits' && !d.reason &&
      d.sourceUid && d.sourceUid === pool.sourceUid && d.amount === -pool.amount)
    const start = events ? 0 : withdrawal ? lines.findLastIndex(l => l.turn !== undefined) + 1 : lines.length - 1
    for (let i = before - 1; i >= Math.max(0, start); i--) {
      const { line, action, sources, parts } = entries[i]
      const same = line.side === row.side
      const named = sources === row.label
      const credits = amount(action, 'credits')
      const at = base + i + 1
      if (action.key === '@card' && action.args?.[0] === row.label && parts[1] &&
          ((pool && parts[1].key.startsWith(gain(row.side, pool.amount).key) && amount(parts[1], 'credits') === Math.abs(pool.amount)) ||
           (first.kind === 'runCredits' && parts[1].key === '{credits} for this run' && amount(parts[1], 'credits') === first.amount))) {
        row.logAt = at
      } else if (pool && !row.logAt && same && line.kind === 'economy' &&
          action.key === gain(row.side, pool.amount).key && credits === Math.abs(pool.amount) &&
          (named || (!sources && row.label === 'Gain credit'))) {
        row.logAt = at
        if (!sources || (breaking && pool.amount > 0 && pool.sourceUid === breaking.source.uid &&
            row.deltas.every(d => d.reason === 'paid' || d === pool))) row.captioned = true
      } else if (events && same && first.kind === 'storedCredits' && !first.reason && first.amount > 0 &&
          ((named && action.key === (row.side === 'runner' ? 'Runner spends {clicks}' : 'Corp spends {clicks}')) ||
            (action.key === 'Corp rezzes {card} for {credits}' && mentionsCard(action, row.label)))) {
        row.logAt = at
      } else if (status?.kind === 'tags' && !row.logAt && line.kind === 'tags' &&
          line.tagChange === (status.amount > 0 ? 'gain' : 'loss') &&
          parts.some(m => amount(m, 'tags') === Math.abs(status.amount)) &&
          (named || (row.label === 'Remove tag' && action.key === 'Runner removes {tags}') ||
            (action.key.endsWith('uses {card}') && mentionsCard(action, row.label)))) {
        row.logAt = at
      } else if (status?.kind === 'badPub' && same && named &&
          action.key === (status.amount > 0 ? 'Corp takes {counter}' : 'Corp removes {counter}') &&
          amount(action, 'counter') === Math.abs(status.amount)) {
        row.logAt = at
      } else if (breaking && !row.costAt && paid && same && line.kind === 'ice' && mentionsCard(line.message, row.label) &&
          ((action.key.startsWith('{card} breaks ') && parts[1] && amount(parts[1], 'credits') === paid) ||
           (action.key.startsWith('Runner spends {credits} and breaks ') && credits === paid))) {
        row.costAt = at
      } else if (same && paid && credits === paid && !row.costAt &&
          ((line.kind === 'economy' && /^(Corp|Runner) (pays|spends) /.test(action.key) &&
            (named || (!sources && (row.label === 'Payment' || action.key === 'Runner pays {credits} on access' ||
              action.key === 'Corp spends {clicks} and {credits} to expend')) ||
              (row.label === 'Trash resource' && action.key.endsWith('to trash a resource')))) ||
           (action.key === 'Corp rezzes {card} for {credits}' && mentionsCard(action, row.label)))) {
        row.costAt = at
      } else if (!breaking && paid && first.bank && action.key === 'Spent {credits} from {card}' &&
          credits === paid && -first.amount === paid && mentionsCard(action, first.bank)) {
        bankAt ??= at
        continue
      } else if (same && row.label === 'Advance' && action.key.startsWith('Corp advances ')) {
        row.costAt = at
      } else continue
      before = i
      if (!paid || !pool || row.costAt) break
    }
    // Movement and run events carry exact public slots or an explicit
    // grant. Never infer a hidden card title from the current board.
    if (events && !row.logAt && !row.costAt) {
      const matches = events.filter(e => {
        if (e.offset) return false
        if (e.kind === 'psi') return paid && e[row.side] === paid && first.sourceId === e.id
        if (e.kind === 'install') return paid && e.side === row.side &&
          (e.id ? e.id === first.sourceId : row.label === 'Install')
        if (e.kind === 'trash' || e.kind === 'remove') return first.kind === 'storedCredits' &&
          first.amount < 0 && !first.reason && first.sourceUid && first.source === first.bank &&
          e.side === row.side && e.uid === first.sourceUid && e.id === first.sourceId
        if (e.kind !== 'run' || !e.start) return false
        return first.kind === 'runCredits' && first.source === 'Bad publicity' && e.start.badPub === first.amount ||
          first.kind === 'storedCredits' && first.amount > 0 && first.bankUid && e.start.sourceUid === first.bankUid
      })
      if (matches.length === 1) row.logAt = matches[0].at
    }
    if (bankAt && !row.costAt && !events?.some(e => (e.kind === 'play' || e.kind === 'install') &&
        e.id === first.sourceId && e.side === row.side)) row.costAt = bankAt
    if (row.costAt) row.logAt ??= row.costAt
  }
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
  const rows = resourceRows(previous, current, targets)
  // A printed ID doesn't disambiguate copies. If a skipped decision or
  // nested play repeats it, keep their destinations separate. Older
  // recordings without an ID keep both captions.
  const plays = targets.filter(t => t.played)
  // Run credits and the resolving run event can both leave after the
  // final access. A triggered gain or trash at that point is incidental.
  let ended: number | undefined
  const source = previous?.runSource
  if (!current.receipts && previous?.run && !current.run && current.logCount !== undefined) {
    const lines = newLogMessages(previous, current)
    const end = lines.findLastIndex(l => l.kind === 'run' && (l.message.key === 'Run ends' || l.message.key === 'Run ends · successful'))
    ended = end >= 0 ? current.logCount - lines.length + end + 1 : targets.findLast(t => t.outcome && t.outcome.kind !== 'success')?.logAt
    if (ended) for (const row of rows) {
      if (row.deltas.every(d => d.reason === 'expired' && (d.kind === 'runCredits' || source && d.bankUid === source.uid)))
        row.logAt = ended
    }
  }
  for (const { side, label, labelMessage, logMessage, compactMessage, compactLabel, played, break: hit, bypass, award, outcome, prevention, bidResult, psi, blockedSteal, drawAt, logAt, captioned, faces, revealed, advanceFrom, destination, uid, standalone } of targets.flatMap(t => t.parts ?? [t])) {
    if (!label) continue
    // A paid play already has its own line. Keep other effects of that card.
    const paid = played && (current.receipts
      ? logAt && rows.find(r => r.side === side && r.logAt === logAt && r.deltas.some(d => d.reason === 'paid'))
      : plays.filter(p => p.played === played).length === 1 &&
        rows.find(r => r.side === side && r.deltas[0]?.sourceId === played))
    if (paid) {
      if (destination) paid.destination = destination
      if (logAt !== undefined) {
        paid.logAt ??= logAt
        if (paid.deltas.some(d => d.reason === 'paid')) paid.costAt ??= logAt
      }
      continue
    }
    const row: ChangeRow = { side, label, labelMessage, compactLabel, compactMessage, deltas: [], break: hit, award, faces }
    // Reuse the same formatting as the match log for verbatim event lines.
    if (logMessage && !played) row.logMessage = logMessage
    if (standalone) row.standalone = standalone
    if (captioned) row.captioned = true
    if (drawAt !== undefined) row.drawAt = drawAt
    if (logAt !== undefined) row.logAt = logAt
    if (revealed) row.revealed = revealed
    if (destination) {
      row.destination = destination
      if (ended && source && source.uid === uid) row.logAt = ended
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
  const names = row.revealed?.map(id => cards[id].title) ?? row.faces?.map(f => f.title ?? cards[f.id!].title) ?? []
  const parts = [text(row.label), ...names, ...row.deltas.map(d => signedResource(d))]
  if (row.destination) parts.push(destinationName(row))
  return parts.join(' · ')
}

export const destinationName = (row: ChangeRow) =>
  row.destination === 'removed' ? extraPiles.removed.title : discardName(row.side)
