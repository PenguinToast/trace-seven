import type { BoardChange } from './boardChanges.ts'

export type MotionTarget<T = Element> = BoardChange & { fan?: T }

// Resolve the rendered copy once for both the card pulse and the counter.
// Only attachments sharing a collapsed tab combine like changes. Opposite
// signs or different kinds get a plain pulse. Never alter the receipts.
export function motionTargets<T>(changes: BoardChange[], fanCard: (uid: string) => T | undefined): MotionTarget<T>[] {
  if (!changes.some(c => c.hosted)) return changes
  const sockets = new Map<string, BoardChange>()
  return changes.map(change => {
    const { uid, hosted, counters } = change
    if (!uid || !hosted || change.swept) return change
    const fan = fanCard(hosted)
    if (fan) return { ...change, uid: hosted, hosted: undefined, fan }
    if (!counters?.length) return change
    const tab: BoardChange = { ...change, counters: undefined, advanceFrom: undefined }
    const last = sockets.get(uid)
    if (!last) {
      sockets.set(uid, tab)
      if (counters.length === 1) tab.counters = [{ ...counters[0] }]
    } else {
      const first = last.counters?.[0], next = counters[0]
      if (first && counters.length === 1 && first.kind === next.kind &&
          first.stealthCredit === next.stealthCredit && first.amount * next.amount > 0)
        first.amount += next.amount
      else last.counters = undefined
    }
    return tab
  })
}
