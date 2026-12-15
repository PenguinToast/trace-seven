import { english, joinMessages, msg, type Message } from '../../engine/messages.ts'
import type { Face } from '../../types.ts'
import { titleMessage } from '../cards/names.ts'

type Rows = { label: string; labelMessage?: Message }[]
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

// Match what was visible, in order. A row can change number without
// changing its instruction. Status alone belongs to Signal and Cascade.
function align(before: Rows, after: Rows) {
  const removed: SubroutineChange['removed'] = [], incoming: number[] = [], shifted: number[] = []
  let i = 0, j = 0
  while (i < before.length || j < after.length) {
    if (before[i]?.label === after[j]?.label) {
      if (i !== j) shifted.push(j)
      i++
      j++
    } else if (before.length - i > after.length - j) {
      removed.push({ index: i, label: before[i].label, labelMessage: before[i].labelMessage ?? msg('@legacy', before[i].label) })
      i++
    } else {
      // Equal remaining lengths means a rewrite, possibly of several
      // different instructions into the same replacement (Bankhar).
      if (before.length - i === after.length - j) i++
      incoming.push(j)
      j++
    }
  }
  return { removed, incoming, shifted }
}

const rows = (items: Message[]) => items.map(labelMessage => ({ label: english(labelMessage), labelMessage }))

export function subroutineChange(before: Face, after: Face, expiring: boolean,
    change?: { from: Message[]; to: Message[] }): SubroutineChange | undefined {
  if (!before.rezzed || !after.rezzed || !before.id || before.id !== after.id || before.uid !== after.uid) return
  const from = change ? rows(change.from) : before.subs
  const to = change ? rows(change.to) : after.subs
  if (!from || !to || (from.length === to.length && from.every((s, i) => s.label === to[i].label))) return
  const old = before.hosted?.find(f => f.suppressesHost)
  const next = after.hosted?.find(f => f.suppressesHost)
  // Restoring the printed list after a run or encounter is routine.
  // Suppression can itself take away the final row and advance the run.
  if (expiring && (old || !next)) return
  const source = old && !next ? titleMessage(old) : next && !old ? titleMessage(next) : undefined
  return { ice: titleMessage(after), source, ...describe(from, to) }
}

export function subroutineSummary(from: Message[], to: Message[]) {
  const { captionMessage, repeatedMessage } = describe(rows(from), rows(to))
  return repeatedMessage ? joinMessages([captionMessage, repeatedMessage]) : captionMessage
}

function describe(before: Rows, after: Rows) {
  const { removed, incoming, shifted } = align(before, after)
  const delta = after.length - before.length
  const count = delta ? Math.abs(delta) : incoming.length
  const rows = removed.length ? removed : incoming.map(i => after[i])
  const rewrites = incoming.length - Math.max(delta, 0)
  const repeated = rows.length === count && !(delta && rewrites) && rows.every(r => r.label === rows[0].label)
    ? rows[0] : undefined
  const subs = msg(count === 1 ? '{0} subroutine' : '{0} subroutines', delta ? (delta > 0 ? '+' : '−') + count : count)
  const captionMessage = !delta ? msg('{0} changed', subs)
    : rewrites ? joinMessages([subs, msg('{0} changed', rewrites)]) : subs
  return {
    removed, incoming, shifted, caption: english(captionMessage), captionMessage,
    repeated: repeated?.label, repeatedMessage: repeated && (repeated.labelMessage ?? msg('@legacy', repeated.label)),
  }
}
