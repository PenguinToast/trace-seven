import { cards } from '../catalog.ts'
import type { BoardEvent, DamageFormula, DamageType, DrawEvent, InstallEvent, PlayEvent, ReturnEvent, SeatEvent, Side, TrashEvent, View } from '../types.ts'
import type { Piece, ReturnContext } from './api.ts'
import { accessOrigin } from './pieces.ts'
import { isVisible, type Viewer } from './projection.ts'

type Origin = { id: string; title: string; audience?: Side | 'omni'; slot?: string }

// Keep a rolling window and every entry from the latest decision. Events
// and their prose share a seat-local ordinal so a private entry leaves
// no gap in the other player's sequence.
class History {
  readonly viewer: Viewer
  constructor(viewer: Viewer) {
    this.viewer = viewer
  }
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
  private seats = { corp: new History('corp'), runner: new History('runner'), omni: new History('omni') }
  private publicHistory?: History
  private histories = Object.values(this.seats)

  constructor(spectators = false) {
    if (spectators) {
      this.publicHistory = new History('spectator')
      this.histories.push(this.publicHistory)
    }
  }

  append(text: string, audience?: Side, event?: PlayEvent) {
    if (audience !== 'runner') this.seats.corp.push(text, event)
    if (audience !== 'corp') this.seats.runner.push(text, event)
    this.seats.omni.push(text, event)
    if (!audience) this.publicHistory?.push(text, event)
  }

  // Ordinary event/operation cleanup needs no second line in the log.
  movement(event: Extract<PlayEvent, { kind: 'resolve' | 'remove' | 'recover' }>, text?: string) {
    if (text) this.append(text, undefined, event)
    else for (const history of this.histories) history.silent(event)
  }

  draw(side: Side, uids: string[], source?: string) {
    const count = uids.length
    const text = side + ' draws ' + count + (count === 1 ? ' card' : ' cards')
    const event: DrawEvent = { kind: 'draw', side, count, ...(source && { source }) }
    for (const history of this.histories)
      history.push(text, history.viewer === side ? { ...event, uids: Object.freeze(uids) } : event)
  }

  install(text: string, card: Piece, origin: { zone: string; handUid?: string; source?: string }, swap = false) {
    const { uid, owner: side } = card
    // A swap can leave both pile sizes unchanged. Don't associate the
    // new slot with a private choice or a particular card in Archives.
    const publicZone = !swap && ['hand', 'deck', 'discard', 'hosted'].includes(origin.zone)
    for (const history of this.histories) {
      const { viewer } = history
      const event: InstallEvent = { kind: 'install', side, uid }
      if (origin.source) event.source = origin.source
      if (isVisible(viewer, card)) event.id = card.id
      if (publicZone || viewer === side || viewer === 'omni') event.zone = origin.zone
      if (viewer === side && origin.handUid) event.handUid = origin.handUid
      history.push(text, event)
    }
  }

  returned(card: Piece, destination: 'hand' | 'deck', nextUid: string, source?: string, context?: ReturnContext) {
    const { owner: side, uid } = card
    const pile = destination === 'hand' ? (side === 'corp' ? 'HQ' : 'the grip') : (side === 'corp' ? 'R&D' : 'the stack')
    for (const history of this.histories) {
      const { viewer } = history
      const owner = viewer === side || viewer === 'omni'
      if (context === 'privateSwap' && !owner) continue
      const event: ReturnEvent = { kind: 'return', side, uid, destination }
      if (source) event.source = source
      if (isVisible(viewer, card)) event.id = card.id
      if (destination === 'hand' && owner) event.handUid = nextUid
      // The swap or batch shuffle already has a log entry.
      if (context) history.silent(event)
      else {
        const via = source && source !== event.id && cards[source]?.title
        const hidden = card.zone === 'installed' && card.card.type === 'ice' ? 'Unrezzed ice' : 'A facedown card'
        const name = event.id ? card.card.title : via ? hidden.toLowerCase() : hidden
        const action = via ? via + ' returned ' + name : name + ' returned'
        history.push(action + ' to ' + pile, event)
      }
    }
  }

  trash(text: string, before: Piece, after: Piece) {
    const { zone, owner: side } = before
    const from = side === 'corp' ? accessOrigin(before) : undefined
    for (const history of this.histories) {
      const { viewer } = history
      const event: TrashEvent = { kind: 'trash', side, zone }
      if (from) event.from = from
      if (after.zone === 'other') event.removed = true
      if (isVisible(viewer, after)) event.id = before.id
      if (zone === 'installed' || zone === 'hosted' || (zone === 'hand' && viewer === side))
        event.uid = before.uid
      history.push(text, event)
    }
  }

  damage(amount: number, type: DamageType, cards: Piece[], origin?: Origin, fatal?: { grip: number; tags: number }, formula?: DamageFormula) {
    const suffix = origin && !origin.audience ? ' · ' + origin.title : ''
    const text = 'Runner suffers ' + amount + ' ' + type + ' damage' + suffix
    if (!amount) return this.append(text)
    const losses = Object.freeze(cards.map(({ id, uid }) => Object.freeze({ id, uid })))
    const publicLosses = Object.freeze(cards.map(({ id }) => Object.freeze({ id })))
    for (const history of this.histories) {
      const { viewer } = history
      const attribution = origin && (!origin.audience || origin.audience === viewer || viewer === 'omni')
        ? { source: origin.id }
        : {}
      history.push(text, {
        kind: 'damage', type, amount, ...attribution, lethal: !!fatal,
        ...(attribution.source && origin?.slot && { sourceUid: origin.slot }),
        ...(formula && attribution.source && { formula }),
        lost: viewer === 'runner' || viewer === 'omni' ? losses : publicLosses,
      })
      if (fatal) history.fatal = { kind: 'damage', ...attribution, amount, type, ...fatal }
    }
  }

  handSizeFlatline(limit: number) {
    for (const history of this.histories) history.fatal = { kind: 'handSize', limit }
  }

  endStep() {
    for (const history of this.histories) history.endStep()
  }

  project(viewer: Viewer) {
    const history = viewer === 'spectator' ? this.publicHistory : this.seats[viewer]
    if (!history) throw Error('Public history is unavailable')
    const { count, log, events, fatal } = history
    return {
      log: log.slice(), logCount: count, events: events.length ? events.slice() : undefined,
      flatline: fatal && { ...fatal },
    }
  }
}
