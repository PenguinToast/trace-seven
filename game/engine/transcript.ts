import type { BoardEvent, DamageType, DrawEvent, InstallEvent, PlayEvent, SeatEvent, Side, TrashEvent, View } from '../types.ts'
import type { Piece } from './api.ts'
import { accessOrigin } from './pieces.ts'
import { isVisible } from './projection.ts'

const seats = ['corp', 'runner', 'omni'] as const
type Seat = typeof seats[number]
type Origin = { id: string; title: string; audience?: Seat }

// Keep a rolling window and every entry from the latest decision. Events
// and their prose share a seat-local ordinal so a private entry leaves
// no gap in the other player's sequence.
class History {
  log: string[] = []
  events: BoardEvent[] = []
  count = 0
  previous = 0
  private offset = 0
  fatal?: View['flatline']

  push(text: string, event?: SeatEvent) {
    this.log.push(text)
    this.offset = 0
    const at = ++this.count
    if (event) this.events.push(Object.freeze({ ...event, at }))
  }

  silent(event: SeatEvent) {
    this.events.push(Object.freeze({ ...event, at: this.count, offset: ++this.offset }))
  }

  endStep() {
    const keep = Math.max(18, this.count - this.previous)
    if (this.log.length > keep) this.log.splice(0, this.log.length - keep)
    let expired = 0
    while (expired < this.events.length) {
      const { at, offset } = this.events[expired]
      if (at > this.count - keep || (at === this.count - keep && offset)) break
      expired++
    }
    if (expired) this.events.splice(0, expired)
    this.previous = this.count
  }
}

export class Transcript {
  private seats = { corp: new History(), runner: new History(), omni: new History() }

  append(text: string, audience?: Side, event?: PlayEvent) {
    if (audience !== 'runner') this.seats.corp.push(text, event)
    if (audience !== 'corp') this.seats.runner.push(text, event)
    this.seats.omni.push(text, event)
  }

  // Ordinary event/operation cleanup needs no second line in the log.
  movement(event: Extract<PlayEvent, { kind: 'resolve' | 'remove' }>, text?: string) {
    if (text) this.append(text, undefined, event)
    else for (const viewer of seats) this.seats[viewer].silent(event)
  }

  draw(side: Side, uids: string[]) {
    const count = uids.length
    const text = side + ' draws ' + count + (count === 1 ? ' card' : ' cards')
    const event: DrawEvent = { kind: 'draw', side, count }
    for (const viewer of seats)
      this.seats[viewer].push(text, viewer === side ? { ...event, uids: Object.freeze(uids) } : event)
  }

  install(text: string, card: Piece, origin: { zone: string; handUid?: string }, swap = false) {
    const { uid, owner: side } = card
    // A swap can leave both pile sizes unchanged. Don't associate the
    // new slot with a private choice or a particular card in Archives.
    const publicZone = !swap && ['hand', 'deck', 'discard', 'hosted'].includes(origin.zone)
    for (const viewer of seats) {
      const event: InstallEvent = { kind: 'install', side, uid }
      if (isVisible(viewer, card)) event.id = card.id
      if (publicZone || viewer === side || viewer === 'omni') event.zone = origin.zone
      if (viewer === side && origin.handUid) event.handUid = origin.handUid
      this.seats[viewer].push(text, event)
    }
  }

  trash(text: string, before: Piece, after: Piece) {
    const { zone, owner: side } = before
    const from = side === 'corp' ? accessOrigin(before) : undefined
    for (const viewer of seats) {
      const event: TrashEvent = { kind: 'trash', side, zone }
      if (from) event.from = from
      if (after.zone === 'other') event.removed = true
      if (isVisible(viewer, after)) event.id = before.id
      if (zone === 'installed' || zone === 'hosted' || (zone === 'hand' && viewer === side))
        event.uid = before.uid
      this.seats[viewer].push(text, event)
    }
  }

  damage(amount: number, type: DamageType, cards: Piece[], origin?: Origin, fatal?: { grip: number; tags: number }) {
    const suffix = origin && !origin.audience ? ' · ' + origin.title : ''
    const text = 'Runner suffers ' + amount + ' ' + type + ' damage' + suffix
    if (!amount) return this.append(text)
    const losses = Object.freeze(cards.map(({ id, uid }) => Object.freeze({ id, uid })))
    const publicLosses = Object.freeze(cards.map(({ id }) => Object.freeze({ id })))
    for (const viewer of seats) {
      const history = this.seats[viewer]
      const attribution = origin && (!origin.audience || origin.audience === viewer || viewer === 'omni')
        ? { source: origin.id }
        : {}
      history.push(text, {
        kind: 'damage', type, amount, ...attribution, lethal: !!fatal, lost: viewer === 'corp' ? publicLosses : losses,
      })
      if (fatal) history.fatal = { kind: 'damage', ...attribution, amount, type, ...fatal }
    }
  }

  handSizeFlatline(limit: number) {
    for (const viewer of seats) this.seats[viewer].fatal = { kind: 'handSize', limit }
  }

  endStep() {
    for (const viewer of seats) this.seats[viewer].endStep()
  }

  project(viewer: Seat) {
    const { count, log, events, fatal } = this.seats[viewer]
    return {
      log: log.slice(), logCount: count, events: events.length ? events.slice() : undefined,
      flatline: fatal && { ...fatal },
    }
  }
}
