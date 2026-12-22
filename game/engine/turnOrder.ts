import { createHash } from 'node:crypto'
import { stableJSON } from '../stableJSON.ts'
import type { View } from '../types.ts'
import { choiceValue, sourcePiece, type Option, type Piece } from './api.ts'
import { InvalidPick } from './groupPick.ts'
import { native } from './native.ts'
import type { Pending } from './reactions.ts'

// Learn actual resolutions, including Smart's tail, starting at the first
// order prompt. Keep at most one list per seat and type of turn. This state
// survives a reconnect. Only a fingerprint is needed to flag a changed offer.
type Source = { uid: string; id: string; marks: Piece['marks']; fingerprint: string }
export type TurnOrders = Map<string, Source[]>
type OrderView = NonNullable<NonNullable<View['reaction']>['order']>

export class TurnOrder {
  private initial = new Map<string, Source>()
  private prior?: Source[]
  private resolved: Source[] = []
  // Turn-start history uses copy IDs. Elsewhere one copy can react more
  // than once, even to the same event. Keep the exact matched occurrences.
  private remaining: (string | Pending)[] = []
  private offered?: Map<Option, Pending>

  constructor(history?: TurnOrders, slot = '', options: Option[] = []) {
    if (!history) return
    this.prior = history.get(slot)
    history.set(slot, this.resolved)
    for (const a of options) {
      const p = a[sourcePiece]!
      // The explanation affects whether to offer a review, never what
      // executes. A zone change resets marks even on the same copy.
      const fingerprint = createHash('sha256').update(stableJSON([a[choiceValue], p.server, p.host?.uid, p.marks.face,
        p.marks.derezzed, p.counters.advancement, a.triggerIncome, a.triggerMessage])).digest('base64url').slice(0, 22)
      this.initial.set(p.uid, { uid: p.uid, id: p.id, marks: p.marks, fingerprint })
    }
  }

  menu(options: Option[]): OrderView {
    const cards = options.filter(a => a.trigger).map(a => a.card!)
    const prior = this.prior
    if (!prior?.length || this.resolved.length)
      return { cards, previous: false, added: [], changed: [], missing: 0 }
    const current = new Set(cards)
    const matched = prior.filter(p => current.delete(p.uid))
    const changed = matched.filter(p => {
      const now = this.initial.get(p.uid)!
      return now.marks !== p.marks || now.fingerprint !== p.fingerprint || now.id !== p.id
    }).map(p => p.uid)
    const added = [...current]
    return { cards: [...matched.map(p => p.uid), ...added], previous: true,
      added, changed, missing: prior.length - matched.length }
  }

  // Rebuilt with the question after a restart. Never persist menu keys or
  // include a joint decline appended after the actual triggers.
  offer(matched: Map<Option, Pending>) {
    this.offered = matched
  }

  schedule(options: Option[], selected: Option[]) {
    // The caller looked up each wire key in this decision. A complete
    // permutation leaves no implicit answers for new or nested windows.
    const required = options.filter(a => a.trigger)
    const valid = native ? native<boolean>('reactions', {
      op: 'schedule', count: required.length,
      selected: selected.map(a => this.offered && !this.offered.has(a) ? -1 : required.indexOf(a)),
    }) : selected.length === required.length && new Set(selected).size === required.length &&
      selected.every(a => required.includes(a) && (!this.offered || this.offered.has(a)))
    if (!valid) throw new InvalidPick('Include each pending ability exactly once')
    this.remaining = selected.map(a => this.offered ? this.offered.get(a)! : a.card!)
    this.offered = undefined
  }

  cancel() { this.remaining = [] }

  get queued() { return this.remaining }

  next(list: Pending[]): number | undefined {
    if (!this.remaining.length) return
    // A nested effect can derez, remove or reinstall another source.
    // Even if it wasn't next, let the player reconsider the survivors.
    const key = (p: Pending) => typeof this.remaining[0] === 'string' ? p.card.uid : p
    if (list.length === this.remaining.length && list.every(p => this.remaining.includes(key(p)))) {
      const i = list.findIndex(p => key(p) === this.remaining[0])
      if (i >= 0) return i
    }
    this.cancel()
  }

  take(uid: string) {
    if (this.remaining.length) this.remaining.shift()
    // A previously unavailable option may have joined the window. If it
    // appears at the start of a later turn, it needs review as a new entry.
    const initial = this.initial.get(uid)
    if (initial) this.resolved.push(initial)
  }
}
