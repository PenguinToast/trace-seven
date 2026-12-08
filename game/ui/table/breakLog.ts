import { cards } from '../../catalog.ts'
import { amount, line, type StructuredLog } from '../../engine/logMessages.ts'
import { cardName, joinMessages, labeled, msg, type Message } from '../../engine/messages.ts'
import { newLogMessages } from '../../logEvents.ts'
import type { View } from '../../types.ts'
import { paymentReceipt, summarizeChanges, type ChangeRow, type ChangeStep } from './changeSummary.ts'

export type BreakLog = {
  first: number
  last: number
  caption: StructuredLog
  original: StructuredLog[]
  replaced: ChangeRow[]
  details: ChangeRow[]
}

function slot(message: Message | undefined, name: string | number) {
  const value = message?.args?.[name]
  return typeof value === 'object' ? value : undefined
}

// Subtotals are a display projection. Keep all individual account debits
// and action ordinals intact in the source rows and in the replay.
function subtotal(paid: ChangeRow['deltas']) {
  const result: ChangeRow['deltas'] = []
  for (const debit of paid) {
    const previous = result.at(-1)
    if (previous && previous.kind === debit.kind && previous.bankUid === debit.bankUid &&
        previous.bank === debit.bank && previous.sourceId === debit.sourceId) previous.amount += debit.amount
    else result.push({ ...debit })
  }
  return result
}

// Board events identify the pieces and targets, but skip ordinary log lines.
// Require a continuous series of priced activations in this decision and
// reconcile it with the actual payment before replacing any of the lines.
export function groupBreakLog(previous: View, current: View, lines: StructuredLog[], rows: ChangeRow[]): BreakLog[] {
  const end = current.logCount
  const result = rows.find(r => r.break?.full)
  const hit = result?.break
  if (!hit || !result?.logAt || end === undefined || !lines.length || hit.source.uid === hit.ice.uid) return []
  if (previous.logCount === undefined || end - previous.logCount !== lines.length) return []
  const subs = previous.servers.flatMap(s => s.ice).find(f => f.uid === hit.ice.uid)?.subs
  if (!subs || !subs.length || subs.length !== hit.indices.length ||
      subs.some((s, i) => s.broken || s.fired || !hit.indices.includes(i))) return []

  const { source, ice } = hit
  const name = cards[source.id].title
  const payments = rows.filter(row => row.activations)
  const activations = payments.flatMap(row => row.activations ?? [])
  const last = result.logAt
  let first = activations[0]?.at
  if (!first || first <= end - lines.length || activations.at(-1)?.at !== last) return []
  const at = (n: number) => lines[n - 1 - end + lines.length]
  // Card-funded breaks can log a separate withdrawal immediately before
  // the activation. Only a recorded debit from that bank may fill a gap.
  const paid = payments.flatMap(row => row.deltas.filter(d => d.reason === 'paid'))
  const banks = new Map<string, number>()
  for (const d of paid) if (d.bank) banks.set(d.bank, (banks.get(d.bank) ?? 0) - d.amount)
  function withdrawal(n: number) {
    if (current.receipts) return paid.some(d => d.fundingAt === n)
    const entry = at(n)
    if (entry?.kind !== 'economy' || entry.message.key !== 'Spent {credits} from {card}') return false
    const name = slot(entry.message, 'card')?.args?.[0]
    const cost = slot(entry.message, 'credits')?.args?.n
    if (typeof name !== 'string' || typeof cost !== 'number' || cost <= 0 || cost > (banks.get(name) ?? 0)) return false
    banks.set(name, banks.get(name)! - cost)
    return true
  }
  while (withdrawal(first - 1)) first--
  let cursor = activations[0].at
  let strength = 0, breaks = 0, from: number | undefined, to: number | undefined
  for (const { at, boost, cost } of activations) {
    while (cursor < at) if (!withdrawal(cursor++)) return []
    cursor = at + 1
    if (boost) {
      if (breaks || (to !== undefined && boost.from !== to)) return []
      from ??= boost.from
      to = boost.to
      strength += cost
    } else breaks += cost
  }
  const total = strength + breaks
  // A first-break reward has its own caption. Only replace the debit
  // when every other change on the same row is already accounted for.
  const replaced = [result, ...payments]
  if (replaced.some(row => row.destination || row.faces?.length ||
      (!row.captioned && row.deltas.some(d => d.reason !== 'paid')))) return []
  if (rows.some(row => !replaced.includes(row) && row.logAt !== undefined && row.logAt >= first && row.logAt < last)) return []
  const details: ChangeRow[] = []
  const add = (label: Message, deltas: ChangeRow['deltas'] = []) =>
    details.push({ side: 'runner', ...labeled(label), deltas, logAt: last })
  if (from !== undefined && to !== undefined)
    add(joinMessages([msg('Strength {0}', msg('{0} → {1}', from, to)), msg('{0}₡', strength)]))
  add(joinMessages([msg('Break {0}', hit.indices.map(i => '#' + (i + 1)).join(', ')), msg('{0}₡', breaks)]))
  if (payments.length && paymentReceipt({ ...payments[0], deltas: paid })) add(cardName(name), subtotal(paid))
  const caption = line('runner', 'ice', msg('{0} fully breaks {1}', cardName(name), cardName(cards[ice.id].title)),
    amount('credits', msg('{0}₡', total)))
  return [{ first, last, caption, original: lines.slice(first - 1 - end + lines.length, last - end + lines.length), replaced, details }]
}

// A reaction can interrupt a shortcut. Keep the individual owners for
// audit and animation, subtotal only consecutive breaks in presentation.
function consecutiveBreaks(rows: ChangeRow[]) {
  const result: ChangeRow[] = []
  for (const row of rows) {
    const prior = result.at(-1)
    if (row.activations && prior?.activations && prior.deltas[0].activation === 'break' &&
        row.deltas[0].activation === 'break' && row.logAt === prior.logAt! + 1) {
      result[result.length - 1] = {
        ...row, activations: [...prior.activations, ...row.activations],
        deltas: subtotal([...prior.deltas, ...row.deltas]),
      }
    } else result.push(row)
  }
  return result
}

// Leave the original rows intact for animations, announcements and balances.
export function logRows(batch: ChangeStep) {
  if (!batch.breaks?.length) return consecutiveBreaks(batch.rows)
  const removed = new Set(batch.breaks.flatMap(b => b.replaced))
  return [...batch.rows.filter(row => !removed.has(row)), ...batch.breaks.flatMap(b => b.details)]
}

export function breakCaptions(breaks: BreakLog[]) {
  const captions = new Map<number, BreakLog>()
  for (const group of breaks) for (let at = group.first; at <= group.last; at++) captions.set(at, group)
  return captions
}

// Replay seeks can skip arbitrary decisions. Rebuild only visible earlier
// breaks from the two projections that recorded them, once per tape frame.
const replayCache = new WeakMap<View, { previous: View; batch?: ChangeStep }>()
export function replayBreaks(views: readonly View[], index: number, count: number) {
  const earlier: ChangeStep[] = []
  const start = (views[index].logCount ?? 0) - count
  for (let step = index - 1; step > 0; step--) {
    const view = views[step], previous = views[step - 1]
    if (view.logCount === undefined || view.logCount <= start) break
    if (!view.events?.some(e => e.at > (previous.logCount ?? 0) && e.kind === 'run' && e.break?.full)) continue
    let cached = replayCache.get(view)
    if (cached?.previous !== previous) {
      const before = previous.side === view.side ? previous : { ...previous, side: view.side }
      const lines = newLogMessages(before, view)
      const breaks = groupBreakLog(before, view, lines, summarizeChanges(before, view).rows)
      cached = { previous }
      if (breaks.length) cached.batch = {
        step, turn: view.turn, mode: 'replay', rows: [], logCount: view.logCount, newLines: lines.length, breaks,
      }
      replayCache.set(view, cached)
    }
    if (cached.batch) earlier.push(cached.batch)
  }
  return earlier
}
