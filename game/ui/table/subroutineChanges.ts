import { signedValue, english, joinMessages, msg, type Message } from '../../engine/messages.ts'
import { rowIds } from '../../engine/breakPlan.ts'
import { sameJSON } from '../../engine/playbackDelta.ts'
import type { Face, StatChange } from '../../types.ts'
import { titleMessage } from '../cards/names.ts'

type Rows = { label: string; labelMessage?: Message }[]
type Change = Extract<StatChange, { stat: 'subroutines' }>
export type SubroutineChange = {
  ice: Message
  source?: Message
  removed: { index: number; label: string; labelMessage: Message }[]
  incoming: number[]
  shifted: number[]
  caption: string
  captionMessage: Message
  repeated?: string
  repeatedMessage?: Message
}

function sameInstruction(a: Rows[number], b: Rows[number]) {
  return a.labelMessage && b.labelMessage ? sameJSON(a.labelMessage, b.labelMessage) : a.label === b.label
}

// Only recordings without a row map or encounter handles need the old
// positional approximation. Equal lengths used to indicate a rewrite.
function legacySlots(before: Rows, after: Rows) {
  let i = 0
  return after.map((row, j) => {
    const remaining = after.length - j
    while (before.length - i > remaining && !sameInstruction(before[i], row)) i++
    return before.length - i === remaining || before[i] && sameInstruction(before[i], row) ? i++ : null
  })
}

// Non-consecutive snapshots may have skipped the frame that owned the edit.
function encounterSlots(before: Face, after: Face) {
  const old = rowIds(before.subs), current = rowIds(after.subs)
  if (!old || !current) return
  const slots = new Map(old.map((id, i) => [id, i]))
  return current.map(id => slots.get(id) ?? null)
}

const rows = (items: Message[]) => items.map(labelMessage => ({ label: english(labelMessage), labelMessage }))

export function subroutineChange(before: Face, after: Face, expiring: boolean,
    change?: Change): SubroutineChange | undefined {
  if (!before.rezzed || !after.rezzed || !before.id || before.id !== after.id || before.uid !== after.uid) return
  const from = change ? rows(change.from) : before.subs
  const to = change ? rows(change.to) : after.subs
  if (!from || !to) return
  const slots = change?.previousRows ?? (from.length === before.subs?.length && to.length === after.subs?.length
    ? encounterSlots(before, after) : undefined)
  if (from.length === to.length && from.every((s, i) => (!slots || slots[i] === i) && sameInstruction(s, to[i]))) return
  // Suppressing the last live row can also end the encounter. Other
  // restorations at that boundary don't need a second splice animation.
  if (expiring && (!after.hosted?.some(f => f.suppressesHost) || before.hosted?.some(f => f.suppressesHost))) return
  return { ice: titleMessage(after), ...describe(from, to, slots) }
}

export function subroutineSummary({ from, to, previousRows }: Change) {
  const { captionMessage, repeatedMessage } = describe(rows(from), rows(to), previousRows)
  return repeatedMessage ? joinMessages([captionMessage, repeatedMessage]) : captionMessage
}

function describe(before: Rows, after: Rows, previous = legacySlots(before, after)) {
  const retained = new Set(previous)
  const removed = before.flatMap(({ label, labelMessage }, index) => retained.has(index) ? []
    : [{ index, label, labelMessage: labelMessage ?? msg('@legacy', label) }])
  const incoming: number[] = [], shifted: number[] = []
  for (const [i, old] of previous.entries()) {
    // After matching by origin, a new instruction on a surviving row is a rewrite.
    if (old === null || !sameInstruction(before[old], after[i])) incoming.push(i)
    else if (old !== i) shifted.push(i)
  }
  const delta = after.length - before.length
  const count = delta ? Math.abs(delta) : incoming.length || shifted.length
  const rows = removed.length ? removed : incoming.map(i => after[i])
  const rewrites = incoming.length - Math.max(delta, 0)
  const repeated = rows.length === count && !(delta && rewrites) && rows.every(r => sameInstruction(r, rows[0]))
    ? rows[0] : undefined
  const subs = msg(count === 1 ? '{0} subroutine' : '{0} subroutines', delta ? signedValue(delta) : count)
  const captionMessage = !delta ? msg('{0} changed', subs)
    : rewrites ? joinMessages([subs, msg('{0} changed', rewrites)]) : subs
  return {
    removed, incoming, shifted, caption: english(captionMessage), captionMessage,
    repeated: repeated?.label, repeatedMessage: repeated && (repeated.labelMessage ?? msg('@legacy', repeated.label)),
  }
}
