import { runIce } from '../../decisionLabels.ts'
import { captionOrdinal } from '../../engine/recordedLinks.ts'
import { cards } from '../../catalog.ts'
import { amount, line, type StructuredLog } from '../../engine/logMessages.ts'
import { opaque, cardName, joinMessages, labeled, msg, type Message } from '../../engine/messages.ts'
import type { View } from '../../types.ts'
import { paymentReceipt, type ChangeRow, type ChangeStep } from './changeSummary.ts'

export type BreakLog = {
  first: number
  last: number
  caption: StructuredLog
  original: StructuredLog[]
  replaced: ChangeRow[]
  details: ChangeRow[]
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
  const subs = runIce(previous, hit.ice.uid)?.subs
  if (!subs || !subs.length || subs.length !== hit.indices.length ||
      subs.some((s, i) => s.broken || s.fired || !hit.indices.includes(i))) return []

  const { source, ice } = hit
  const name = cardName(cards[source.id])
  const payments = rows.filter(row => row.activations)
  const activations = payments.flatMap(row => row.activations ?? [])
  const last = result.logAt
  let first = activations[0]?.at
  if (!first || first <= end - lines.length || activations.at(-1)?.at !== last) return []
  // Card-funded breaks can log a separate withdrawal immediately before
  // the activation. Only a recorded debit from that bank may fill a gap.
  const paid = payments.flatMap(row => row.deltas.filter(d => d.reason === 'paid'))
  const withdrawal = (n: number) => paid.some(d =>
    (d.fundingEvent !== undefined ? captionOrdinal(current, d.fundingEvent) : d.fundingAt) === n)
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
  add(joinMessages([msg('Break {0}', opaque(hit.indices.map(i => '#' + (i + 1)).join(', '))), msg('{0}₡', breaks)]))
  if (payments.length && paymentReceipt({ ...payments[0], deltas: paid })) add(name, subtotal(paid))
  const caption = line('runner', 'ice', msg('{0} fully breaks {1}', name, cardName(cards[ice.id])),
    amount('credits', msg('{0}₡', total)))
  return [{ first, last, caption, original: lines.slice(first - 1 - end + lines.length, last - end + lines.length), replaced, details }]
}

// A reaction can interrupt a shortcut. Keep the individual owners for
// audit and animation, subtotal only consecutive breaks in presentation.
function consecutiveBreaks(rows: ChangeRow[]) {
  const result: ChangeRow[] = []
  for (const row of rows) {
    const prior = result.at(-1)
    if (row.activations && prior?.activations && prior.activations.every(a => !a.boost) &&
        row.activations.every(a => !a.boost) && row.logAt === prior.logAt! + 1) {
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
