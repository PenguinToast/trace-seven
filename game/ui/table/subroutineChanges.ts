import { english, joinMessages, msg, type Message } from '../../engine/messages.ts'
import type { Face } from '../../types.ts'
import { titleMessage } from '../cards/names.ts'

type Rows = NonNullable<Face['subs']>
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

export function subroutineChange(before: Face, after: Face, expiring: boolean): SubroutineChange | undefined {
  if (!before.rezzed || !after.rezzed || !before.id || before.id !== after.id || before.uid !== after.uid ||
      !before.subs || !after.subs) return
  if (before.subs.length === after.subs.length && before.subs.every((s, i) => s.label === after.subs![i].label)) return
  const old = before.hosted?.find(f => f.suppressesHost)
  const next = after.hosted?.find(f => f.suppressesHost)
  // Restoring the printed list after a run or encounter is routine.
  // Suppression can itself take away the final row and advance the run.
  if (expiring && (old || !next)) return
  const source = old && !next ? titleMessage(old) : next && !old ? titleMessage(next) : undefined
  const { removed, incoming, shifted } = align(before.subs, after.subs)
  const delta = after.subs.length - before.subs.length
  const count = delta ? Math.abs(delta) : incoming.length
  const rows = removed.length ? removed : incoming.map(i => after.subs![i])
  const rewrites = incoming.length - Math.max(delta, 0)
  const repeated = rows.length === count && !(delta && rewrites) && rows.every(r => r.label === rows[0].label)
    ? rows[0] : undefined
  const subs = msg(count === 1 ? '{0} subroutine' : '{0} subroutines', delta ? (delta > 0 ? '+' : '−') + count : count)
  const captionMessage = !delta ? msg('{0} changed', subs)
    : rewrites ? joinMessages([subs, msg('{0} changed', rewrites)]) : subs
  return {
    ice: titleMessage(after), source, removed, incoming, shifted, caption: english(captionMessage), captionMessage,
    repeated: repeated?.label, repeatedMessage: repeated && (repeated.labelMessage ?? msg('@legacy', repeated.label)),
  }
}
