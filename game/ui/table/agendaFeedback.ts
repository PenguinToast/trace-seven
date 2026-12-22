import { signedValue, joinMessages, msg } from '../../engine/messages.ts'
import type { Perspective } from '../../protocol.ts'
import type { BoardEvent, Face, TrashEvent, View } from '../../types.ts'

// Only a current Corp offer makes a card ready. A payment, priority
// pass or other prompt can hide that offer without undoing readiness.
export class ScoreReadiness {
  private shown = new Set<string>()

  update(v: View, reset: boolean, perspective?: Perspective) {
    const fresh: string[] = []
    if (reset) this.shown.clear()
    if (v.side !== 'corp' || v.winner || (perspective && perspective !== 'corp')) {
      this.shown.clear()
      return fresh
    }
    const offers = v.decision === 'corp' ? v.actions.filter(a => a.kind === 'score' && !a.secondary) : []
    if (!offers.length && !this.shown.size) return fresh
    const keep = new Set<string>()
    for (const site of v.servers) for (const f of site.root) {
      if (!f.id) continue
      if (offers.some(a => a.card === f.uid)) {
        keep.add(f.uid)
        if (!reset && !this.shown.has(f.uid)) fresh.push(f.uid)
      } else if (this.shown.has(f.uid) && (f.counters?.advancement ?? 0) >= (f.advancement ?? 0)) {
        // Rearm when this copy leaves play or falls below its requirement.
        keep.add(f.uid)
      }
    }
    this.shown = keep
    return fresh
  }
}

export type Award = Extract<BoardEvent, { kind: 'score' | 'steal' | 'addToScore' }>
export const isAward = (event: BoardEvent): event is Award =>
  event.kind === 'score' || event.kind === 'steal' || event.kind === 'addToScore'

// The Runner's focus identifies the copy *before* a steal or paid trash. On the
// next access the same temporary handle can point at a different card.
export function departingHQ(event: Award | TrashEvent, hand: Face[], focus?: Face) {
  if (event.from !== 'hq' || !event.id) return
  if (event.kind !== 'steal' && !(event.kind === 'trash' && event.side === 'corp' && event.zone === 'hand')) return
  const exact = hand.find(f => f.uid === event.uid && f.id === event.id)
  if (exact) return exact
  if (focus?.id === event.id && focus.uid.startsWith('seen-'))
    return hand.find(f => f.uid === focus.uid && f.id === event.id)
}

export function agendaPointMessage(n: number) {
  const amount = n === 0 ? '0' : signedValue(n)
  return msg(Math.abs(n) === 1 ? '{0} point' : '{0} points', amount)
}

export function awardMessage(event: Award) {
  const verb = msg(event.kind === 'score' ? 'Scored' : event.kind === 'steal' ? 'Stolen' : 'Added')
  return event.points === undefined ? verb : joinMessages([verb, agendaPointMessage(event.points)])
}
