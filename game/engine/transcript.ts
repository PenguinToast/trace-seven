import { StatTracker } from './statChanges.ts'
import type { CardAction, EffectEvent, EventRef as SeatEventRef, StatChange, View } from '../types.ts'
import type { Match } from './match.ts'
import type { CardTitle } from './messages.ts'
import { cardOrigin, originAction, projectOrigin, ruleOrigin, type ActionOrigin, type LogOrigin } from './logOrigin.ts'
import * as L from './logMessages.ts'
import type { ActionLink, BoardDetail, BoardReceipt, BoardEvent, BreakerBoost, DamageFormula, DamageType, DrawEvent, InstallEvent, PlayEvent, ReturnEvent, RevealEvent, SabotageEvent, SeatEvent, Side, TransferEvent, TrashEvent } from '../types.ts'
import type { Piece, ReturnContext, RevealOptions, ShuffleBatch } from './api.ts'
import { accessOrigin } from './pieces.ts'
import { isVisible, type Viewer } from './projection.ts'

// The event references and invocation identify one public effect. The
// top-level positions are display anchors, also used by pre-event saves.
// Never publish another viewer's positions.
export type EventRef = Readonly<Record<Viewer, number> & {
  events?: Record<Viewer, SeatEventRef>
  action?: CardAction
}>
export type GainReceipt = { at: EventRef; activation?: 'credit' | 'system' } | 'refund'
export type TrashReceipt = ActionLink<EventRef>

type Origin = { id: string; title: string; audience?: Side | 'omni'; slot?: string; cause?: ActionOrigin }

function sourceName(source?: Piece) {
  return source && L.card(source)
}

// Trimming one stream cannot change the other. Private observations
// advance only the audiences that receive them.
export class History {
  readonly viewer: Viewer
  private origin: () => LogOrigin
  constructor(viewer: Viewer, origin: () => LogOrigin) {
    this.origin = origin
    this.viewer = viewer
  }
  logMessages: L.StructuredLog[] = []
  events: BoardEvent[] = []
  boardReceipts: BoardReceipt[] = []
  statChanges?: StatChange[]
  count = 0
  previous = 0
  eventCount: number | undefined = 0
  previousEvents = 0
  private offset = 0

  hasSeatView(side: Side) {
    return this.viewer === side || this.viewer === 'omni'
  }

  push(text: L.StructuredLog, event?: SeatEvent & { action?: CardAction }, origin = this.origin()) {
    const cause = projectOrigin(origin, this.viewer, true)
    const action = event?.action ?? originAction(origin)
    if (cause.kind === 'entry' && cause.at > this.count) throw Error('Invalid cause reference')
    this.logMessages.push({ ...text, cause, ...(action && { action }) })
    this.offset = 0
    const at = ++this.count
    if (event) this.append({ ...event, at, cause: projectOrigin(origin, this.viewer), ...(action && { action }) })
  }

  silent(event: SeatEvent, origin = this.origin()) {
    const cause = projectOrigin(origin, this.viewer)
    const action = originAction(origin)
    this.append({ ...event, cause, ...(action && { action }), at: this.count, offset: ++this.offset })
  }

  private append(event: BoardEvent) {
    this.eventCount = (this.eventCount ?? this.events.length) + 1
    this.events.push(Object.freeze(event))
  }

  endStep() {
    const keep = Math.max(18, this.count - this.previous)
    if (this.logMessages.length > keep) this.logMessages.splice(0, this.logMessages.length - keep)
    // A restored legacy position begins counting from its retained suffix.
    this.eventCount ??= this.events.length
    const added = this.eventCount - this.previousEvents
    const expired = this.events.length - Math.max(18, added)
    if (added && expired > 0) this.events.splice(0, expired)
    this.previousEvents = this.eventCount
    this.previous = this.count
  }
}

function shuffleMessage(side: Side, { count: n, from }: ShuffleBatch, card?: L.Message) {
  const hand = from === 'hand'
  if (side === 'corp') {
    const deck = L.msg('R&D')
    if (!n) return card ? L.text('{card} shuffles {server}', { card, server: deck })
      : L.text('Corp shuffles {server}', { server: deck })
    const route = { n, server: L.msg(hand ? 'HQ' : 'Archives'), server2: deck }
    return card ? L.text(n === 1 ? '{card} shuffles {n} card from {server} into {server2}'
      : '{card} shuffles {n} cards from {server} into {server2}', { card, ...route })
      : L.text(n === 1 ? 'Corp shuffles {n} card from {server} into {server2}'
        : 'Corp shuffles {n} cards from {server} into {server2}', route)
  }
  if (!n) return card ? L.text('{card} shuffles the stack', { card }) : L.msg('Runner shuffles the stack')
  if (card) return L.text(hand
    ? n === 1 ? '{card} shuffles {n} card from the grip into the stack' : '{card} shuffles {n} cards from the grip into the stack'
    : n === 1 ? '{card} shuffles {n} card from the heap into the stack' : '{card} shuffles {n} cards from the heap into the stack',
    { card, n })
  return L.text(hand
    ? n === 1 ? 'Runner shuffles {n} card from the grip into the stack' : 'Runner shuffles {n} cards from the grip into the stack'
    : n === 1 ? 'Runner shuffles {n} card from the heap into the stack' : 'Runner shuffles {n} cards from the heap into the stack',
    { n })
}

export class Transcript {
  archivesRevealed?: View['archivesRevealed']
  // A resumed frame retains the capabilities of the recording that made it.
  hasReceipts = true
  private stats?: StatTracker
  private game: Match
  private seats: Record<Side | 'omni', History>
  private origin: () => LogOrigin
  private publicHistory?: History
  private histories: History[]
  private placements: { move: TransferEvent; origin: LogOrigin }[] = []
  private resolutions?: Map<string, EventRef>
  basicCost?: { side: Side; amount: number; kind: 'purge' | 'run' | 'draw' }
  breakCost?: { detail: Extract<BoardDetail, { kind: 'counter' }>; card: CardTitle; origin: ActionOrigin }
  private searched?: Set<Piece>
  private singleReveal?: { card: Piece; event: BoardEvent; at: EventRef }

  constructor(game: Match, spectators: boolean) {
    this.game = game
    this.origin = () => game.resources.logOrigin()
    const history = (viewer: Viewer) => new History(viewer, this.origin)
    this.seats = { corp: history('corp'), runner: history('runner'), omni: history('omni') }
    this.histories = Object.values(this.seats)
    if (spectators) {
      this.publicHistory = history('spectator')
      this.histories.push(this.publicHistory)
    }
  }

  // Only public events return a reference. Caption coordinates travel
  // alongside it for display and pre-event saves.
  private mark(): EventRef {
    const { corp, runner, omni } = this.seats
    const action = omni.events.at(-1)?.action
    return {
      events: { corp: corp.eventCount!, runner: runner.eventCount!, omni: omni.eventCount!, spectator: this.publicHistory?.eventCount ?? 0 },
      // A reference can survive in several independently saved scopes.
      // Invocation identity is the key. Capture a value, never an alias
      // to a card or run's live action object.
      ...(action && { action: { ...action } }),
      corp: corp.count, runner: runner.count, omni: omni.count, spectator: this.publicHistory?.count ?? 0,
    }
  }

  // A saved position may predate the room closing to spectators.
  closeSpectators() {
    if (!this.publicHistory) return
    this.histories = Object.values(this.seats)
    delete this.publicHistory
  }

  append(text: L.StructuredLog, audience?: Side, event?: undefined, origin?: LogOrigin): void
  append(text: L.StructuredLog, audience: undefined, event: PlayEvent | EffectEvent, origin?: LogOrigin): EventRef
  append(text: L.StructuredLog, audience: Side | undefined, event: PlayEvent, origin?: LogOrigin): EventRef | undefined
  append(text: L.StructuredLog, audience?: Side, event?: PlayEvent | EffectEvent, origin?: LogOrigin) {
    if (event?.kind === 'look' && audience !== event.side) throw Error('Private look requires its own audience')
    origin ??= this.game.resources.eventOrigin(event?.kind === 'effect' ? undefined : event)
    const cost = this.basicCost
    if (!audience && event?.kind === 'purge' && cost?.kind === 'purge' && event.side === cost.side) {
      event = { ...event, clickCost: cost.amount }
      this.basicCost = undefined
    }
    if (audience !== 'runner') this.seats.corp.push(text, event, origin)
    if (audience !== 'corp') this.seats.runner.push(text, event, origin)
    this.seats.omni.push(text, event, origin)
    if (audience) return
    this.publicHistory?.push(text, event, origin)
    if (!event) return
    const entry = this.mark()
    if (event?.kind === 'score' || event?.kind === 'steal' || event?.kind === 'addToScore' || event?.kind === 'forfeit') {
      if (event.uid) {
        this.stats?.award(event.side, event.uid, event.points ?? 0)
        this.stats?.activate(event.uid, entry)
      }
    }
    if (event?.kind === 'run' && event.start && !event.start.sourceId) this.claimBasic(entry, 'run', event.side)
    if (event?.kind === 'run' && event.break && this.breakCost?.detail.uid === event.break.source.uid) {
      this.detail(entry, this.breakCost.detail)
      this.breakCost = undefined
    }
    return entry
  }

  from(text: L.StructuredLog, origin: LogOrigin) {
    this.append(text, undefined, undefined, origin)
  }

  // The other seat learns only a count. Never forward the private
  // caption, action coordinates, or ordered list of printings.
  peekCount(side: Side, deck: Side, count: number) {
    const other = this.seats[side === 'runner' ? 'corp' : 'runner']
    other.silent({ kind: 'peek', side, deck, count }, ruleOrigin('look'))
  }

  private claimBasic(entry: EventRef, kind: 'draw' | 'run', side: Side) {
    const cost = this.basicCost
    if (cost?.kind !== kind || cost.side !== side) return
    this.detail(entry, { kind: 'clickCost', side, amount: -cost.amount })
    this.basicCost = undefined
  }

  // Older saves have no play anchor. Only a matching copy that is still
  // resolving can borrow the ordinal of its play in each viewer's window.
  restorePlay(p: Piece) {
    if (!p.marks.resolving || p.playEntry) return
    const entry = { corp: 0, runner: 0, omni: 0, spectator: 0 }
    for (const h of this.histories)
      entry[h.viewer] = h.events.findLast(e => e.kind === 'play' && e.uid === p.uid && e.id === p.id)?.at ?? 0
    p.playEntry = entry
  }

  playNote(p: Piece, note: L.Message) {
    const text = L.source(p, note)
    for (const history of this.histories) {
      const playAt = p.playEntry?.[history.viewer]
      history.push(playAt ? { ...text, playAt } : text)
    }
  }

  turnArchives() {
    const turned = this.game.corp.discard.filter(p => !p.faceup)
    const cause = ruleOrigin('breach-archives')
    for (const p of turned) this.turnFace(p, true, cause)
    // Freeze the public group before any reactions or automatic access.
    // A breach with nothing new clears the previous group's reminder.
    this.archivesRevealed = turned.length && !this.game.headless
      ? turned.map(({ uid, id }) => ({ uid, id })) : undefined
    if (this.archivesRevealed)
      this.append(L.run(L.msg('Archives'), L.msg('Faceup'), L.list(turned)), undefined, undefined, cause)
    return turned.length
  }

  turnFace(p: Piece, faceup: boolean, cause = this.origin()) {
    if (p.faceup === faceup) return
    const from = Number(p.faceup)
    p.faceup = faceup
    if (this.game.headless) return
    const action = originAction(cause)
    for (const h of this.histories)
      h.statChanges?.push({ ...(action && { action }), stat: 'faceup', side: p.owner, uid: p.uid, from, to: Number(faceup),
        cause: projectOrigin(cause, h.viewer) })
  }

  statLink(stat: StatChange['stat'], target: Piece | Side, amount: number, part: string, entry?: EventRef) {
    this.stats?.link(stat, target, entry ? { entry } : this.origin(), amount, part)
  }

  resetDetails() {
    // An empty array also signals support for complete click receipts.
    for (const history of this.histories) history.statChanges = []
    this.stats = this.game.headless ? undefined : new StatTracker(this.game)
    this.hasReceipts = true
    for (const history of this.histories) history.boardReceipts.length = 0
    this.resolutions = undefined
    this.basicCost = undefined
  }

  // A public effect emits its caption and records these facts together,
  // before a nested trigger can add lines or move the target.
  detail(entry: EventRef, detail: BoardDetail, audience?: Side) {
    const action = entry.action
    if (detail.kind === 'rez' || detail.kind === 'derez') this.stats?.activate(detail.uid, entry)
    if (detail.kind === 'subtype') this.stats?.link('iceTypes', detail.uid, { entry })
    for (const history of this.histories) {
      if (audience && !history.hasSeatView(audience)) continue
      const event = entry.events?.[history.viewer]
      const visible = detail.kind === 'move' && detail.fromHand && !history.hasSeatView(detail.fromHand.side)
        ? { kind: detail.kind, uid: detail.uid, host: detail.host } : detail
      history.boardReceipts.push(Object.freeze({ ...visible, at: entry[history.viewer], ...(event && { event }), ...(action && { action }) }))
    }
  }

  // A resumed operation may finish on an effect of its own. Never attach
  // cleanup to an intervening card's effect or an earlier decision's cost.
  resolving(entry: EventRef, source?: Piece) {
    if (source?.marks.resolving) (this.resolutions ??= new Map()).set(source.uid, entry)
  }

  // A payment is public even when an interrupt happens before the card
  // leaves R&D. Only the Runner knows which access option they chose.
  accessPayment(publicText: L.StructuredLog, runnerText: L.StructuredLog, origin: LogOrigin) {
    for (const history of this.histories)
      history.push(history.hasSeatView('runner') ? runnerText : publicText, { kind: 'effect', type: 'payment' }, origin)
    return this.mark()
  }

  // Ordinary event/operation cleanup needs no second line in the log.
  movement(event: Extract<PlayEvent, { kind: 'resolve' | 'remove' }>, playEntry?: EventRef, text?: L.StructuredLog, action?: CardAction) {
    const origin = event.kind === 'resolve' ? { ...cardOrigin(event, undefined, event.uid), play: playEntry, action } : undefined
    if (text) this.append(text, undefined, event, origin)
    else for (const history of this.histories) {
      if (event.kind !== 'resolve') {
        history.silent(event)
        continue
      }
      const playAt = playEntry?.[history.viewer]
      // Immediate cleanup shares the play. Paused plays may have a more
      // recent effect of their own, even with intervening nested triggers.
      const play = playEntry?.events?.[history.viewer]
      const immediate = typeof play === 'string' ? !this.resolutions?.has(event.uid)
        : play ? play > history.previousEvents : playAt && playAt > history.previous
      const resolution = immediate ? playEntry : this.resolutions?.get(event.uid) ?? playEntry
      const ownerEvent = resolution?.events?.[history.viewer]
      const owner = !immediate && resolution?.[history.viewer]
      history.silent({ ...event, ...(ownerEvent && { ownerEvent }), ...(owner && { owner }) }, origin)
    }
  }

  boost(change: BreakerBoost, payment?: EventRef) {
    const boost = Object.freeze(change)
    for (const history of this.histories)
      history.silent({ kind: 'run', side: 'runner', boost }, payment && { entry: payment, action: this.game.effectAction })
  }

  draw(side: Side, uids: string[], source?: Piece, owner?: EventRef) {
    const count = uids.length
    const text = L.lower(L.line(side, 'other', L.text(side === 'corp'
      ? count === 1 ? 'Corp draws {n} card' : 'Corp draws {n} cards'
      : count === 1 ? 'Runner draws {n} card' : 'Runner draws {n} cards', { n: count }), sourceName(source)))
    const event: DrawEvent = { kind: 'draw', side, count, ...(source && { source: source.id }) }
    const visible = { ...event, uids: Object.freeze(uids) }
    for (const history of this.histories)
      history.push(text, history.hasSeatView(side) ? visible : event, owner && { entry: owner })
    const entry = this.mark()
    if (!owner && !source) this.claimBasic(entry, 'draw', side)
    return entry
  }

  // A search may park the chosen card outside the deck just long enough
  // to shuffle. It has no visible set-aside position until a decision.
  private zoneOf(card: Piece) {
    return card.zone === 'other' ? (this.searched?.has(card) ? 'deck' : 'aside') : card.zone
  }

  reveal(side: Side, pieces: Piece[], source?: Piece, { by, capitalized, hideOrigin }: RevealOptions = {}) {
    const ids = Object.freeze(pieces.map(p => p.id))
    const event: RevealEvent = { kind: 'reveal', side, ids }
    if (source) event.source = source.id
    const from = this.zoneOf(pieces[0])
    if (!hideOrigin && (from === 'hand' || from === 'deck' || from === 'discard' || from === 'installed' || from === 'aside')
        && pieces.every(p => this.zoneOf(p) === from)) event.from = from
    const list = L.list(pieces)
    const shown = by ? L.line(side, 'other', L.text('{card} reveals {card2}', { card: L.card(by), card2: list }))
      : L.line(side, 'other', L.text(side === 'corp' ? 'Corp reveals {card}' : 'Runner reveals {card}', { card: list }),
        source && !pieces.includes(source) && L.card(source))
    const entry = this.append(by || capitalized ? shown : L.lower(shown), undefined, event)
    // Only the server may match a revealed copy to its next move. A
    // title match could leak a private selection among several copies.
    this.singleReveal = pieces.length === 1 ? { card: pieces[0], event: this.seats.omni.events.at(-1)!, at: entry } : undefined
  }

  private transfer(move: TransferEvent, reveal?: EventRef, origin = this.origin()) {
    const { handUid, ...publicMove } = move
    for (const history of this.histories) {
      const event = history.hasSeatView(move.side) && handUid ? move : publicMove
      const revealAt = reveal?.[history.viewer]
      const revealEvent = reveal?.events?.[history.viewer]
      history.silent({ ...event, ...(revealAt && { revealAt }), ...(revealEvent && { revealEvent }) }, origin)
    }
  }

  // Use visibility in the discard pile, before the card gets a new private
  // hand handle. The animation and its log entry belong to the same move.
  private recover(card: Piece, handUid: string, source: Piece | undefined, revealed: boolean) {
    const side = card.owner
    const event = { kind: 'recover' as const, side, ...(source && { source: source.id }), ...(revealed && { revealed }) }
    const via = sourceName(source)
    for (const history of this.histories) {
      const name = revealed || isVisible(history.viewer, card) ? L.card(card) : L.msg('a facedown card')
      const message = side === 'corp'
        ? L.text('Returned {card} from {server} to {server2}', { card: name, server: L.msg('Archives'), server2: L.msg('HQ') })
        : L.text('Returned {card} from the heap to the grip', { card: name })
      history.push(L.line(side, 'other', via, message), history.hasSeatView(side) ? { ...event, handUid } : event)
    }
  }

  moved(card: Piece, destination: string, nextUid: string, source?: Piece, context?: ReturnContext) {
    const { owner: side, zone } = card
    const reveal = this.singleReveal
    this.singleReveal = undefined
    if (zone === destination) return
    if (zone === 'deck' && destination === 'other') (this.searched ??= new Set()).add(card)
    if (destination !== 'deck' && destination !== 'hand' && destination !== 'discard') return
    if (zone === 'installed' || zone === 'hosted' || context === 'hostedShuffle') {
      if (destination !== 'discard') this.returned(card, destination, nextUid, source, context)
      return
    }
    if (zone === 'scored' && destination === 'hand') {
      const name = L.card(card)
      this.append(L.line(side, 'other', sourceName(source), side === 'corp'
        ? L.text('{card} returned to {server}', { card: name, server: L.msg('HQ') })
        : L.text('{card} returned to the grip', { card: name })))
      return
    }
    const from = destination === 'hand' ? this.zoneOf(card) : zone
    if (from !== 'hand' && from !== 'discard' && from !== 'deck' && from !== 'aside') return
    const move: TransferEvent = { kind: 'transfer', side, from, destination }
    if (from === 'hand') {
      move.handUid = card.uid
      if (side === 'runner' && destination === 'discard') move.id = card.id
    }
    if (destination === 'hand') {
      const revealed = reveal?.card === card && reveal.event === this.seats.omni.events.at(-1)
      if (from === 'discard') return this.recover(card, nextUid, source, revealed)
      move.handUid = nextUid
      if (revealed) move.revealed = true
    }
    if (source) move.source = source.id
    // A shuffle owns all cards put back as part of the same instruction.
    // Do not publish individual origins before we know that choice is public.
    if (move.destination === 'deck') this.placements.push({ move, origin: this.origin() })
    else this.transfer(move, move.revealed ? reveal?.at : undefined)
  }

  shuffle(side: Side, source?: Piece, batch?: ShuffleBatch | 'opening') {
    if (this.placements.length) this.placements = this.placements.filter(m => m.move.side !== side)
    if (batch === 'opening') return
    const event = { kind: 'shuffle' as const, side, ...(source && { source: source.id }) }
    // Searches, returns from play and mixed/private origins only announce
    // the shuffle. Never infer which pile supplied a card from a count delta.
    if (!batch) {
      for (const history of this.histories) history.silent(event)
      return
    }
    const text = shuffleMessage(side, batch, sourceName(source))
    this.append(L.line(side, 'other', text), undefined, batch.count ? { ...event, ...batch } : event)
  }

  install(text: L.StructuredLog, card: Piece, origin: { zone: string; handUid?: string; source?: string; clickCost?: number }, swap = false) {
    const { uid, owner: side } = card
    // A swap can leave both pile sizes unchanged. Don't associate the
    // new slot with a private choice or a particular card in Archives.
    const cause = this.game.resources.actionOrigin('install', uid)
    const publicZone = !swap && ['hand', 'deck', 'discard', 'hosted'].includes(origin.zone)
    for (const history of this.histories) {
      const { viewer } = history
      const event: InstallEvent = { kind: 'install', side, uid }
      if (card.host) event.host = card.host.uid
      if (origin.source) event.source = origin.source
      if (isVisible(viewer, card)) event.id = card.id
      if (publicZone || history.hasSeatView(side)) event.zone = origin.zone
      if (history.hasSeatView(side) && origin.handUid) event.handUid = origin.handUid
      history.push(text, event, cause)
    }
    const entry = this.mark()
    this.stats?.activate(uid, entry)
    if (origin.clickCost) this.detail(entry, { kind: 'clickCost', side, amount: -origin.clickCost })
    return entry
  }

  private returned(card: Piece, destination: 'hand' | 'deck', nextUid: string, source?: Piece, context?: ReturnContext) {
    const { owner: side, uid } = card
    const pile = destination === 'hand' ? (side === 'corp' ? 'HQ' : 'the grip') : (side === 'corp' ? 'R&D' : 'the stack')
    for (const history of this.histories) {
      const { viewer } = history
      const privateView = history.hasSeatView(side)
      if (context === 'privateSwap' && !privateView) continue
      const event: ReturnEvent = { kind: 'return', side, uid, destination }
      if (source) event.source = source.id
      if (isVisible(viewer, card)) event.id = card.id
      if (destination === 'hand' && privateView) event.handUid = nextUid
      // The swap or batch shuffle already has a log entry.
      if (context) history.silent(event)
      else {
        const via = source && source.id !== event.id && source
        const ice = card.zone === 'installed' && card.card.type === 'ice'
        const name = event.id ? L.card(card)
          : ice ? L.msg(via ? 'unrezzed ice' : 'Unrezzed ice') : L.msg(via ? 'a facedown card' : 'A facedown card')
        const cause = via ? L.card(via) : undefined
        const message = side === 'corp'
          ? cause ? L.text('{card} returned {card2} to {server}', { card: cause, card2: name, server: L.msg(pile) })
            : L.text('{card} returned to {server}', { card: name, server: L.msg(pile) })
          : cause ? L.text(destination === 'hand' ? '{card} returned {card2} to the grip' : '{card} returned {card2} to the stack',
              { card: cause, card2: name })
            : L.text(destination === 'hand' ? '{card} returned to the grip' : '{card} returned to the stack', { card: name })
        history.push(L.event(message), event)
      }
    }
  }

  sabotage(event: SabotageEvent, lost: Piece[], source?: Piece) {
    const { hq, rd } = event
    const ids = Object.freeze(lost.map(p => p.id))
    const text = L.event(L.text('Sabotage {n}', { n: lost.length }),
      !!hq && L.text('{n} from {server}', { n: hq, server: L.msg('HQ') }),
      !!rd && L.text('{n} from {server}', { n: rd, server: L.msg('R&D') }),
      sourceName(source))
    for (const history of this.histories)
      history.push(text, history.hasSeatView('corp') ? { ...event, ids } : event)
  }

  trash(text: L.StructuredLog, before: Piece, after: Piece, receipt?: TrashReceipt, cause?: LogOrigin) {
    const { zone, owner: side } = before
    const from = side === 'corp' ? accessOrigin(before) : undefined
    for (const history of this.histories) {
      const { viewer } = history
      const event: TrashEvent = { kind: 'trash', side, zone }
      if (receipt) {
        event.owner = receipt.owner[viewer]
        event.role = receipt.role
      }
      if (from) event.from = from
      if (after.zone === 'other') event.removed = true
      if (isVisible(viewer, after)) event.id = before.id
      if (side === 'corp' && zone === 'deck' && after.zone === 'discard' && history.hasSeatView(side))
        event.facedown = !after.faceup
      if (zone === 'installed' || zone === 'hosted' || (zone === 'hand' && history.hasSeatView(side)))
        event.uid = before.uid
      history.push(text, event, receipt ? { entry: receipt.owner } : cause)
    }
    const entry = this.mark()
    if (zone === 'installed' || zone === 'hosted') this.stats?.activate(before.uid, entry)
    return entry
  }

  damage(amount: number, type: DamageType, cards: Piece[], from?: Origin | { entry: EventRef }, fatal?: { grip: number; tags: number }, formula?: DamageFormula) {
    const origin = from && 'id' in from ? from : undefined
    const text = L.line('runner', 'damage', L.text('Runner suffers {damage}', { damage: L.damage(amount, type) }),
      origin && !origin.audience && L.card(origin))
    // Older interrupted hits carry the print and slot but no captured link.
    const cause = from && 'entry' in from ? from : origin
      ? origin.cause ?? cardOrigin(origin, origin.audience, origin.slot) : this.origin()
    if (!amount) return this.game.effect('damage', text, cause)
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
        lost: history.hasSeatView('runner') ? losses : publicLosses,
      }, cause)
    }
    return this.mark()
  }

  endStep() {
    // A replacement draw or interrupted run might not have a caption.
    // Record the basic spend before the next decision resets the details.
    if (this.basicCost) {
      const { side, amount, kind } = this.basicCost
      this.basicCost = undefined
      const entry = this.game.effect('payment', L.line(side, 'economy', L.text(side === 'corp' ? 'Corp spends {clicks}' : 'Runner spends {clicks}',
        { clicks: L.clicks(amount) })), ruleOrigin(kind))
      this.detail(entry, { kind: 'clicks', side, amount: -amount })
    }
    // Choosing which subroutines to break can pause after spending a
    // counter. Record the cost now, before the next decision or a restore.
    if (this.breakCost) {
      const { card, detail, origin } = this.breakCost
      this.breakCost = undefined
      const cost = L.text('Runner spends {counter}', { counter: L.counter(-detail.amount, detail.counter) })
      const entry = this.game.effect('payment', L.runner(cost, L.card(card)), origin)
      this.detail(entry, detail)
    }
    this.singleReveal = undefined
    this.searched = undefined
    for (const { move, origin } of this.placements) this.transfer(move, undefined, origin)
    this.placements.length = 0
    this.stats?.finish(this.game, this.histories)
    this.stats = undefined
    for (const history of this.histories) history.endStep()
  }

  project(viewer: Viewer) {
    const history = viewer === 'spectator' ? this.publicHistory : this.seats[viewer]
    if (!history) throw Error('Public history is unavailable')
    const { count, logMessages, events, boardReceipts } = history
    return {
      log: logMessages.map(m => m.raw), logMessages: logMessages.slice(), logCount: count,
      eventCount: history.eventCount, events: events.length ? events.slice() : undefined,
      statChanges: history.statChanges,
      boardReceipts: boardReceipts.length ? boardReceipts.slice() : undefined,
    }
  }
}
