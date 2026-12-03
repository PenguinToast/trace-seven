import type { Face } from '../../types.ts'
import { title } from '../cards/names.ts'

type Rows = NonNullable<Face['subs']>
export type SubroutineChange = {
  ice: string
  source?: string
  removed: { index: number; label: string }[]
  incoming: number[]
  shifted: number[]
  caption: string
  repeated?: string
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
      removed.push({ index: i, label: before[i].label })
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
  const source = old && !next ? title(old) : next && !old ? title(next) : undefined
  const { removed, incoming, shifted } = align(before.subs, after.subs)
  const delta = after.subs.length - before.subs.length
  const count = delta ? Math.abs(delta) : incoming.length
  const labels = removed.length ? removed.map(r => r.label) : incoming.map(i => after.subs![i].label)
  const rewrites = incoming.length - Math.max(delta, 0)
  const repeated = labels.length === count && !(delta && rewrites) && labels.every(label => label === labels[0])
    ? labels[0] : undefined
  const word = count === 1 ? ' subroutine' : ' subroutines'
  const caption = delta ? (delta > 0 ? '+' : '−') + count + word + (rewrites ? ' · ' + rewrites + ' changed' : '')
    : count + word + ' changed'
  return { ice: title(after), source, removed, incoming, shifted, caption, repeated }
}
