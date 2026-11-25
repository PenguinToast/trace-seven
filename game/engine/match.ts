import { noteRunnerEvent } from './cards/shared/runnerHistory.ts'
/** The canonical match lives only on the server. A seeded input transcript is
 * its portable continuation, including suspended nested ability programs. */
import { createHmac } from 'node:crypto'
import { cards, type Deck } from '../catalog.ts'
import { supported } from '../registry.ts'
import { duringRun, sourcePiece, choiceValue, type RuleChoice, type TrashActor } from './api.ts'
import type { Puzzle } from '../puzzles/types.ts'
import { Objective, placePuzzle } from './puzzle.ts'
import { Mission, prepare } from './mission.ts'
import { selectSetup } from '../story/setup.ts'
import { parseStop, type Policies, type Stop } from './timing.ts'
import { InvalidDiscard, validateDiscards } from './turnDiscard.ts'
import type { MovePlan, Side, View, Frame, MissionId, MissionSetup } from '../types.ts'
import type {
  Game,
  Piece,
  PickDetails,
  PlayerState,
  Site,
  Run,
  Flow,
  Decision,
  Definition,
  Option,
  Effect,
  Subroutine,
} from './api.ts'
import { boardView, hqVisible, isVisible } from './projection.ts'
import { def, sub, title, action } from './pieces.ts'
import { refreshSubs } from './encounterSubs.ts'
import { InvalidBreak, breakers, outsidePumps, plannedBreak, rankPumps } from './breakers.ts'
import { responseKey, recordRunPass, shouldPause } from './priority.ts'
import { semanticIds } from './choices.ts'
import { TimingRoute, wireOrder, type ReplayInput } from './replay.ts'

const sides: Side[] = ['corp', 'runner']
const other = (s: Side): Side => (s === 'corp' ? 'runner' : 'corp')
const noop = function* () {}
const bag = () => Object.create(null) as Record<string, number>
const central = (id: string) => ['hq', 'rd', 'archives'].includes(id)
const control = (key: string) =>
  key === 'concede' || key === 'windows' || key === 'funding' || key === 'hold' || !!parseStop(key)
const Halt = Symbol('result')
type Occurrence = { event: string; target?: Piece; extra?: Effect }
export class InvalidInstall extends Error {}
function remove<T>(list: T[], item: T) {
  const index = list.indexOf(item)
  if (index >= 0) list.splice(index, 1)
}
// A snapshot needs the recent events and every event since the last input.
// Count separately per viewer so even the number of private events stays private.
class Transcript {
  entries: string[] = []
  count = 0
  private previous = 0
  push(text: string) {
    this.entries.push(text)
    this.count++
  }
  endStep() {
    const keep = Math.max(18, this.count - this.previous)
    if (this.entries.length > keep) this.entries.splice(0, this.entries.length - keep)
    this.previous = this.count
  }
}
export class Match implements Game {
  private seed: string
  private lists: Record<Side, Record<string, number>>
  private trashSerial = 0
  private randomIndex = 0
  private uidIndex = 0
  private remote = 0
  private generation = 0
  private effectSide?: Side
  private flatline?: View['flatline']
  private privateSource?: Side | 'omni'
  private transitions = 0
  private disclosure = 0
  private transcript = { corp: new Transcript(), runner: new Transcript(), omni: new Transcript() }
  private manualFunding = { corp: false, runner: false }
  private manualWindows = { corp: false, runner: false }
  private policies: Record<Side, Policies> = { corp: {}, runner: {} }
  private holds = { corp: false, runner: false }
  private declinedDuringBreak?: Set<string>
  private selectedBreak?: () => Flow
  private responsePass = ''
  private windowDepth = 0
  private installing = new Set<Site>()
  private installPlan?: { incoming: string; site: Site; replacing: Piece[] }
  private program: Flow
  private current!: Decision
  private route?: TimingRoute
  private order?: number[]
  private reveal?: Piece
  private mission?: Mission
  private objective?: Objective
  private accessedRoot?: string
  private persistent: Piece[] = []
  private delayed: Piece[] = []
  private reversible = false
  private agendaWin?: View['agendaWin']
  private failedDraw?: number
  goal: number
  corp: PlayerState
  runner: PlayerState
  active: Side = 'corp'
  turn = 0
  serial = 0
  flags = bag()
  run?: Run
  servers: Site[] = ['HQ', 'R&D', 'Archives'].map((label, i) => ({
    id: ['hq', 'rd', 'archives'][i],
    label,
    ice: [],
    root: [],
  }))
  rig: Piece[] = []
  winner?: Side
  reason?: string
  constructor(seed: string, corp: Deck, runner: Deck, mission?: MissionId, puzzle?: Puzzle) {
    this.seed = seed
    this.lists = { corp: Object.freeze({ ...corp.cards }), runner: Object.freeze({ ...runner.cards }) }
    this.goal = corp.format === 'starter' && runner.format === 'starter' ? 6 : 7
    this.corp = this.player(corp)
    this.runner = this.player(runner)
    if (puzzle) this.objective = new Objective(puzzle)
    if (mission) this.mission = new Mission(mission)
    this.program = this.match(mission ? selectSetup(mission, corp, runner, (n) => this.random(n)) : undefined)
    this.next()
    for (const log of Object.values(this.transcript)) log.endStep()
  }
  private uid() {
    return createHmac('sha256', this.seed)
      .update('handle' + this.uidIndex++)
      .digest('base64url')
      .slice(0, 14)
  }
  random(n: number) {
    if (n < 1 || n > 4294967296) throw Error('Invalid random domain')
    let v
    do {
      v = createHmac('sha256', this.seed)
        .update('sample' + this.randomIndex++)
        .digest()
        .readUInt32LE(0)
    } while (v >= 4294967296 - (4294967296 % n))
    this.disclosure++
    return v % n
  }
  shuffle(side: Side) {
    const d = this[side].deck
    for (let n = d.length - 1; n > 0; --n) {
      const j = this.random(n + 1)
      ;[d[n], d[j]] = [d[j], d[n]]
    }
    for (const p of d) p.uid = this.uid()
  }
  private player(deck: Deck): PlayerState {
    const piece = (id: string, zone = 'deck'): Piece => {
      if (!supported.has(id)) throw Error('Unsupported card: ' + id)
      return {
        id,
        card: cards[id],
        uid: this.uid(),
        owner: deck.side,
        zone,
        rezzed: false,
        faceup: false,
        counters: bag(),
        marks: bag(),
        installed: -1,
      }
    }
    return {
      identity: piece(deck.identity, 'identity'),
      deck: Object.keys(deck.cards)
        .sort()
        .flatMap((id) => Array.from({ length: deck.cards[id] }, () => piece(id))),
      hand: [],
      discard: [],
      scored: [],
      other: [],
      credits: 5,
      clicks: 0,
      tags: 0,
      badPub: 0,
      core: 0,
      points: 0,
      extraPoints: 0,
    }
  }
  log(text: string, side?: Side) {
    if (side !== 'runner') this.transcript.corp.push(text)
    if (side !== 'corp') this.transcript.runner.push(text)
    this.transcript.omni.push(text)
    if (side) this.disclosure++
  }
  revealCards(side: Side, pieces: Piece[]) {
    if (!pieces.length) return
    this.log(side + ' reveals ' + pieces.map(title).join(', '))
    this.disclosure++
    if (side === 'corp' && !this.flags.revealed) {
      this.flags.revealed = 1
      this.corp.credits += this.mod('revealCredit')
    }
  }
  private creditEvents: string[] = []
  private emptied = new Set<Piece>()
  private sources(side: Side, purpose: string, target?: Piece) {
    return this.activeCards(side).filter(
      (p) =>
        p.counters.credit > 0 &&
        (purpose !== 'stealth' || sub(p, 'stealth')) &&
        def(p).creditFor?.(this, p, purpose, target),
    )
  }
  private playPayment?: Occurrence[]
  private creditOutcomes() {
    // One cost, one checkpoint (CR 10.3.4). Spending from several
    // accounts can meet different trigger conditions at once. Collect
    // them before either player gets priority, including "when empty".
    const outcomes: Occurrence[] = Array.from(new Set(this.creditEvents.splice(0)), (event) => ({ event }))
    for (const p of this.emptied) {
      if (p.zone === 'installed' && !p.counters.credit)
        outcomes.push({ event: 'empty', target: p, extra: def(p).empty })
    }
    this.emptied.clear()
    return outcomes
  }
  private *settleCredits(): Flow {
    const outcomes = this.creditOutcomes()
    if (outcomes.length) yield* this.triggers('payment', undefined, undefined, outcomes)
  }
  money(side: Side, purpose = '', target?: Piece) {
    if (side === 'runner' && this.flags.noSpend) return 0
    let n = 0
    if (purpose !== 'stealth') {
      if (side === 'corp' || !this.flags.freezePool) n += this[side].credits
      if (side === 'runner') n += this.run?.credits ?? 0
    }
    for (const p of this.sources(side, purpose, target)) n += p.counters.credit
    return n
  }
  gain(side: Side, n: number) {
    if (n < 0 && side === 'runner' && this.flags.freezePool) return
    if (n < 0 && side === 'runner' && this.runner.credits && duringRun(this) && this.effectSide === 'corp')
      this.corp.credits += this.mod('corpDemand')
    this[side].credits = Math.max(0, this[side].credits + n)
  }
  // Credit triggers belong to the instruction that granted the credits.
  // A nested ability can also spend or gain credits before a card finishes.
  *gainFrom(source: Piece, n: number): Flow {
    this.gain(source.owner, n)
    if (n > 0 && (source.card.type === 'agenda' || source.card.type === 'operation'))
      yield* this.emit('agendaOpCredit', source)
  }
  // Compute a full allocation before deducting any credits. The optional
  // manual policy prompts only where there is more than one legal allocation.
  *fund(side: Side, amount: number, purpose = '', target?: Piece, extraPlayCost = false): Flow {
    if (amount <= 0) return
    const accounts: { label: string; total: number; used: number; card?: Piece; temporary?: boolean }[] = []
    const temporary = side === 'runner' && purpose !== 'stealth' ? this.run?.credits : 0
    if (temporary) accounts.push({ label: 'Run credits', temporary: true, total: temporary, used: 0 })
    const sources = this.sources(side, purpose, target)
    const event = this.run?.source
    if (event && event.card.type === 'event' && sources.indexOf(event) > 0) {
      sources.splice(sources.indexOf(event), 1)
      sources.unshift(event)
    }
    for (const p of sources) accounts.push({ label: title(p), total: p.counters.credit, used: 0, card: p })
    const pool =
      purpose === 'stealth' || (side === 'runner' && this.flags.freezePool) ? 0 : this[side].credits
    if (pool) accounts.push({ label: 'Credit pool', total: pool, used: 0 })
    let available = accounts.reduce((sum, a) => sum + a.total, 0),
      owed = amount
    if (available < owed) throw Error('Unpayable cost')
    for (const a of accounts) {
      available -= a.total
      const min = Math.max(0, owed - available),
        max = Math.min(owed, a.total)
      let pay = max
      if (min < max && this.manualFunding[side]) {
        const numbers = Array.from({ length: max - min + 1 }, (_, i) => max - i)
        const message =
          'Pay ' + owed + ' credits · How many from ' + a.label + ' (' + a.total + ' available)?'
        const index = yield* this.choose(
          side,
          message,
          numbers.map((n) => ({
            value: JSON.stringify(['fund', a.temporary ? 'run' : (a.card?.uid ?? 'pool'), purpose, target?.uid, n]),
            label: n + ' from ' + a.label,
          })),
          a.card ?? target,
        )
        pay = numbers[index]
      }
      a.used = pay
      owed -= pay
      if (!owed) break
    }
    if (side === 'runner' && duringRun(this) && this.effectSide === 'corp')
      this.corp.credits += this.mod('corpDemand')
    let outside = false,
      installed = false,
      companion = false
    for (const a of accounts) {
      if (!a.used) continue
      if (a.temporary) {
        this.run!.credits -= a.used
        outside = true
      } else if (!a.card) this[side].credits -= a.used
      else {
        const p = a.card
        p.counters.credit -= a.used
        if (side === 'runner') {
          if (duringRun(this)) {
            outside = true
            if (p.card.type === 'hardware') this.creditEvents.push('usedHardware')
          }
          if (p.zone === 'installed') installed = true
        }
        if (!p.counters.credit && def(p).empty) this.emptied.add(p)
        if (sub(p, 'companion')) companion = true
        this.log('Spent ' + a.used + ' from ' + title(p))
      }
    }
    if (outside) this.creditEvents.push('spendOutside')
    if (installed) {
      if (companion) this.flags.companion = (this.flags.companion || 0) + 1
      this.flags.spentCompanion = companion ? this.flags.companion : 0
      this.flags.spendInstalled = (this.flags.spendInstalled || 0) + 1
      this.creditEvents.push('spendInstalled')
    }
    if (this.creditEvents.length || this.emptied.size) {
      if (extraPlayCost) this.playPayment = this.creditOutcomes()
      else yield* this.settleCredits()
    }
  }
  installed(side: Side) {
    return side === 'runner' ? this.rig.slice() : this.servers.flatMap((s) => [...s.ice, ...s.root])
  }
  subtype(p: Piece, type: string) {
    return (
      sub(p, type) ||
      (p.rezzed && !!p.marks['gained:' + type]) ||
      !!this.run?.boosts['type:' + type + ':' + p.uid] ||
      !!this.mod('subtype:' + type, p)
    )
  }
  hosted(host: Piece) {
    return [...this.rig, ...this.runner.other, ...this.corp.other].filter((p) => p.host === host)
  }
  host(host: Piece, p: Piece, faceup = true) {
    this.move(p, 'other')
    p.zone = 'hosted'
    p.faceup = faceup
    p.host = host
    if (!faceup) p.uid = this.uid()
    this.log(title(host) + ' hosts ' + (faceup ? title(p) : 'a facedown card'))
  }
  private blankRoot(p: Piece) {
    return (
      !!this.run?.flags.blankRoot &&
      duringRun(this) &&
      p.zone === 'installed' &&
      p.server === this.run.server &&
      p.card.type !== 'ice'
    )
  }
  // Losing all abilities also removes text that would function on an
  // inactive card, such as access triggers and additional costs (CR 9.1.9a).
  private abilitiesOf(p: Piece): Definition {
    return this.blankRoot(p) ? {} : def(p)
  }
  activeCards(side?: Side): Piece[] {
    if (!side) return [...this.activeCards(this.active), ...this.activeCards(other(this.active))]
    return [
      ...(this.flags.blank ? [] : [this[side].identity]),
      ...this.installed(side).filter(
        (p) => side === 'runner' || ((p.rezzed || def(p).faceup) && !this.blankRoot(p)),
      ),
      ...(side === 'corp'
        ? [...this.corp.scored, ...this.runner.scored.filter((p) => def(p).stolenActive)]
        : []),
      ...this[side].other.filter((p) => p.marks.resolving),
    ]
  }
  private protectedFromRunner(p: Piece) {
    // Title restrictions (Perfect Recall) cannot prevent blind trashing.
    // A revealed access is visible for the duration of that access.
    const flags = this.run?.flags
    return (
      !!flags &&
      duringRun(this) &&
      (!!flags['block:' + p.id] || (!!flags.blockAgenda && p.card.type === 'agenda')) &&
      (this.reveal === p || isVisible('runner', p))
    )
  }
  mod(key: string, target?: Piece, side?: Side): number {
    if (key === 'cannotTrash' && target?.owner === 'corp') {
      if ((this.run?.flags.noTrash && duringRun(this)) || this.protectedFromRunner(target)) return 1
    }
    const list = this.activeCards(side)
    if ((key === 'trashCost' || key === 'stealGrip') && duringRun(this)) list.push(...this.persistent)
    return list.reduce((n, p) => n + (def(p).mod?.[key]?.(this, p, target) ?? 0), 0)
  }
  boost(p: Piece, n: number) {
    const r = this.run
    if (r?.phase === 'encounter-ice') r.boosts[p.uid] = (r.boosts[p.uid] || 0) + n
    else if (r && this.mod('retainBoost', p)) {
      const key = 'retained:' + p.uid
      r.flags[key] = (r.flags[key] || 0) + n
    }
    // Otherwise the modifier expires at the next checkpoint (CR 3.9.5d).
  }
  strength(p: Piece) {
    const retained = this.run?.flags['retained:' + p.uid] ?? 0
    return (
      (retained && this.mod('retainBoost', p) ? retained : 0) +
      (p.card.strength ?? 0) +
      (p.marks.strengthTurn === this.serial ? p.marks.turnStrength : 0) +
      (this.run?.boosts[p.uid] ?? 0) +
      (this.run?.flags['strength:' + p.uid] ?? 0) +
      (def(p).strength?.(this, p) ?? 0) +
      this.mod('strength', p)
    )
  }
  handSize(side: Side) {
    return (
      5 -
      this[side].core +
      this.mod('handSize', this[side].identity, side) +
      this.mod('opposingHandSize', this[side].identity, other(side))
    )
  }
  memory() {
    return this.rig.reduce((sum, p) => sum + (p.card.memory ?? 0), 0)
  }
  maxMemory() {
    return 4 + this.mod('mu', undefined, 'runner')
  }
  private *enforceMemory(): Flow {
    const excess = this.memory() - this.maxMemory()
    if (excess <= 0) return
    const programs = this.rig.filter((t) => (t.card.memory ?? 0) > 0)
    const selected = new Set<Piece>()
    let total = 0,
      smallest = Infinity
    while (total < excess) {
      // CR 10.3.1e. Allow any inclusion-minimal set. Every program
      // selected so far must still be necessary in the final set.
      const remaining = programs.filter((t) => !selected.has(t))
      const valid = remaining.filter((t) => {
        const size = t.card.memory!
        const need = excess - total - size
        const limit = need + Math.min(size, smallest) - 1
        if (need <= 0) return limit >= 0
        const possible = new Uint8Array(limit + 1)
        possible[0] = 1
        for (const other of remaining) {
          if (other === t) continue
          const n = other.card.memory!
          for (let k = limit; k >= n; k--)
            if (possible[k - n]) {
              if (k >= need) return true
              possible[k] = 1
            }
        }
        return false
      })
      const t = yield* this.pick('runner', 'Free memory · Trash a program', valid)
      if (!t) throw Error('No legal selection to free memory')
      selected.add(t)
      total += t.card.memory!
      smallest = Math.min(smallest, t.card.memory!)
    }
    yield* this.trashMany([...selected], 'game')
  }
  advancement(p: Piece) {
    return Math.max(
      0,
      (p.card.advancement ?? 0) + (this.abilitiesOf(p).requirement?.(this, p) ?? 0) + this.mod('advancement', p),
    )
  }
  finish(winner: Side, reason: string): never {
    if (winner === this.objective?.position.side && !this.objective.accepts(reason)) {
      winner = other(winner)
      reason = 'Different win condition'
    }
    this.winner = winner
    this.reason = reason
    this.log(winner + ' wins · ' + reason)
    throw Halt
  }
  private pointTotal(pl: PlayerState) {
    return (
      pl.extraPoints +
      pl.scored.reduce(
        (n, p) => n + (p.card.points ?? 0) + (p.marks.bonusPoints || 0) + this.mod('points', p),
        0,
      )
    )
  }
  private check(scored?: { side: Side; id: string; from?: string; previous: number }) {
    for (const side of sides) {
      const pl = this[side]
      pl.points = this.pointTotal(pl)
      if (scored?.side === side && this.objective?.collected(side, scored.id, scored.from))
        this.finish(side, 'Puzzle solved')
      if (pl.points >= this.goal + this.mod('goal', pl.identity, side)) {
        if (scored?.side === side)
          this.agendaWin = { source: scored.id, from: scored.from, previous: scored.previous }
        this.finish(side, 'Agenda points')
      }
    }
    this.servers = this.servers.filter(
      (s) => central(s.id) || s.ice.length || s.root.length || this.installing.has(s),
    )
    const r = this.run
    if (r && !r.flags.offRun && !this.servers.some((s) => s.id === r.server)) {
      // CR 8.5.8. Finish exchanging priority before the run ends.
      if (!r.ended && !r.successful) r.flags.vanished = 1
      if (!this.windowDepth) r.ended = true
    }
    this.mission?.check(this)
  }
  *choose(side: Side, msg: string, choices: RuleChoice[], focus?: Piece): Flow<number> {
    if (!choices.length) throw Error('No options for ' + msg)
    return yield {
      side,
      phase: 'choice',
      prompt: msg,
      focus,
      options: choices.map((item) => {
        const { label, value } = typeof item === 'string' ? { label: item, value: item } : item
        return { kind: 'choice', label, [choiceValue]: value }
      }),
    }
  }
  private usedOptional(side: Side, focus?: Piece) {
    if (side === 'runner' && this.run && focus?.card.type === 'hardware' && focus.zone === 'installed')
      this.creditEvents.push('usedHardware')
  }
  *yes(side: Side, msg: string, focus?: Piece): Flow<boolean> {
    // A declined optional response applies only to identical opportunities
    // inside this one shortcut. A fresh activation always asks again.
    const declined =
      focus && this.policy(side, 'encounter-ice') === 'smart' ? this.declinedDuringBreak : undefined
    const key = declined ? side + focus!.uid + msg : ''
    const skip =
      this.route && focus && this.declinedDuringBreak
        ? this.route.decide('repeat/' + side + '/' + focus.uid, () => !!declined?.has(key))
        : declined?.has(key)
    if (skip) return false
    const accepted =
      (yield* this.choose(
        side,
        declined ? msg + ' (No skips repeats during this break.)' : msg,
        [{ value: 'yes', label: 'Yes' }, { value: 'no', label: 'No' }],
        focus,
      )) === 0
    if (!accepted) declined?.add(key)
    if (accepted) this.usedOptional(side, focus)
    return accepted
  }
  private hiddenName(p: Piece) {
    const s = this.servers.find((s) => s.id === p.server)
    if (!s) return 'Facedown card'
    const i = s.ice.indexOf(p)
    return s.label + ' · ' + (i >= 0 ? 'ice ' + (i + 1) : 'root ' + (s.root.indexOf(p) + 1))
  }
  *pick(
    side: Side,
    msg: string,
    pieces: Piece[],
    optional = false,
    focus?: Piece,
    details?: PickDetails,
  ): Flow<Piece | undefined> {
    if (!pieces.length) return
    // Search menus show a sorted list without revealing deck order.
    const list = pieces.every((p) => p.zone === 'deck')
      ? pieces.slice().sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0))
      : pieces
    const options: Option[] = list.map((p) => {
      if (!isVisible(side, p)) return { kind: 'select', label: this.hiddenName(p), card: p.uid }
      const a = action('select', title(p), p)
      if (details?.discardCount) a.discardCount = details.discardCount
      if (side === p.owner && details?.installDiscount !== undefined) {
        if (details.server) a.fixedServer = details.server
        this.quoteInstall(a, p, details.installDiscount, details.server)
        if (details.inwardFrom && a.serverInstall) a.serverInstall.inwardFrom = details.inwardFrom
      }
      return a
    })
    if (optional) options.push({ kind: 'choice', label: 'Decline', [choiceValue]: 'decline' })
    const i = yield { side, phase: 'choice', prompt: msg, focus, options, pickProgress: details?.progress }
    const selected = list[i]
    if (selected && optional) this.usedOptional(side, focus)
    return selected
  }
  private *triggers(
    event: string,
    target?: Piece,
    extra?: Effect,
    batch?: Occurrence[],
    retained?: Piece[],
    conflicts?: Piece[],
  ): Flow {
    // The extra play cost (damage, trash, or tag removal) supplies the
    // checkpoint. Collect both sets of reactions before ordering either.
    if (this.playPayment) {
      batch = [...this.playPayment, ...(batch ?? [{ event, target, extra }])]
      this.playPayment = undefined
    }
    if (this.emptied.size || this.creditEvents.length) yield* this.settleCredits()
    if (++this.transitions > 512) throw Error('Excessive simultaneous ability resolutions · ' + event)
    if (this.run?.phase === 'encounter-ice') refreshSubs(this)
    const candidates = this.activeCards()
    const activeCount = candidates.length
    if (this.run?.flags.useSource && this.run.source && !candidates.includes(this.run.source))
      candidates.push(this.run.source)
    if (event === 'forfeit' && target && !candidates.includes(target)) candidates.push(target)
    if (event === 'derez' && target) {
      for (const key of Object.keys(target.marks)) if (key.startsWith('gained:')) delete target.marks[key]
      target.marks.derezzed = (target.marks.derezzed || 0) + 1
      if (this.run && target.card.type === 'ice') this.run.flags.derezzedIce = 1
    }
    if (event === 'runEnd' && this.run?.deferred) candidates.push(...this.run.deferred)
    candidates.push(...this.delayed)
    if (event === 'runEnd' || (event === 'steal' && duringRun(this))) candidates.push(...this.persistent)
    if (event === 'bypass' || event === 'runEnd')
      candidates.push(...this.runner.discard.filter((p) => def(p).discardTriggers?.includes(event)))
    if (event === 'turnStart')
      candidates.push(...this.corp.discard.filter((p) => def(p).discardTriggers?.includes(event)))
    if (retained) candidates.push(...retained)
    const queue: {
      card: Piece
      rule: string
      effect: Effect
      target?: Piece
      marks?: Piece['marks']
      epoch?: number
      active: boolean
    }[] = []
    const seen = new Set<Piece>()
    const enqueue = (
      card: Piece,
      rule: string,
      effect: Effect,
      target: Piece | undefined,
      active: boolean,
      stay = false,
    ) => {
      queue.push({
        card,
        rule,
        effect,
        target,
        active,
        marks: active || stay ? card.marks : undefined,
        epoch: card.marks.derezzed,
      })
    }
    // CR 9.12.2: all occurrences of one instruction share a reaction
    // window. Abilities phrased "1 or more" see the whole set only once.
    for (const item of batch ?? [{ event, target, extra }]) {
      const e = item.event,
        t = item.target
      noteRunnerEvent(this, e, t)
      if (item.extra && t)
        enqueue(
          t,
          e,
          item.extra,
          t,
          e !== 'access' && candidates.slice(0, activeCount).includes(t),
          e === 'trash',
        )
      for (const [i, p] of candidates.entries()) {
        const d = def(p),
          f = d.on?.[e]
        if (!f || d.when?.[e]?.(this, p, t) === false) continue
        if (d.oncePerTrash && e === 'trash') {
          if (seen.has(p)) continue
          seen.add(p)
        }
        // A later zone change must not erase the earlier trash occurrence.
        enqueue(p, 'on/' + e, f, batch && event === 'trash' && t ? { ...t } : t, i < activeCount)
      }
    }
    // Match conditions before checking uniqueness or memory (CR 10.3.1a).
    // Removals belong to the next checkpoint, before priority (9.2.4e).
    // Removed sources lose pending abilities in this outer window (9.6.10).
    let resolved = !!(
      event === 'trash' &&
      batch?.some((o) => o.target?.marks.fromInstalled && o.target.owner === 'runner') &&
      this.memory() > this.maxMemory()
    )
    if (resolved) yield* this.enforceMemory()
    if (conflicts?.length) {
      yield* this.trashMany(conflicts, 'game')
      resolved = true
    }
    for (const side of [this.active, other(this.active)]) {
      let list = queue.filter((e) => e.card.owner === side)
      while (list.length) {
        if (event === 'replaceBreach' && this.run?.flags.noBreach) return
        if (
          (event === 'encounter' ||
            event === 'approachIce' ||
            event === 'approachServer' ||
            event === 'runStart') &&
          (this.run?.ended || this.run?.flags.redirected || (event === 'encounter' && this.run?.flags.bypass))
        )
          return
        // CR 9.6.10 cancels pending abilities made inactive by earlier
        // resolutions. Zone changes replace marks even if a card returns.
        // Delayed effects and access triggers do not require an active card.
        if (resolved) {
          const active = this.activeCards(side)
          list = list.filter(
            ({ card, marks, epoch, active: required }) =>
              !marks ||
              (marks === card.marks &&
                epoch === marks.derezzed &&
                !marks.muted &&
                !marks.suppressHost &&
                (!required || active.includes(card))),
          )
          if (!list.length) break
        }
        let idx = 0
        if (list.length > 1) {
          const options = list.map((e) => {
            const p = e.card,
              t = e.target
            let label = title(p)
            if (list.some((o) => o.card !== p && o.card.id === p.id) && p.zone === 'installed') {
              label += ' · ' + (p.owner === 'corp' ? this.hiddenName(p) : 'Rig ' + (this.rig.indexOf(p) + 1))
            }
            if (batch && t && list.some((o) => o !== e && o.card === p) && isVisible(side, t))
              label += ' · ' + title(t)
            return { ...action('choice', label, p), [choiceValue]: JSON.stringify([e.rule, t?.uid]) }
          })
          idx = yield { side, phase: 'choice', prompt: 'Resolve which ability first?', options }
        }
        const e = list.splice(idx, 1)[0]
        if (event === 'encounter' && e.effect === extra && this.run) {
          // Interrupt the actual instruction. An earlier bypass may have
          // closed this reaction window before the ice ever triggers.
          this.run.flags.preventEncounter = 0
          yield* this.emit('beforeEncounter', e.card)
          if (this.run.flags.preventEncounter) {
            resolved = true
            continue
          }
        }
        const previous = this.effectSide
        this.effectSide = e.card.owner
        yield* e.effect(this, e.card, e.target)
        this.effectSide = previous
        yield* this.resolveEndRun()
        this.check()
        resolved = true
      }
    }
  }
  *emit(event: string, target?: Piece): Flow {
    if (event === 'purge') this.flags.purges = (this.flags.purges || 0) + 1
    if (event === 'agendaOpCredit') {
      if (this.flags.agendaOpCredit) return
      this.flags.agendaOpCredit = 1
    }
    yield* this.triggers(event, target)
  }
  private *controlled(side: Side, resolve: () => Flow): Flow {
    const previous = this.effectSide
    this.effectSide = side
    try {
      yield* resolve()
    } finally {
      this.effectSide = previous
    }
  }
  private detach(p: Piece) {
    for (const side of sides) {
      const pl = this[side]
      for (const zone of [pl.hand, pl.deck, pl.discard, pl.scored, pl.other]) remove(zone, p)
    }
    remove(this.rig, p)
    if (p.server) {
      const s = this.servers.find((s) => s.id === p.server)
      if (s) {
        const i = s.ice.indexOf(p)
        const r = this.run
        if (r && r.server === s.id && i >= 0 && i < r.position - 1) r.position--
        remove(s.ice, p)
        remove(s.root, p)
      }
    }
  }
  move(p: Piece, zone: 'hand' | 'deck' | 'discard' | 'other' | 'scored', side = p.owner) {
    if (p.counters.hostedBadPub && this.activeCards('corp').includes(p)) {
      this.corp.badPub += p.counters.hostedBadPub
      this.creditEvents.push('badPub')
    }
    if (this.run && p.host && def(p).mod?.retainBoost && this.mod('retainBoost', p.host) === 1)
      delete this.run.flags['retained:' + p.host.uid]
    const origin = p.zone
    // "Would be added" interrupts apply before the zone changes.
    const addedToScore = zone === 'scored' ? this.abilitiesOf(p).addedToScore : undefined
    if (p.zone === 'installed' && def(p).suppressHost && p.host?.marks.suppressHost)
      p.host.marks.suppressHost--
    if (p.zone === 'installed' && p.faceup && def(p).removeOnUninstall) zone = 'other'
    this.detach(p)
    p.faceup =
      zone === 'scored' ||
      zone === 'other' ||
      (zone === 'discard' && (side === 'runner' || p.rezzed || p.faceup))
    if (zone === 'hand' || zone === 'deck' || !p.faceup) p.uid = this.uid()
    p.zone = zone
    p.rezzed = false
    p.host = undefined
    // CR 1.13.13 preserves hosted counters between score areas.
    if (origin !== 'scored' || zone !== 'scored') p.counters = bag()
    p.marks = bag()
    if (zone === 'deck') this[side].deck.unshift(p)
    else this[side][zone].push(p)
    if (zone === 'discard' && side === 'corp') this.flags.addedArchives = 1
    addedToScore?.(this, p, side, origin)
    this.disclosure++
  }
  *uninstall(p: Piece, zone: 'hand' | 'deck' | 'discard' | 'other' | 'scored', side = p.owner): Flow {
    const children = p.zone === 'scored' && zone === 'scored' ? [] : this.hosted(p)
    this.move(p, zone, side)
    if (children.length) yield* this.trashMany(children, 'game')
    if (def(p).mod?.mu) yield* this.enforceMemory()
    if (this.creditEvents.length) yield* this.settleCredits()
  }
  *trash(p: Piece, faceup = false): Flow {
    yield* this.trashMany([p], undefined, faceup)
  }
  *trashMany(cards: Piece[], actor: TrashActor = this.effectSide ?? this.active, faceup = false): Flow {
    yield* this.trashBatch(cards, actor, faceup)
  }
  private *trashBatch(cards: Piece[], actor: TrashActor, faceup = false, damage = false): Flow {
    if (!cards.length) return
    const group = ++this.trashSerial
    // Attribution belongs to this instruction only. A prohibited trash
    // must leave the target untouched for later instructions.
    const direct = new Map(cards.map(p => [p, typeof actor === 'function' ? actor(p) : actor]))
    for (const [p, who] of direct) {
      if (p.owner !== 'corp' || who !== 'runner') continue
      if (this.mod('cannotTrash', p)) {
        direct.delete(p)
        continue
      }
      if (this.reveal === p) continue
      const fee = this.mod('trashGrip', p)
      if (fee > this.runner.hand.length) direct.delete(p)
      else if (fee) this.payGrip(fee)
    }
    if (!direct.size) return
    const affected = new Set(direct.keys())
    // Losing a host trashes its entire tree by game rule. A child already
    // chosen by the original instruction is trashed only once.
    for (const p of affected) for (const t of this.hosted(p)) affected.add(t)
    const receipts: Occurrence[] = [],
      retained: Piece[] = []
    const active = this.activeCards()
    const targets = [...affected].map((p) => ({ p, before: { ...p }, d: this.abilitiesOf(p) }))
    for (const { p, before, d } of targets) {
      const who = direct.get(p) ?? 'game'
      const prior = p.zone
      if (prior === 'installed' && p.owner === 'runner' && p.faceup && p.card.type === 'program')
        this.flags.trashedProgram = 1
      if (
        duringRun(this) &&
        who === 'runner' &&
        active.includes(p) &&
        p.rezzed &&
        p.card.text.includes('Persistent') &&
        this.reveal === p
      )
        this.persistent.push(before)
      this.move(p, 'discard')
      const m = p.marks
      if (who === 'runner' && this.reveal === p) this.mission?.collected(this.accessedRoot)
      m.trashBatch = group
      if (who === 'corp' && p.card.faction === this.runner.identity.card.faction)
        this.flags.firstFactionTrash ??= group
      if (who === 'runner' && p.owner === 'corp' && prior === 'installed')
        this.flags.firstInstalledCorpTrash ??= group
      m.damage = +(damage && direct.has(p))
      m.fromHand = +(prior === 'hand')
      m.fromDeck = +(prior === 'deck')
      m.lastUsed = before.marks.used
      m.byCorp = +(who === 'corp')
      m.byGame = +(who === 'game')
      m.fromInstalled = +(prior === 'installed')
      m.wasRezzed = +before.rezzed
      m.accessTrash = +(this.reveal === p)
      if (m.fromHand || m.fromDeck) m.trashedFromHandOrDeck = 1
      if (who === 'runner') {
        if (p.owner === 'runner' && m.fromInstalled) this.flags.trashedOwn = 1
        if (p.owner === 'corp') {
          this.flags.runnerTrash = (this.flags.runnerTrash || 0) + 1
          m.runnerTrash = this.flags.runnerTrash
        }
      }
      if (faceup && direct.has(p)) p.faceup = true
      if (!before.marks.resolving) this.log('Trashed ' + (p.faceup ? title(p) : 'a facedown card'))
      const extra = d.when?.selfTrash?.(this, p) === false ? undefined : d.trash
      receipts.push({ event: 'trash', target: p, extra })
      // CR 9.1.8g: a rezzed card that sees its own removal also
      // sees any other qualifying cards removed by this instruction.
      if (active.includes(p) && d.on?.trash && d.when?.trash?.(this, before, p)) retained.push(before)
    }
    if (damage) receipts.push({ event: 'damage' })
    this.check()
    yield* this.triggers('trash', undefined, undefined, receipts, retained)
  }
  *drawTogether(): Flow {
    const players = [this.active, other(this.active)]
    for (const s of players) {
      this.flags['draw:' + s] = (this.flags['draw:' + s] || 0) + 1
      this.flags.drawing = 1
      yield* this.emit('beforeDraw', this[s].identity)
    }
    if (!this.corp.deck.length) this.exhausted(1)
    const drawn: Occurrence[] = []
    for (const s of players) {
      const q = this[s].deck[0]
      if (!q) continue
      this.move(q, 'hand')
      this.log(s + ' draws 1 card')
      drawn.push({ event: 'draw', target: this[s].identity })
    }
    yield* this.triggers('draw', undefined, undefined, drawn)
  }
  private exhausted(n: number): never {
    this.failedDraw = n
    this.finish('runner', 'R&D exhausted')
  }
  *draw(side: Side, n: number): Flow {
    const pl = this[side]
    if (n > 0 && this.serial > 0) {
      this.flags['draw:' + side] = (this.flags['draw:' + side] || 0) + 1
      this.flags.drawing = n
      yield* this.emit('beforeDraw', pl.identity)
    }
    if (side === 'corp' && pl.deck.length < n) this.exhausted(n)
    const taken = Math.min(n, pl.deck.length)
    for (let i = 0; i < taken; ++i) this.move(pl.deck[0], 'hand')
    if (taken) {
      this.log(side + ' draws ' + taken + (taken === 1 ? ' card' : ' cards'))
      if (this.serial > 0) yield* this.emit('draw', pl.identity)
    }
  }
  // CR 9.2.9. Pending conditional interrupts may resolve once. Paid
  // interrupts remain available if priority returns after the other side acts.
  private *preventDamage(key: string): Flow {
    const eligible = (p: Piece) => def(p).on?.beforeDamage && def(p).when?.beforeDamage?.(this, p) !== false
    const pending = new Map(
      this.activeCards()
        .filter(eligible)
        .map((p) => [p, p.marks]),
    )
    if (!pending.size) return
    let side = this.active
    let passes = 0
    while (passes < 2 && this.flags[key] > 0) {
      const asked = new Set<Piece>()
      while (this.flags[key] > 0) {
        const sources = this.activeCards(side).filter(
          (p) => !asked.has(p) && eligible(p) && (def(p).paidPrevention || pending.get(p) === p.marks),
        )
        if (!sources.length) break
        const p =
          sources.length === 1
            ? sources[0]
            : (yield* this.pick(side, 'Which damage prevention first?', sources))!
        asked.add(p)
        const before = this.flags[key]
        yield* this.controlled(side, () => def(p).on!.beforeDamage(this, p))
        if (before !== this.flags[key]) {
          pending.delete(p)
          passes = 0
          this.check()
        }
      }
      passes++
      side = other(side)
    }
  }
  // Access can expose a facedown card to the Runner. The Corp cannot
  // see an unrevealed R&D access, even though it owns the card.
  private sourceAudience(p: Piece): Side | 'omni' | undefined {
    if (this.reveal === p)
      return p.zone === 'deck' && !p.card.text.includes('must reveal it') ? 'runner' : undefined
    if (p.zone === 'deck') return 'omni'
    return isVisible(other(p.owner), p) ? undefined : p.owner
  }
  *damage(n: number, type: 'net' | 'meat' | 'core' = 'net', source?: Piece, cost = false): Flow<Piece[]> {
    const lost: Piece[] = []
    this.flags.damageBatch = (this.flags.damageBatch || 0) + 1
    if (n <= 0) return lost
    const audience = source && this.sourceAudience(source)
    const attribution = source && !audience ? ' · ' + title(source) : ''
    const key = 'damage:' + type
    const previous = this.flags[key] || 0
    this.flags[key] = n
    if (!cost) yield* this.preventDamage(key)
    n = this.flags[key]
    this.flags[key] = previous
    this.log('Runner suffers ' + n + ' ' + type + ' damage' + attribution)
    const grip = this.runner.hand.length
    if (n > grip) {
      this.flatline = { kind: 'damage', source: source?.id, amount: n, type, grip, tags: this.runner.tags }
      this.privateSource = audience
      this.finish('corp', 'Flatline')
    }
    if (type === 'core') this.runner.core += n
    // Sample without replacement before any card moves or ability resolves.
    const hand = this.runner.hand.slice()
    while (lost.length < n) lost.push(hand.splice(this.random(hand.length), 1)[0])
    if (n) {
      const actor = cost ? 'runner' : this.effectSide ?? this.active
      this.flags.coreDamage = +(type === 'core')
      this.flags.damageByCorp = +(actor === 'corp')
      yield* this.trashBatch(lost, actor, false, true)
    }
    return lost
  }
  *tag(n: number, asCost = false, source?: Piece): Flow {
    const attribution = source && !this.sourceAudience(source) ? ' · ' + title(source) : ''
    this.flags.incomingTags = n
    if (!asCost) yield* this.emit('beforeTag')
    n = this.flags.incomingTags
    if (n <= 0) return
    this.flags.beforeTags = this.runner.tags + this.mod('additionalTags')
    this.runner.tags += n
    this.mission?.begin()
    this.mission?.tagged(n)
    this.log('Runner takes ' + n + ' tag' + (n > 1 ? 's' : '') + attribution)
    this.flags.tagged = (this.flags.tagged || 0) + 1
    yield* this.emit('tag', source)
    this.mission?.resolve(this)
  }
  *removeTags(n: number, source?: Piece, purpose?: string): Flow {
    n = Math.min(n, this.runner.tags)
    if (n <= 0) return
    const corp = (this.effectSide ?? source?.owner) === 'corp'
    this.flags.corpRemovedTag = +corp
    this.runner.tags -= n
    const actor = corp ? 'Corp' : 'Runner'
    const via = source && !this.sourceAudience(source) ? ' uses ' + title(source) + ' ·' : ''
    this.log(actor + via + ' removes ' + n + ' tag' + (n > 1 ? 's' : '') + (purpose ? ' ' + purpose : ''))
    this.flags.removedTags = (this.flags.removedTags || 0) + 1
    yield* this.emit('removeTag')
  }
  *badPublicity(n: number): Flow {
    this.corp.badPub = Math.max(0, this.corp.badPub + n)
    if (n > 0) yield* this.emit('badPub')
  }
  private installFee(p: Piece, discount = 0, server?: string) {
    const tax =
      p.owner === 'runner'
        ? p.card.cost ?? 0
        : p.card.type === 'ice'
        ? this.servers.find((s) => s.id === server)?.ice.length ?? 0
        : 0
    const perProgram = def(p).discountPerProgram
    if (perProgram) for (const q of this.rig) discount += perProgram(q)
    return Math.max(
      0,
      tax + this.mod('installCost', p) + (p.owner === 'runner' ? def(p).cost?.(this, p) ?? 0 : 0) - discount,
    )
  }
  destinations(p: Piece) {
    const local = ['asset', 'agenda'].includes(p.card.type)
    const limit = this.mod('remoteLimit') || Infinity
    return [
      ...this.servers.filter((s) => !local || !central(s.id)),
      ...(this.servers.length - 3 < limit ? [{ id: 'new', label: 'New remote' }] : []),
    ].filter((t) => def(p).location?.(t.id) ?? true)
  }
  private installHosts(p: Piece) {
    if (p.host && p.zone !== 'hosted') return []
    return this.rig.filter((h) => h !== p && (def(h).hostDiscount?.(this, h, p) ?? 0) > 0)
  }
  private affordableInstall(p: Piece, discount: number, removed?: Piece[]) {
    const money = this.money(p.owner, 'install', p)
    if (money < this.installFee(p, discount)) return false
    if (p.card.type !== 'program' || discount === Infinity) return true
    const available = this.maxMemory() - (p.card.memory ?? 0) - (p.host?.card.memory ?? 0)
    if (available < 0) return false
    if (!removed && this.memory() <= available) return true

    // Trashed programs do not contribute stored credits (Cezve) or
    // install discounts (Principia). Find the most funding we can retain
    // within the remaining memory, without changing the live rig.
    let needed =
      (p.card.cost ?? 0) + this.mod('installCost', p) + (def(p).cost?.(this, p) ?? 0) - money - discount
    const sources = this.sources('runner', 'install', p)
    const best = new Array<number>(available + 1).fill(0)
    for (const q of this.rig) {
      if (q.card.type !== 'program') continue
      const hosted = sources.includes(q) ? q.counters.credit : 0
      needed += hosted
      const value = hosted + (def(p).discountPerProgram?.(q) ?? 0)
      if (!value || removed?.includes(q) || (q.host && removed?.includes(q.host))) continue
      const size = q.card.memory ?? 0
      for (let n = available; n >= size; n--) best[n] = Math.max(best[n], best[n - size] + value)
    }
    return best[available] >= needed
  }
  private conflicts(p: Piece, server?: string): Piece[] {
    if (p.owner === 'runner')
      return this.rig.filter(
        (old) =>
          old !== p && ((p.card.unique && p.id === old.id) || (sub(p, 'console') && sub(old, 'console'))),
      )
    if (p.card.type === 'ice') return []
    return (
      this.servers
        .find((s) => s.id === server)
        ?.root.filter(
          (old) =>
            (old.card.type !== 'upgrade' && p.card.type !== 'upgrade') ||
            (sub(old, 'region') && sub(p, 'region')),
        ) ?? []
    )
  }
  private quoteInstall(a: Option, p: Piece, discount: number, server?: string, split = false) {
    if (p.owner === 'corp' && server) {
      const fee = this.installFee(p, discount, server)
      this.quoteServerInstall(a, p, server, fee, split)
      if (!split) a.installCost = fee
      return
    }
    const conflicts = this.conflicts(p, server)
    if (conflicts.length) a.replaces = conflicts.map(title)
    if (discount === Infinity) {
      a.installCost = 0
      return
    }
    // Wait for the destination or host if it changes the price.
    if (p.owner === 'corp' && p.card.type === 'ice') return
    const fee = this.installFee(p, discount, server)
    if (p.owner === 'runner') {
      if (fee && this.installHosts(p).length) return
      if (def(p).discountPerProgram && this.memory() + (p.card.memory ?? 0) > this.maxMemory()) return
    }
    a.installCost = fee
  }
  private quoteServerInstall(a: Option, p: Piece, server: string, fee: number, split = false) {
    const zone = p.card.type === 'ice' ? 'ice' : 'root'
    if (!this.servers.find((s) => s.id === server)?.[zone].length) return
    const minimum =
      zone === 'ice' && fee > this.corp.credits ? Math.max(0, fee - this.money('corp', 'install', p)) : 0
    a.serverInstall = { server, zone, minimum }
    if (!split) a.serverInstall.cost = fee
    const conflicts = this.conflicts(p, server)
    if (conflicts.length) {
      a.replaces = conflicts.map(title)
      a.serverInstall.required = conflicts.map((q) => q.uid)
    }
  }
  private planServerInstall(a: Option, uids: string[]) {
    const quote = a.serverInstall
    const incoming = a.card ?? this.current.focus?.uid
    const site = this.servers.find((s) => s.id === quote?.server)
    if (
      this.current.side !== 'corp' ||
      !quote ||
      !incoming ||
      !site ||
      !Array.isArray(uids) ||
      uids.length > site[quote.zone].length
    )
      throw new InvalidInstall('Invalid install plan')
    if (uids.length < quote.minimum)
      throw new InvalidInstall('Trash at least ' + quote.minimum + ' ice to afford this install')
    const available = new Map(site[quote.zone].map((p) => [p.uid, p]))
    const replacing: Piece[] = []
    // The manual flow starts with mandatory replacements in root order.
    // Keep the same trash order regardless of where they occur in the plan.
    const required = quote.required ?? []
    for (const uid of required) {
      if (!uids.includes(uid)) throw new InvalidInstall('Include every card this install replaces')
      replacing.push(available.get(uid)!)
    }
    for (const uid of uids) {
      const p = available.get(uid)
      if (!p) throw new InvalidInstall('Choose distinct cards from the same server and zone')
      available.delete(uid)
      if (!required.includes(uid)) replacing.push(p)
    }
    return { incoming, site, replacing }
  }
  *installDestination(
    p: Piece,
    msg: string,
    sites: { id: string; label: string }[],
    discount = 0,
    split = false,
  ): Flow<string> {
    const options = sites.map((site) => {
      const a = action('choice', site.label, undefined, undefined, site.id)
      this.quoteInstall(a, p, discount, site.id, split)
      return a
    })
    return sites[yield { side: p.owner, phase: 'choice', prompt: msg, focus: p, options }].id
  }
  canInstall(p: Piece, discount = 0) {
    if (['event', 'operation', 'identity'].includes(p.card.type)) return false
    if (def(p).hostIce && !this.servers.some((s) => s.ice.some((t) => !t.rezzed || !def(t).noHost)))
      return false
    if ((p.card.memory ?? 0) > this.maxMemory()) return false
    if (p.owner === 'corp' && !this.destinations(p).length) return false
    const hosted =
      p.owner === 'runner'
        ? Math.max(0, ...this.installHosts(p).map((h) => def(h).hostDiscount!(this, h, p)))
        : 0
    return this.affordableInstall(p, discount + hosted) && (def(p).canPlay?.(this, p) ?? true)
  }
  *installAndRez(p: Piece, totalDiscount: number): Flow {
    const free = totalDiscount === Infinity
    yield* this.install(p, undefined, totalDiscount, undefined, !free)
    if (p.zone !== 'installed') return
    const additional = !free && !!this.abilitiesOf(p).additionalRezCost
    if (!additional || (yield* this.yes('corp', 'Pay the additional rez cost?', p)))
      yield* this.rez(p, free ? Infinity : p.marks.rezAllowance)
    if (p.zone === 'installed' && !p.rezzed) this.revealCards('corp', [p])
  }
  *install(p: Piece, server?: string, discount = 0, position?: number, split = false): Flow {
    if (!this.canInstall(p, discount)) return
    const side = p.owner,
      d = def(p)
    let conflicts: Piece[] | undefined
    if (side === 'corp') {
      if (!server) {
        server = yield* this.installDestination(
          p,
          'Where should ' + title(p) + ' be installed?',
          this.destinations(p),
          discount,
          split,
        )
      }
      if (!this.destinations(p).some((s) => s.id === server)) return
      if (p.zone === 'hand') this.flags.installedHQ = 1
      let s = this.servers.find((s) => s.id === server)
      if (!s) {
        const num = ++this.remote
        s = { id: 'remote' + num, label: 'Server ' + num, ice: [], root: [] }
        this.servers.push(s)
      }
      const ice = p.card.type === 'ice'
      const list = ice ? s.ice : s.root
      const alreadyInstalling = this.installing.has(s)
      this.installing.add(s)
      // Consume only this installation's selection, before trashing, funding
      // or nested triggers can suspend the program or install other cards.
      const plan = this.installPlan?.incoming === p.uid && this.installPlan.site === s ? this.installPlan : undefined
      if (plan) this.installPlan = undefined
      const replacing = plan?.replacing ?? this.conflicts(p, s.id)
      // Choose all like cards before trashing any. Mandatory conflicts
      // and voluntarily cleared cards are one instruction (CR 8.5.16c).
      while (!plan && list.length > replacing.length) {
        const required =
          ice && this.installFee(p, discount, s.id) - replacing.length > this.money('corp', 'install', p)
        const discard = yield* this.pick(
          side,
          required ? 'Trash ice to afford this install' : 'Trash an existing card before installing?',
          list.filter((t) => !replacing.includes(t)),
          !required,
          p,
        )
        if (!discard) break
        replacing.push(discard)
      }
      if (replacing.length) {
        if (position !== undefined)
          position = list.slice(0, position).filter((t) => !replacing.includes(t)).length
        this.flags.installTrash = (this.flags.installTrash ?? 0) + 1
        yield* this.trashMany(replacing, 'corp')
        this.flags.installTrash--
      }
      if (!this.servers.includes(s)) this.servers.push(s)
      p.marks.fullCost = this.installFee(p, 0, s.id)
      if (split) {
        // CR 1.16.2f and 8.5.16d. The two payments can use different funds.
        const total = discount
        const hosted = this.money(side, 'install', p) - this.corp.credits
        const first = Math.min(
          total,
          p.marks.fullCost,
          Math.max(p.marks.fullCost - hosted, total - (p.card.cost ?? 0), 0),
        )
        discount = first
        if (this.manualFunding.corp) {
          const available = this.money(side, 'install', p)
          const choices = [
            first,
            ...Array.from({ length: total + 1 }, (_, i) => i).filter(
              (i) => i !== first && this.installFee(p, i, s!.id) <= available,
            ),
          ]
          discount =
            choices[
              yield* this.choose(
                side,
                'Divide the install and rez discount',
                choices.map((i) => ({ value: i, label: i + ' off install · ' + (total - i) + ' off rez' })),
                p,
              )
            ]
        }
        p.marks.rezAllowance = total - discount
      }
      yield* this.fund(side, this.installFee(p, discount, s.id), 'install', p)
      if (hqVisible(this, p)) this.log('Corp installs ' + title(p) + ' from HQ')
      this.detach(p)
      p.server = s.id
      p.marks.notHQ = +(p.zone !== 'hand')
      p.zone = 'installed'
      p.faceup = !!d.faceup
      p.rezzed = false
      p.uid = this.uid()
      list.splice(position ?? list.length, 0, p)
      if (!alreadyInstalling) this.installing.delete(s)
      // CR 6.2.4-6. An empty current position still exists. A default
      // (outermost) install is outside even that empty position.
      if (ice && position !== undefined && this.run?.server === s.id && position < this.run.position)
        this.run.position++
      this.log('Corp installs ' + (ice ? 'ice protecting ' : 'a card in ') + s.label)
    } else {
      // CR 8.5.16a. Cost-paid reactions can do damage during a run.
      // The incoming card is out of the grip, but not yet active.
      if (p.zone === 'hosted') p.host = undefined
      this.detach(p)
      p.zone = 'installing'
      p.faceup = true
      this.runner.other.push(p)
      const hosts = this.installHosts(p).filter((h) =>
        this.affordableInstall(p, discount + def(h).hostDiscount!(this, h, p)),
      )
      if (hosts.length) {
        const h = yield* this.pick(
          side,
          'Install on a host for a discount?',
          hosts,
          this.affordableInstall(p, discount),
          p,
        )
        if (h) {
          p.host = h
          discount += def(h).hostDiscount!(this, h, p)
        }
      }
      if (d.hostIce)
        p.host = yield* this.pick(
          side,
          'Choose ice to host ' + title(p),
          this.servers.flatMap((s) => s.ice.filter((t) => !t.rezzed || !def(t).noHost)),
          false,
          p,
        )
      // CR 8.5.6c / 8.5.16c. Full stops allow voluntary program trashing
      // even when there is enough memory. Fast play assumes none.
      const replacing: Piece[] = []
      let freed = 0
      while (p.card.type === 'program') {
        const required = this.memory() - freed + (p.card.memory ?? 0) > this.maxMemory()
        if (!required && !this.manualWindows.runner) break
        const msg = required ? 'Free memory · Trash a program' : 'Trash a program before installing?'
        const old = yield* this.pick(
          side,
          msg,
          this.rig.filter(
            (r) =>
              r.card.type === 'program' &&
              r !== p.host &&
              !replacing.includes(r) &&
              this.affordableInstall(p, discount, [...replacing, r]),
          ),
          !required,
          p,
        )
        if (!old) break
        replacing.push(old)
        freed += old.card.memory ?? 0
      }
      if (replacing.length) yield* this.trashMany(replacing, 'runner')
      const fee = this.installFee(p, discount)
      yield* this.fund(side, fee, 'install', p)
      conflicts = this.conflicts(p)
      p.marks.installFee = fee
      this.detach(p)
      p.zone = 'installed'
      p.faceup = true
      this.rig.push(p)
      if (d.recurring) p.counters.credit = d.recurring
      this.log('Runner installs ' + title(p))
    }
    yield* this.finishInstall(p, conflicts)
  }
  // CR 8.8.4b. Replace a card in place. There is no install cost or
  // optional trash, but the incoming card still meets install triggers.
  *swapCorpCard(old: Piece, next: Piece): Flow {
    const site = this.servers.find((s) => s.id === old.server)
    const origin = next.zone
    if (!site || (origin !== 'hand' && origin !== 'discard')) return
    const row = old.card.type === 'ice' ? site.ice : site.root
    const index = row.indexOf(old)
    if (index < 0) return
    const hosted = this.hosted(old)
    const r = this.run
    const position = r?.position
    if (hqVisible(this, next)) this.log('Corp installs ' + title(next) + ' from HQ')
    this.move(old, origin)
    this.detach(next)
    next.uid = this.uid()
    next.zone = 'installed'
    next.server = site.id
    next.marks = bag()
    next.marks.notHQ = +(origin !== 'hand')
    next.faceup = !!def(next).faceup
    next.rezzed = false
    if (origin === 'hand') this.flags.installedHQ = 1
    row.splice(index, 0, next)
    if (r) {
      // Detaching an inner piece of ice usually removes a position. A swap
      // preserves it, and can replace the ice currently being approached.
      r.position = position!
      if (r.ice === old && r.phase === 'approach-ice') r.ice = next
      if (
        r.server === site.id &&
        old.card.type === 'ice' &&
        index === r.position - 1 &&
        (r.phase === 'encounter-ice' || r.replacementIce === old)
      )
        r.replacementIce = next
    }
    this.log('Corp swaps a card in ' + site.label)
    yield* this.finishInstall(next, hosted)
  }
  private *finishInstall(p: Piece, conflicts?: Piece[]): Flow {
    if (p.server && p.card.type !== 'ice') {
      const key = 'rootInstall:' + p.server
      this.flags[key] = (this.flags[key] || 0) + 1
    }
    if (sub(p, 'companion')) this.flags.companion = (this.flags.companion || 0) + 1
    p.installed = this.serial
    this.flags['install:' + p.card.type] = (this.flags['install:' + p.card.type] || 0) + 1
    // CR 7.4.6a: decide before install reactions. This exclusion lasts
    // only for this breach, and the choice must not expose the new card.
    if (p.owner === 'corp' && p.card.type !== 'ice' && this.run?.flags['breaching:' + p.server]) {
      const name = isVisible('runner', p) ? title(p) : 'the newly installed root card'
      if (!(yield* this.yes('runner', 'Include ' + name + ' in this breach?')))
        this.run.flags['excluded:' + p.uid] = this.flags['breach:' + p.server]
    }
    yield* this.triggers('install', p, this.abilitiesOf(p).install, undefined, undefined, conflicts)
  }
  private rezFee(p: Piece) {
    return Math.max(0, (p.card.cost ?? 0) + (this.abilitiesOf(p).cost?.(this, p) ?? 0) + this.mod('rezCost', p))
  }
  private canRez(p: Piece, discount = 0) {
    if (p.marks.noScoreRez === this.serial) return false
    return (
      p.zone === 'installed' &&
      !p.rezzed &&
      p.card.type !== 'agenda' &&
      (this.abilitiesOf(p).canRez?.(this, p, discount) ?? true) &&
      this.money('corp', 'rez', p) >= this.rezFee(p) - discount - (this.abilitiesOf(p).rezDiscount?.(this, p) ?? 0)
    )
  }
  *rezFreeGroup(group: Piece[]): Flow {
    const outcomes: Occurrence[] = []
    for (const t of group) yield* this.rez(t, Infinity, outcomes)
    if (outcomes.length) yield* this.triggers('rez', undefined, undefined, outcomes)
  }
  *rez(p: Piece, discount = 0, batch?: Occurrence[]): Flow {
    if (!this.canRez(p, discount)) return
    const d = this.abilitiesOf(p)
    let cost = Math.max(0, this.rezFee(p) - discount)
    if (d.payRez && discount !== Infinity) cost = yield* d.payRez(this, p, cost)
    if (cost < 0 || cost > this.money('corp', 'rez', p)) return
    // CR 8.1.2e. Choose the additional cost first. Its reactions see the
    // credits paid and the card still facedown.
    const extra = d.additionalRezCost && discount !== Infinity ? yield* d.additionalRezCost(this, p) : undefined
    yield* this.fund('corp', cost, 'rez', p)
    if (extra) {
      yield* this.controlled('corp', extra)
      if (p.zone !== 'installed' || p.rezzed) return
    }
    if (p.card.type === 'ice') this.flags.iceRezzed = (this.flags.iceRezzed || 0) + 1
    p.rezzed = true
    if (d.recurring) p.counters.credit = Math.max(d.recurring, p.counters.credit || 0)
    this.log('Corp rezzes ' + title(p) + ' for ' + cost + ' credits')
    this.disclosure++
    if (p.card.unique)
      yield* this.trashMany(
        this.installed('corp').filter((t) => t !== p && t.rezzed && t.id === p.id),
        'game',
      )
    if (batch) batch.push({ event: 'rez', target: p, extra: d.rez })
    else yield* this.triggers('rez', p, d.rez)
  }
  private *agenda(p: Piece, side: Side, ignoreCosts = false): Flow {
    const score = side === 'corp',
      event = score ? 'score' : 'steal'
    if (score) yield* this.emit('beforeScore', p)
    const counters = p.counters.advancement ?? 0
    const lastAdvance = p.marks.lastAdvance
    const excess = counters - this.advancement(p)
    const cost = ignoreCosts ? undefined : this.abilitiesOf(p)[score ? 'beforeScore' : 'beforeSteal']
    if (cost) yield* cost(this, p)
    // Paying an additional cost can trash the agenda or its discount.
    if (score && cost && (p.zone !== 'installed' || (p.counters.advancement ?? 0) < this.advancement(p)))
      return
    const source =
      p.zone === 'installed'
        ? p.server
        : p.zone === 'hand'
        ? 'hq'
        : p.zone === 'deck' || p.marks.setAsideRD
        ? 'rd'
        : p.zone === 'discard'
        ? 'archives'
        : undefined
    this.mission?.begin()
    if (score) this.mission?.scored(this.servers.find((s) => s.id === source))
    else if (this.reveal === p) this.mission?.collected(this.accessedRoot)
    const previous = this.pointTotal(this[side])
    yield* this.uninstall(p, 'scored', side)
    if (source) p.marks['from:' + source] = 1
    p.marks.excess = Math.max(0, excess)
    p.marks.lastAdvance = lastAdvance
    if (score && p.installed < this.serial) this.flags.scoredOlder = 1
    p.marks.advanced = counters
    this.flags[event] = (this.flags[event] ?? 0) + 1
    if (!score) this.flags.stolenPoints = (this.flags.stolenPoints || 0) + (p.card.points || 0)
    if (score) this.flags.scoredPoints = (this.flags.scoredPoints || 0) + (p.card.points ?? 0)
    if (!score && this.run) this.run.stolen++
    this.log((score ? 'Corp scores ' : 'Runner steals ') + title(p) + ' · ' + p.card.points + ' points')
    this.check({ side, id: p.id, from: source, previous })
    yield* this.triggers(event, p, def(p)[event])
    this.mission?.resolve(this)
  }
  canScore(p: Piece): boolean {
    return (
      p.zone === 'installed' &&
      !this.flags.noScore &&
      p.marks.noScore !== this.serial &&
      p.marks.noScoreRez !== this.serial &&
      p.card.type === 'agenda' &&
      (this.abilitiesOf(p).canScore?.(this, p) ?? true) &&
      (p.counters.advancement || 0) >= this.advancement(p)
    )
  }
  *score(p: Piece): Flow {
    if (this.canScore(p)) yield* this.agenda(p, 'corp')
  }
  playCost(p: Piece): number {
    return Math.max(0, (p.card.cost ?? 0) + (def(p).cost?.(this, p) ?? 0) + this.mod('playCost', p))
  }
  private extraClicks(p: Piece) {
    return Math.max(0, (sub(p, 'double') ? 1 : sub(p, 'triple') ? 2 : 0) + this.mod('playClicks', p))
  }
  canPlay(p: Piece) {
    return (
      ['operation', 'event'].includes(p.card.type) &&
      this.playCost(p) <= this.money(p.owner, 'play', p) &&
      this[p.owner].clicks >= this.extraClicks(p) &&
      (def(p).canPlay?.(this, p) ?? true)
    )
  }
  *play(p: Piece, removeAfter = false): Flow {
    if (!this.canPlay(p)) return
    this[p.owner].clicks -= this.extraClicks(p)
    yield* this.operation(p, this.playCost(p), removeAfter)
  }
  private *operation(p: Piece, cost: number, removeAfter = false): Flow {
    const replay = p.zone !== 'hand'
    const d = def(p)
    let x = 0
    if (d.variableCost) {
      const adjustment = (d.cost?.(this, p) ?? 0) + this.mod('playCost', p)
      x = yield* d.variableCost(this, p, adjustment)
      cost = Math.max(0, x + adjustment)
    }
    // CR 8.6.7a–c. The incoming card has left the hand but is still
    // inactive when resolving reactions to the entire play cost.
    this.move(p, 'other')
    yield* this.fund(p.owner, cost, 'play', p, !!d.payExtra)
    if (d.variableCost) p.marks.x = x
    if (d.payExtra) yield* d.payExtra(this, p)
    if (this.playPayment) yield* this.triggers('payment', undefined, undefined, [])
    p.marks.resolving = 1
    if (d.blanksIdentities) this.flags.blank = 1
    if (replay) p.marks.replay = 1
    if (sub(p, 'mandate')) this.flags.mandates = 1 + (this.flags.mandates || 0)
    this.log(p.owner + ' plays ' + title(p))
    if (sub(p, 'double')) this.flags.double = 1
    this.flags['played:' + p.card.type] = (this.flags['played:' + p.card.type] || 0) + 1
    yield* this.emit('played', p)
    yield* (def(p).play ?? noop)(this, p)
    if (p.marks.untilEndOfTurn) this.delayed.push({ ...p })
    if (p.zone === 'other' && p.marks.resolving && !sub(p, 'lockdown')) {
      if (removeAfter) this.move(p, 'other')
      else yield* this.trashMany([p], 'game')
    }
    yield* this.emit('play', p)
    if (sub(p, 'terminal') && p.owner === this.active && this.flags.actionPhase !== 0) {
      this.flags.terminal = 1
      this[p.owner].clicks = 0
    }
  }
  private basics(side: Side): Option[] {
    const g = this,
      pl = g[side]
    if (pl.clicks <= 0) {
      const end = action('end-turn', 'End turn')
      const size = g.handSize(side)
      // Do not precommit cards across effects that resolve before the hand
      // limit is checked. Those turns offer the picker in the discard phase.
      if (!g.flags.skipDiscard && size >= 0 && pl.hand.length > size &&
          !this.activeCards().some(p => def(p).on?.actionEnd) &&
          !this.delayed.some(p => def(p).on?.actionEnd))
        end.discardCount = pl.hand.length - size
      return [end]
    }
    const options: Option[] = []
    const add = (o: Option, cost = 1) => {
      if (cost > pl.clicks) return
      if (cost !== 1) o.clickCost = cost
      options.push({
        ...o,
        exec: function* () {
          pl.clicks -= cost
          yield* o.exec!()
        },
      })
    }
    add(
      action('credit', 'Gain 1 credit', undefined, function* () {
        g.gain(side, 1)
        g.log(side + ' gains 1 credit')
        yield* g.emit('basicCredit', pl.identity)
      }),
    )
    if (pl.deck.length)
      add(
        action(
          'draw',
          'Draw ' + (1 + g.mod('basicDraw', pl.identity, side)) + ' card',
          undefined,
          function* () {
            const bonus = g.mod('basicDraw', pl.identity, side)
            g.flags.basicDraw = (g.flags.basicDraw || 0) + 1
            yield* g.draw(side, 1 + bonus)
          },
        ),
      )
    for (const p of [
      ...pl.hand,
      ...pl.other.filter((t) => t.host && def(t.host).mod?.hostedAsHand?.(g, t.host, t)),
    ]) {
      const d = def(p)
      options.push(...(d.handAbilities?.(g, p, side, 'action') ?? []))
      if (['operation', 'event'].includes(p.card.type)) {
        const cost = g.playCost(p)
        if (g.canPlay(p))
          add(
            action('play', 'Play ' + title(p) + ' · ' + (d.variableCost ? 'X' : cost) + ' cr', p, () =>
              g.operation(p, cost),
            ),
            1 + g.extraClicks(p),
          )
      } else if (g.canInstall(p)) {
        if (side === 'runner') {
          const a = action('play', 'Install ' + title(p) + ' · ' + g.installFee(p) + ' cr', p, () => g.install(p))
          const conflicts = g.conflicts(p)
          if (conflicts.length) a.replaces = conflicts.map(title)
          add(a)
        } else
          for (const s of g.destinations(p)) {
            const fee = g.installFee(p, 0, s.id)
            const a = action(
              'play',
              'Install ' + title(p) + ' → ' + s.label + ' · ' + fee + ' cr',
              p,
              () => g.install(p, s.id),
              s.id,
            )
            g.quoteServerInstall(a, p, s.id, fee)
            add(a)
          }
      }
    }
    for (const p of pl.discard) options.push(...(def(p).discardAbilities?.(g, p) ?? []))
    if (side === 'runner') {
      for (const s of g.servers) {
        const fee = g.runFee(s.id),
          clicks = g.runClicks(s.id)
        if (fee <= g.money('runner') && clicks < pl.clicks) {
          const cost = (fee ? ' · ' + fee + ' cr' : '') + (clicks ? ' · ' + (1 + clicks) + ' clicks' : '')
          add(action('run', 'Run ' + s.label + cost, undefined, () => g.makeRun(s.id), s.id))
        }
      }
      if (pl.tags > 0 && pl.credits >= 2)
        add(
          action('remove-tag', 'Remove a tag · 2 cr', undefined, function* () {
            yield* g.fund(side, 2)
            yield* g.removeTags(1, undefined, '· 1 click and 2 credits')
          }),
        )
    } else {
      for (const p of g.installed(side))
        if (g.money(side, 'advance', p) >= 1)
          if (p.card.type === 'agenda' || def(p).advanceable)
            add(
              action('advance', 'Advance ' + title(p) + ' · 1 cr', p, function* () {
                yield* g.fund(side, 1, 'advance', p)
                p.marks.lastAdvance = g.serial
                p.counters.advancement = (p.counters.advancement || 0) + 1
                g.log('Corp advances ' + (p.rezzed ? title(p) : g.hiddenName(p)))
                yield* g.emit('advance', p)
              }),
            )
      if (g.runner.tags > 0 && pl.credits >= 2)
        for (const p of g.rig.filter((t) => t.card.type === 'resource'))
          if (pl.hand.length >= g.mod('trashResource', p))
            add(
              action('trash-resource', 'Trash ' + title(p) + ' · 2 cr', p, function* () {
                yield* g.fund(side, 2)
                for (let i = g.mod('trashResource', p); i > 0; i--)
                  yield* g.trash((yield* g.pick(side, 'Trash from HQ', pl.hand, false, p))!)
                yield* g.trash(p)
              }),
            )
      add(
        action('purge', 'Purge virus counters · 3 clicks', undefined, function* () {
          for (const p of [...g.installed('corp'), ...g.rig]) delete p.counters.virus
          g.log('Corp purges virus counters')
          yield* g.emit('purge')
        }),
        3,
      )
    }
    return options
  }
  private paid(side: Side, phase: string, allowRez: boolean, allowScore: boolean): Option[] {
    const all: Option[] = []
    if (side === 'corp')
      for (const p of this.installed('corp')) {
        const ice = p.card.type === 'ice'
        if (
          allowRez &&
          (!ice ||
            (p.id === 'rime' && this.run?.server === p.server) ||
            (phase === 'approach-ice' && this.run?.ice === p)) &&
          this.canRez(p)
        )
          all.push(action('rez', 'Rez ' + title(p) + ' · ' + this.rezFee(p) + ' cr', p, () => this.rez(p)))
        if (allowScore && this.canScore(p))
          all.push(action('score', 'Score ' + title(p), p, () => this.agenda(p, 'corp')))
      }
    for (const p of this.activeCards()) {
      for (const a of def(p).abilities?.(this, p, side, phase) ?? [])
        all.push({ id: p.id, card: p.uid, ...a, [sourcePiece]: p })
    }
    if (side === 'runner') {
      const encounter = phase === 'encounter-ice'
      if (encounter)
        all.push(...breakers(this, (fee) => this.controlled('corp', () => this.fund('runner', fee))))
      rankPumps(this, all, encounter)
    }
    return all
  }
  private policy(side: Side, id: Stop) {
    return this.manualWindows[side] || this.holds[side] ? 'always' : this.policies[side][id] ?? 'smart'
  }
  private splitActionWindow(side: Side) {
    const opponent = other(side)
    const mode = this.policy(opponent, 'response')
    // Historical splits and resets are authoritative. Build a fresh opponent
    // menu only when a new decision can actually depend on today's policy.
    const inactive =
      !this.route?.restoring && mode === 'smart'
        ? responseKey(this, opponent, this.paid(opponent, 'response', false, false))
        : ''
    const reset = () => inactive !== this.responsePass
    if (this.route?.decide('reset/' + side, reset) ?? reset()) this.responsePass = ''
    const split = () =>
      this.policy(side, 'response') !== 'smart' ||
      mode === 'always' ||
      mode === 'able' ||
      (!!inactive && !this.responsePass)
    return this.route?.decide('split/' + side, split) ?? split()
  }
  private *window(phase: string, allowRez: boolean, allowScore = false): Flow {
    const r = this.run
    if (
      r?.ended ||
      r?.flags.redirected ||
      (phase === 'encounter-ice' && (r?.flags.bypass || !r?.ice?.rezzed))
    )
      return
    this.windowDepth++
    try {
      yield* this.priority(phase, allowRez, allowScore)
    } finally {
      this.windowDepth--
    }
    this.check()
  }
  private *priority(phase: string, allowRez: boolean, allowScore: boolean): Flow {
    const window = (phase === 'movement' && allowRez ? 'inward' : phase) as Stop
    let side = this.active,
      passes = 0
    while (passes < 2 && !this.run?.ended) {
      const r = this.run
      if (this.emptied.size || this.creditEvents.length) yield* this.settleCredits()
      // The original window completes after a change of position, but the
      // old ice can no longer be rezzed or broken (6.1.2d, 8.5.10).
      const displaced =
        r &&
        (r.flags.redirected ||
          (phase === 'encounter-ice' && (r.flags.bypass || !r.ice?.rezzed)) ||
          (phase === 'approach-ice' && r.ice?.zone !== 'installed'))
      if (displaced) r.phase = 'movement'
      if (r && !displaced && phase === 'encounter-ice') {
        refreshSubs(this)
        // CR 6.5.7. This also covers entering the window with no
        // subroutines or losing the last unbroken one to Hush.
        if (!r.boosts.fullyBroken && r.subs.every((s) => s.broken)) {
          r.boosts.fullyBroken = 1
          const source = r.subs[0]?.by
          yield* this.emit('fullBreak', r.subs.every((s) => s.by === source) ? source : undefined)
          continue
        }
      }
      const options = this.paid(side, displaced ? 'movement' : phase, allowRez, allowScore)
      const mode = this.policy(side, window)
      const allPumps = mode === 'always' || mode === 'able'
      if (
        side === 'runner' &&
        (displaced || phase !== 'encounter-ice') &&
        (allPumps || (r && this.rig.some((p) => def(p).mod?.retainBoost)))
      )
        options.push(...outsidePumps(this, allPumps))
      const pause = () => shouldPause(this, side, mode, window, options, !!displaced)
      if (this.route?.decide(side + '/' + window, pause) ?? pause()) {
        this.holds[side] = false
        options.push(
          action(
            'continue',
            displaced
              ? 'Pass priority'
              : side === 'runner' && phase === 'encounter-ice'
              ? r?.subs.some((s) => !s.broken && !s.fired)
                ? 'Resolve remaining subroutines'
                : 'Continue past ice'
              : side === 'corp' && phase === 'approach-ice' && !r?.ice?.rezzed
              ? 'Leave unrezzed'
              : 'Pass priority',
          ),
        )
        const o = options[yield { side, phase, options, window }]
        if (r && o.kind === 'continue') recordRunPass(this, displaced ? 'movement' : window, options)
        if (phase === 'response' && side !== this.active)
          this.responsePass = o.kind === 'continue' ? responseKey(this, side, options.slice(0, -1)) : ''
        if (o.exec) {
          const exec = this.selectedBreak ?? o.exec
          const quick = !!this.selectedBreak || o.dynamic === 'auto-pump-and-break'
          this.selectedBreak = undefined
          if (quick) this.declinedDuringBreak = new Set()
          try {
            yield* this.controlled(side, exec)
          } finally {
            if (quick) this.declinedDuringBreak = undefined
          }
          if (o.id && this.run && cards[o.id]?.type === 'hardware') yield* this.emit('usedHardware')
          yield* this.resolveEndRun()
          this.check()
          passes = 0
          continue
        }
      }
      passes++
      side = other(side)
    }
  }
  private *opening(setup?: MissionSetup): Flow {
    for (const side of sides) {
      this.shuffle(side)
      if (!setup && side === 'runner' && this.seed === 'lesson1')
        for (const id of ['unity', 'cleaver', 'sure_gamble']) {
          const d = this.runner.deck,
            p = d.find((c) => c.id === id)
          if (p) {
            remove(d, p)
            d.unshift(p)
          }
        }
      if (setup) this.remote = Math.max(this.remote, prepare(this, side, setup))
      yield* this.draw(side, 5)
    }
    for (const side of sides) {
      const reset = yield {
        side,
        phase: 'mulligan',
        prompt: 'Keep these five cards or redraw once?',
        options: [action('keep', 'Keep hand'), action('mulligan', 'Mulligan')],
      }
      this.log(side + (reset ? ' takes a mulligan' : ' keeps their hand'))
      if (reset) {
        for (const p of [...this[side].hand]) this.move(p, 'deck')
        this.shuffle(side)
        yield* this.draw(side, 5)
      }
    }
    yield* this.emit('setup')
  }
  private *beginTurn(side: Side, pl: PlayerState): Flow {
    this.serial++
    if (side === 'corp') this.turn++
    const prev = this.flags
    this.flags = Object.assign(bag(), {
      lastSuccess: prev.success ?? 0,
      lastHQ: prev['success:hq'] ?? 0,
      lastSteal: prev.steal ?? 0,
      lastTrash: prev.runnerTrash ?? 0,
    })
    for (const site of this.servers) this.flags['lastSuccess:' + site.id] = prev['success:' + site.id] || 0
    this.delayed = []
    if (side === 'corp')
      for (const p of pl.other.slice()) if (sub(p, 'lockdown') && p.marks.resolving) this.move(p, 'discard')
    this.log('Turn ' + this.turn + ' · ' + side)
    pl.clicks = Math.max(
      0,
      (side === 'corp' ? 3 : 4) + this.mod('clicks', pl.identity, side) + (prev.nextClicks || 0),
    )
    this.flags.actionPhase = 0
    yield* this.window('start-window', true, side === 'corp')
    for (const p of this.activeCards(side)) {
      const refill = def(p).recurring
      if (refill) p.counters.credit = Math.max(refill, p.counters.credit || 0)
    }
    yield* this.emit('turnStart')
    if (side === 'corp') yield* this.draw(side, 1)
  }
  private *match(setup?: MissionSetup): Flow {
    if (this.objective) {
      this.remote = placePuzzle(this, this.objective.position)
      this.check()
    } else yield* this.opening(setup)
    for (;;) {
      const side = this.active,
        pl = this[side]
      if (!this.objective) yield* this.beginTurn(side, pl)
      this.flags.actionPhase = 1
      const key = (o: Option) =>
        o.dynamic === 'discard-action'
          ? 'ability:' + o.card
          : o.kind === 'play'
          ? o.id && cards[o.id].type === 'operation'
            ? 'operation'
            : 'install'
          : o.kind === 'ability'
          ? o.kind + o.card + o.label
          : o.kind
      for (;;) {
        if (this.emptied.size || this.creditEvents.length) yield* this.settleCredits()
        const explicit = this.splitActionWindow(side)
        if (explicit && !this.flags.mirror) yield* this.window('response', true, side === 'corp')
        // Only combine windows while the other seat has preauthorized a pass.
        // Taking a paid option retains priority and rechecks the other seat.
        const paid = this.paid(side, 'response', !explicit, !explicit && side === 'corp')
        const clicksOnly = pl.clicks
          ? this.paid(side, 'action', false, false).filter(
              (a) => !paid.some((b) => b.card === a.card && b.kind === a.kind && b.label === a.label),
            )
          : []
        const options = [...this.basics(side), ...clicksOnly].filter(
          (o) => !this.flags.mirror || !this.flags['action:' + key(o)],
        )
        if (!explicit && !this.flags.mirror) options.push(...paid)
        if (!options.length && this.flags.mirror) {
          this.flags.mirror = 0
          pl.clicks--
          this.gain(side, 1)
          continue
        }
        const choice = yield { side, phase: 'action', options, window: explicit ? undefined : 'response' }
        // A stop armed on the combined menu separates this still-open window.
        if (choice === -1) continue
        const o = options[choice]
        if (o.kind === 'end-turn') break
        const target = o.card
          ? [...this.activeCards(), ...this.installed('corp'), ...pl.hand].find((t) => t.uid === o.card)
          : undefined
        yield* this.controlled(side, o.exec!)
        if (!paid.includes(o)) {
          this.flags.acted = 1
          this.flags.mirror = 0
          const a = 'action:' + key(o)
          this.flags.actionRepeat = this.flags[a] = (this.flags[a] || 0) + 1
          this.flags.actions = (this.flags.actions || 0) + 1
          if (this.flags.actionRepeat === 1) this.flags.distinct = (this.flags.distinct || 0) + 1
          this.flags.expend = +(o.kind === 'expend')
          this.flags.resourceAction = +(o.kind === 'ability' && target?.card.type === 'resource')
          yield* this.emit('action', target)
        }
        this.check()
        yield* this.enforceMemory()
        // CR 5.4.3 skips every remaining action-phase window, including
        // the opportunity to score that normally follows the last click.
        if (this.flags.terminal) break
      }
      this.flags.actionPhase = 0
      yield* this.emit('actionEnd')
      const size = this.handSize(side)
      if (!this.flags.skipDiscard && size < 0 && side === 'runner') {
        this.flatline = { kind: 'handSize', limit: size }
        this.log('Runner’s maximum hand size is ' + size + ' at discard')
        this.finish('corp', 'Flatline')
      }
      const discards: Piece[] = []
      while (!this.flags.skipDiscard && pl.hand.length - discards.length > Math.max(0, size)) {
        const p = yield* this.pick(
          side,
          'Discard down to ' + size + ' cards',
          pl.hand.filter((t) => !discards.includes(t)),
          false, undefined, { discardCount: pl.hand.length - discards.length - Math.max(0, size) },
        )
        if (p) discards.push(p)
      }
      for (const p of discards) {
        this.move(p, 'discard')
        p.marks.discarded = this.serial
      }
      if (discards.length) yield* this.emit('discard')
      if (discards.length) this.log(side + ' discards ' + discards.length)
      yield* this.window('end-window', true)
      pl.clicks = 0
      yield* this.emit('turnEnd')
      for (const p of this.rig) if (p.marks.muted === this.serial) delete p.marks.muted
      this.check()
      this.mission?.check(this, side)
      if (this.objective) this.finish(other(side), 'Turn ended')
      this.active = other(side)
    }
  }
  subs(ice: Piece) {
    const base = this.iceSubs(ice)
    if (ice.marks.suppressHost) return base
    const r = this.run
    const before = r?.phase === 'encounter-ice' && r.ice === ice ? r.beforeSubs : undefined
    const extra = r?.gainedSubs?.[ice.uid]
    return before || extra ? [...(before ?? []), ...base, ...(extra ?? [])] : base
  }
  private iceSubs(ice: Piece): Subroutine[] {
    const subs = (!ice.rezzed ? def(ice).printedSubs : undefined) ?? def(ice).subs ?? []
    if (typeof subs === 'function') return subs(this, ice)
    const labels = ice.card.text
      .split('[subroutine]')
      .slice(1)
      .map((t) => t.split('\n')[0].trim())
    return subs.map((effect, i) => ({ label: labels[i] ?? 'Subroutine ' + (i + 1), effect }))
  }
  printedLeft(ice: Piece, source: Piece) {
    const key = 'printedLimit:' + ice.uid
    const limit = Math.min(
      def(ice).maxPrintedBreak?.(this, ice, source) ?? Infinity,
      this.run?.flags[key] ?? Infinity,
      this.run?.boosts[key] ?? Infinity,
    )
    return limit === Infinity
      ? limit
      : Math.max(0, limit - this.run!.subs.filter((s) => s.native && s.broken).length)
  }
  breakLimit(ice: Piece, source: Piece) {
    const left = this.printedLeft(ice, source)
    const max = def(ice).maxBreak?.(this, ice, source) ?? Infinity
    if (left === Infinity) return max
    return Math.min(max, left + this.run!.subs.filter((s) => !s.native && !s.broken && !s.fired).length)
  }
  *breakSubs(p: Piece, n: number, auto?: true | Run['subs']): Flow {
    if (this.run?.flags['noBreak' + p.uid] || (!sub(p, 'icebreaker') && this.mod('nonBreaker', p))) return
    const r = this.run!,
      ice = r.ice!
    const remaining = (Array.isArray(auto) ? auto : r.subs).filter((s) => !s.broken && !s.fired)
    n = Math.min(n, remaining.length, this.breakLimit(ice, p))
    if (!n || (p.owner === 'runner' && this.mod('preventBreak', ice))) return
    let count = 0
    while (count < n) {
      if (!this.printedLeft(ice, p)) {
        for (let j = remaining.length - 1; j >= 0; j--) if (remaining[j].native) remaining.splice(j, 1)
      }
      let i = 0
      if (!auto && (remaining.length > 1 || count > 0)) {
        const options: Option[] = remaining.map((s) => {
          const subIndex = r.subs.indexOf(s)
          return { kind: 'choice', label: '↳ ' + s.label, subIndex, [choiceValue]: 'sub/' + ice.uid + '/' + subIndex }
        })
        if (count) options.push({ kind: 'choice', label: 'Done', [choiceValue]: 'done' })
        i = yield { side: 'runner', phase: 'choice', prompt: 'Break a subroutine · ' + title(ice), focus: p, options }
        if (i === remaining.length) break
      }
      const s = remaining.splice(i, 1)[0]
      s.by = p
      s.broken = true
      count++
      r.flags.broken = (r.flags.broken || 0) + 1
    }
    this.log(title(p) + ' breaks ' + count + ' subroutine' + (count === 1 ? '' : 's'))
    const full = !r.boosts.fullyBroken && r.subs.every((s) => s.broken)
    if (full) r.boosts.fullyBroken = 1
    if (def(p).breaker?.onBreak) yield* def(p).breaker!.onBreak!(this, p, ice)
    if (full) {
      yield* this.triggers('break', p, undefined, [
        { event: 'break', target: p },
        { event: 'fullBreak', target: r.subs.every((s) => s.by === p) ? p : undefined },
      ])
    } else yield* this.emit('break', p)
  }
  *jackOut(): Flow {
    const r = this.run
    if (!r) return
    r.flags.stopJack = 0
    yield* this.emit('jackOut')
    if (!r.flags.stopJack) {
      this.log('Runner jacks out')
      r.ended = true
    }
  }
  endRun() {
    if (!this.run || this.run.flags.noEtr) return
    if (this.mod('interceptEndRun')) {
      this.run.flags.runnerEnd = +(this.effectSide === 'runner')
      this.run.flags.wouldEnd = 1
    } else this.run.ended = true
  }
  private *resolveEndRun(): Flow {
    const r = this.run
    if (!r?.flags.wouldEnd) return
    r.flags.wouldEnd = 0
    r.flags.preventEnd = 0
    yield* this.emit('wouldEndRun')
    if (!r.flags.preventEnd) r.ended = true
  }
  runFee(server: string) {
    const base = this.mod(central(server) ? 'runCost:' + server : 'runCost:remote')
    return Math.max(
      0,
      this.activeCards('corp').reduce((n, p) => n + (def(p).runCost?.(this, p, server) ?? 0), base),
    )
  }
  private runClicks(server: string) {
    return this.activeCards('corp').reduce((n, p) => n + (def(p).runClicks?.(this, p, server) ?? 0), 0)
  }
  // Keep first encounters live across nested encounters, but only while
  // that same ice remains installed and rezzed (Bankhar, ZATO).
  private firstEncounters: Piece[] = [];
  *fireSub(ice: Piece, s: Subroutine): Flow {
    const r = this.run
    const replaced = this.firstEncounters.some(
      (q) => q.rezzed && q.zone === 'installed' && this.mod('bankhar', q),
    )
    this.log(
      title(ice) + ' · ' + (replaced ? 'Bankhar replaces this subroutine with 1 net damage.' : s.label),
    )
    const previous = this.effectSide
    this.effectSide = 'corp'
    const added = r?.boosts.addedSub
    if (r) r.boosts.addedSub = +(s.native === false || (!s.native && r.subs.some((q) => q === s)))
    const prior = this.flags.noSpend
    if (ice.rezzed && def(ice).blocksSubSpending?.(this)) this.flags.noSpend = 1
    try {
      if (replaced) yield* this.damage(1, 'net', ice)
      else yield* s.effect(this, ice)
    } finally {
      this.flags.noSpend = prior
    }
    if (r) r.boosts.addedSub = added || 0
    this.effectSide = previous
    yield* this.resolveEndRun()
    if (r) r.flags.resolved = (r.flags.resolved || 0) + 1
    yield* this.emit('fire', ice)
  }
  private offRun(server: string): Run {
    return {
      server,
      phase: 'breach',
      position: 0,
      subs: [],
      successful: false,
      ended: false,
      accessed: 0,
      stolen: 0,
      extra: 0,
      credits: 0,
      boosts: bag(),
      flags: { offRun: 1 },
    }
  }
  *encounterIce(ice: Piece): Flow {
    const r = this.run
    if (!r) {
      this.run = this.offRun(ice.server!)
      yield* this.encounterIce(ice)
      this.run = undefined
      return
    }
    const prev = { ice: r.ice, phase: r.phase, subs: r.subs, beforeSubs: r.beforeSubs, boosts: r.boosts }
    const prevFlags = { bypass: r.flags.bypass, noEtr: r.flags.noEtr }
    const nested = prev.phase !== 'approach-ice' || prev.ice !== ice
    if (nested) {
      r.boosts = bag()
      r.flags.forcedDepth = (r.flags.forcedDepth || 0) + 1
    }
    r.ice = ice
    r.flags.bypass = 0
    r.flags.noEtr = 0
    this.flags.encounters = (this.flags.encounters || 0) + 1
    r.flags.encounters = (r.flags.encounters || 0) + 1
    r.beforeSubs = undefined
    r.phase = 'encounter-ice'
    r.subs = this.subs(ice).map((s) => ({ ...s, native: s.native ?? true, fired: false, broken: false }))
    const first = !this.flags['encountered:' + ice.server]
    this.flags['encountered:' + ice.server] = 1
    if (first) this.firstEncounters.push(ice)
    this.log('Encounter ' + title(ice))
    r.flags.preventEncounter = 0
    yield* this.triggers('encounter', ice, def(ice).encounter)
    yield* this.window(r.phase, false)
    if (r.flags.bypass) yield* this.emit('bypass', ice)
    else
      while (!r.ended && !r.flags.redirected && ice.rezzed && !r.flags.bypass) {
        refreshSubs(this)
        const s = r.subs.find((t) => !t.broken && !t.fired)
        if (!s) break
        s.fired = true
        yield* this.fireSub(ice, s)
      }
    if (!nested) r.flags.lastFullyBroken = r.boosts.fullyBroken || 0
    if (first) this.firstEncounters.pop()
    yield* this.emit('encounterEnd', ice)
    r.flags.noEtr = 0
    r.boosts = bag()
    if (nested) {
      if (r.flags.offRun && prev.phase !== 'encounter-ice') r.ended = false
      Object.assign(r, prev)
      Object.assign(r.flags, prevFlags)
      // CR 6.5.9d: change the underlying run's target immediately,
      // but finish every forced encounter before approaching it.
      if (!--r.flags.forcedDepth && r.flags.redirectAfterEncounter) {
        delete r.flags.redirectAfterEncounter
        r.flags.redirected = 1
      }
    }
  }
  *makeRun(server: string, source?: Piece, props?: Partial<Run>): Flow {
    let site = this.servers.find((s) => s.id === server)
    if (!site) return
    if (!props?.flags?.freeRun) {
      const cost = this.runFee(server),
        clicks = this.runClicks(server)
      if (this.money('runner') < cost || this.runner.clicks < clicks) return
      if (
        source &&
        (cost || clicks) &&
        !(yield* this.yes('runner', 'Pay ' + cost + ' credits and ' + clicks + ' clicks to run?', source))
      )
        return
      yield* this.fund('runner', cost)
      this.runner.clicks -= clicks
    }
    const r: Run = {
      server,
      source,
      phase: 'initiation',
      position: site.ice.length,
      subs: [],
      successful: false,
      ended: false,
      accessed: 0,
      stolen: 0,
      extra: 0,
      credits: 0,
      boosts: bag(),
      flags: bag(),
      ...props,
    }
    const previousRun = this.run,
      previousPersistent = this.persistent
    this.run = r
    this.persistent = []
    r.credits += this.corp.badPub
    const via =
      source && source.zone !== 'deck' && source.zone !== 'hand' && isVisible(other(source.owner), source)
        ? ' · ' + title(source)
        : ''
    this.log('Runner runs ' + site.label + via)
    this.flags.runs = (this.flags.runs || 0) + 1
    this.flags['ran:' + server] = (this.flags['ran:' + server] || 0) + 1
    yield* this.emit('runStart', source)
    r.position = site.ice.length
    yield* this.window('initiation', true)
    while (!r.ended) {
      if (r.flags.redirected) {
        r.ice = undefined
        r.flags.redirected = 0
      }
      if (site.id !== r.server) {
        site = this.servers.find((s) => s.id === r.server)
        if (!site) {
          r.ended = true
          break
        }
      }
      let ice = site.ice[r.position - 1]
      if (ice) {
        r.ice = ice
        delete r.replacementIce
        r.flags.lastFullyBroken = 0
        r.phase = 'approach-ice'
        r.subs = []
        r.boosts = bag()
        r.flags.bypass = 0
        r.flags.noEtr = 0
        yield* this.emit('approachIce', ice)
        ice = r.ice ?? ice
        yield* this.window(r.phase, true)
        if (r.flags.redirected) continue
        ice = r.ice ?? ice
        if (ice.rezzed && !r.ended) yield* this.encounterIce(ice)
        if (r.ended) break
        if (r.flags.redirected) continue
        r.phase = 'movement'
        // CR 6.2.7c, 6.6.2: a swap to HQ ends the encounter with
        // the old ice, but the Runner passes the new ice in its position.
        if (r.replacementIce && site.ice[r.position - 1] === r.replacementIce) {
          r.ice = ice = r.replacementIce
          r.flags.lastFullyBroken = 0
        }
        delete r.replacementIce
        if (ice.zone === 'installed') {
          r.flags.passed = (r.flags.passed || 0) + 1
          r.flags['passed:' + ice.uid] = 1
          if (r.flags.lastFullyBroken && site.ice.at(-1) === ice)
            this.flags.breakOuter = (this.flags.breakOuter || 0) + 1
          yield* this.emit('passIce', ice)
        }
        if (r.flags.followsIce) {
          site = this.servers.find((s) => s.id === r.server) ?? site
          delete r.flags.followsIce
        }
        if (site.id !== r.server) continue
        delete r.flags.keepPosition
      } else r.position = 0
      if (r.ended) break
      r.phase = 'movement'
      yield* this.window('movement', false)
      if (r.ended) break
      if (r.flags.redirected) continue
      const jack = yield {
        side: 'runner',
        phase: 'movement',
        options: [
          action('continue', r.position > 1 ? 'Approach next ice' : 'Approach ' + site.label),
          action('jack-out', 'Jack out'),
        ],
      }
      if (jack) {
        yield* this.jackOut()
        if (r.ended) break
      }
      r.ice = undefined
      r.subs = []
      r.position = Math.max(0, r.position - 1)
      r.phase = r.position ? 'movement' : 'approach-server'
      yield* this.window(r.phase, true)
      if (!r.position && !r.flags.redirected && !r.ended) {
        yield* this.emit('beforeApproach')
        site = this.servers.find((s) => s.id === r.server) ?? site
      }
      if (r.position || r.flags.redirected) continue
      if (!r.ended) {
        const key = 'approach:' + r.server
        r.flags[key] = (r.flags[key] || 0) + 1
        yield* this.emit('approachServer')
      }
      if (r.position || r.flags.redirected) continue
      break
    }
    if (!r.ended) {
      r.phase = 'success'
      r.flags.reachedServer = 1
      if (this.mod('noSuccess')) r.flags.noSuccess = 1
      if (!r.flags.noSuccess) {
        if (this.flags['mark:' + r.server]) this.flags.markSuccess = (this.flags.markSuccess || 0) + 1
        r.successful = true
        this.flags.success = (this.flags.success || 0) + 1
        this.flags['success:' + r.server] = (this.flags['success:' + r.server] || 0) + 1
        this.log('Successful run on ' + (site?.label ?? r.server))
        yield* this.emit('success', source)
      }
      if (!r.ended && !r.flags.noBreach && r.successful) yield* this.emit('replaceBreach', source)
      if (!r.ended && !r.flags.noBreach) yield* this.breach(r.server)
    }
    r.phase = 'run-end'
    r.flags.remainingCredits = r.credits
    r.credits = 0
    this.log(r.successful ? 'Run ends · successful' : 'Run ends')
    yield* this.emit('runEnd', source)
    this.persistent = previousPersistent
    this.run = previousRun
  }
  *breach(server: string): Flow {
    // A breach can target a different server, or occur without a run.
    const previous = this.run
    const r = previous ?? this.offRun(server)
    this.run = r
    const phase = r.phase
    const preBreachExtra = r.extra
    r.extra += r.flags['bonus:' + server] || 0
    delete r.flags['bonus:' + server]
    r.flags['breaching:' + server] = 1
    const existing = this.mission && this.servers.some((s) => s.id === server)
    const archiveSize = this.corp.discard.length
    this.mission?.begin()
    yield* this.breachCards(server)
    r.extra = preBreachExtra
    r.phase = phase
    delete r.flags['breaching:' + server]
    this.run = previous
    if (existing) this.mission?.breached(this, server, archiveSize)
    this.mission?.resolve(this)
  }
  private *breachCards(server: string): Flow {
    const r = this.run!,
      site = this.servers.find((s) => s.id === server)
    if (!site) return
    r.phase = 'breach'
    r.flags['breach:' + server] = 1
    this.flags['breach:' + server] = (this.flags['breach:' + server] || 0) + 1
    const mainBonus = server === 'hq' || server === 'rd' ? this.flags.nextMainAccess ?? 0 : 0
    if (mainBonus) {
      r.extra += mainBonus
      delete this.flags.nextMainAccess
    }
    yield* this.emit('breach')
    yield* this.emit('accessCount')
    let n = 1 + r.extra + this.mod('access', undefined, 'runner')
    const visited = new Set<string>()
    if (server === 'archives') {
      this.flags.archivesFlipped = this.corp.discard.filter((c) => !c.faceup).length
      for (const p of this.corp.discard) p.faceup = true
      if (this.flags.archivesFlipped) {
        this.disclosure++
        yield* this.emit('archivesFlipped')
      }
    }
    while (!r.ended) {
      const limited = [...this.activeCards('corp'), ...this.persistent].find(
        (t) => def(t).mod?.oneOtherAccess?.(this, t),
      )
      const newCard = (p: Piece) =>
        !visited.has(p.uid + ':' + p.zone) &&
        !r.flags['skip:' + p.uid] &&
        r.flags['excluded:' + p.uid] !== this.flags['breach:' + server] &&
        (!r.flags.onlyAccess || !!r.flags['only:' + p.uid]) &&
        (!limited || !r.flags.othersAccessed || limited.uid === p.uid)
      const visible = site.root.filter(newCard)
      if (server === 'archives') visible.push(...this.corp.discard.filter(newCard))
      const hidden =
        n <= 0
          ? []
          : server === 'hq'
          ? this.corp.hand.filter(newCard)
          : server === 'rd'
          ? this.corp.deck.filter(newCard)
          : []
      if (!hidden.length && !visible.length) break
      // Every remaining candidate is public. If none can create a decision,
      // resolve the final batch together, still counting the accesses.
      if (
        server === 'archives' &&
        !limited &&
        !r.flags.accessLimit &&
        !this.manualWindows.runner &&
        visible.every(
          (t) => t.faceup && t.zone === 'discard' && t.card.type !== 'agenda' && !def(t).access,
        ) &&
        !this.activeCards().some(
          (t) => def(t).on?.beforeArchivesAccess || def(t).on?.access || def(t).nonTrashAccess,
        )
      ) {
        r.accessed += visible.length
        this.flags.accessed = 1
        this.log(
          'Access ' + visible.length + ' remaining card' + (visible.length === 1 ? '' : 's') + ' in Archives',
        )
        break
      }
      let i = 0
      if (visible.length + Number(!!hidden.length) > 1) {
        // Root cards have public board slots even while unrezzed. Central
        // contents have neither a known identity nor a selectable slot.
        const options: Option[] = visible.map((p) => ({
          kind: 'choice',
          cardPick: true,
          card: p.uid,
          ...(isVisible('runner', p) ? { label: title(p), id: p.id } : { label: this.hiddenName(p) }),
        }))
        if (hidden.length)
          options.push({
            kind: 'choice',
            label: server === 'hq' ? 'Random card from HQ' : 'Next card from R&D',
            [choiceValue]: 'central/' + server,
          })
        i = yield { side: 'runner', phase: 'choice', prompt: 'Choose the next card to access', options }
      }
      let p = visible[i]
      if (!p) {
        p = hidden[server === 'hq' ? this.random(hidden.length) : 0]
        n--
      }
      visited.add(p.uid + ':' + p.zone)
      if (limited?.uid !== p.uid) r.flags.othersAccessed = 1
      yield* this.access(p)
    }
  }
  private payGrip(n: number) {
    while (n-- > 0 && this.runner.hand.length) {
      const t = this.runner.hand[this.random(this.runner.hand.length)]
      this.move(t, 'deck')
      this.runner.deck.push(this.runner.deck.shift()!)
    }
  }
  *access(p: Piece): Flow {
    if (!this.mission) return yield* this.accessCard(p)
    this.mission.begin()
    const source = this.accessedRoot,
      reveal = this.reveal
    this.accessedRoot = this.servers.find((s) => s.root.includes(p))?.id
    yield* this.accessCard(p)
    this.accessedRoot = source
    this.reveal = reveal
    this.mission.resolve(this)
  }
  private *accessCard(p: Piece): Flow {
    const r = this.run,
      zone = p.zone
    if (p.zone === 'discard' && r?.flags['breaching:archives']) {
      yield* this.emit('beforeArchivesAccess', p)
      if (p.zone !== 'discard') return
    }
    this.flags.accessed = 1
    if (zone === 'hand' && r?.flags['breaching:hq']) r.flags['seenHQ:' + p.uid] = this.flags['breach:hq']
    if (r) r.accessed++
    this.reveal = p
    this.log(
      'Access ' + title(p),
      zone === 'deck' && !p.card.text.includes('must reveal it') ? 'runner' : undefined,
    )
    this.disclosure++
    if (p.card.type === 'agenda' && r?.flags['whistle:' + p.id]) {
      delete r.flags['whistle:' + p.id]
      // Whistleblower waives costs. A prohibition still takes precedence
      // and the access proceeds if the agenda could not be stolen.
      if (!r.flags.noSteal && !this.protectedFromRunner(p)) {
        yield* this.agenda(p, 'runner', true)
        this.reveal = undefined
        return
      }
    }
    yield* this.triggers('access', p, this.abilitiesOf(p).access)
    if (p.zone === zone && !r?.ended) {
      const d = this.abilitiesOf(p)
      const stealGrip = this.mod('stealGrip', p),
        trashGrip = this.mod('trashGrip', p)
      const payGrip = (n: number) => this.payGrip(n)
      const describe = (n: number) => (n ? ' · return ' + n + ' random grip cards' : '')
      const stealFee = this.mod('stealCost', p) + (d.stealFee?.(this, p) ?? 0)
      const steal =
        stealGrip <= this.runner.hand.length &&
        !this.protectedFromRunner(p) &&
        !r?.flags.noSteal &&
        p.card.type === 'agenda' &&
        this.money('runner') >= stealFee &&
        (d.canSteal?.(this, p) ?? true)
      const options: Option[] = [
        {
          kind: 'choice',
          [choiceValue]: steal ? 'steal' : 'leave',
          label: steal
            ? 'Steal ' +
                title(p) +
                describe(stealGrip) +
                (d.stealLabel ?? '') +
                (stealFee ? ' · ' + stealFee + ' cr' : '')
            : 'Leave card',
        },
      ]
      if (steal && (stealFee || stealGrip || d.beforeSteal))
        options.push({ kind: 'choice', label: 'Leave card', [choiceValue]: 'leave', exec: noop })
      const trash =
        trashGrip <= this.runner.hand.length &&
        zone !== 'discard' &&
        !this.mod('cannotTrash', p)
      {
        const cost = Math.max(0, (p.card.trash ?? Infinity) + this.mod('trashCost', p))
        const g = this
        const bonus = Math.min(cost, r?.flags.trashCredits || 0)
        if (trash && this.money('runner', 'trash', p) >= cost - bonus)
          options.push({
            kind: 'choice',
            label: 'Trash · ' + cost + ' cr' + describe(trashGrip),
            [choiceValue]: 'trash',
            exec: function* () {
              payGrip(trashGrip)
              if (bonus && r) r.flags.trashCredits -= bonus
              yield* g.fund('runner', cost - bonus, 'trash', p)
              yield* g.trash(p, true)
            },
          })
        for (const tool of this.activeCards('runner')) {
          if (!trash && !def(tool).nonTrashAccess) continue
          const gripCost = def(tool).nonTrashAccess ? 0 : trashGrip
          const actions = def(tool).accessAbilities?.(this, tool, p) ?? []
          for (const opt of actions) {
            const fx = opt.exec
            if (fx)
              options.push({
                ...opt,
                [choiceValue]: JSON.stringify(['use', tool.uid, opt[choiceValue]]),
                label: opt.label + describe(gripCost),
                exec: () => {
                  payGrip(gripCost)
                  if (tool.card.type === 'hardware') this.creditEvents.push('usedHardware')
                  return fx()
                },
              })
          }
        }
      }
      if (zone === 'discard' && !steal && options.length === 1 && !this.manualWindows.runner) {
        this.reveal = undefined
        return
      }
      const i = yield { phase: 'access', side: 'runner', prompt: 'Access · ' + title(p), focus: p, options }
      if (i === 0 && steal) {
        payGrip(stealGrip)
        yield* this.fund('runner', stealFee)
        if (stealFee && duringRun(this) && this.effectSide !== 'corp')
          this.corp.credits += this.mod('corpDemand')
        yield* this.agenda(p, 'runner')
      }
      if (i > 0) {
        yield* this.controlled('runner', options[i].exec!)
        if (p.zone === 'discard') {
          this.flags.accessTrash = (this.flags.accessTrash || 0) + 1
          yield* this.emit('accessTrash', p)
        }
      }
    }
    this.reveal = undefined
  }
  private next(input = 0) {
    try {
      this.transitions = 0
      let n = this.program.next(input)
      // Auto-select only a lone forced card. Access, revealing information,
      // optional choices, jack out and ordered subroutines retain their UI.
      while (
        !n.done &&
        n.value.phase === 'choice' &&
        n.value.options.length === 1 &&
        n.value.options[0].kind === 'select'
      ) {
        const d = n.value
        const auto = () =>
          !d.options[0].replaces?.length &&
          !d.options[0].serverInstall &&
          !this.manualWindows[d.side] &&
          !this.holds[d.side]
        if (!(this.route?.decide('select/' + semanticIds(d)[0], auto) ?? auto())) break
        this.log((d.prompt ?? 'Select') + ' · ' + d.options[0].label, d.side)
        n = this.program.next(0)
      }
      if (n.done || !n.value.options.length) throw Error('Invalid rules continuation')
      this.current = n.value
      this.check()
    } catch (error) {
      if (error !== Halt) throw error
      this.current = { side: this.winner!, phase: 'finished', options: [] }
    }
  }
  /** Private identities of the pending actions, in the order sent to players. */
  menu(): string[] {
    const ids = semanticIds(this.current)
    return this.order ? this.order.map((i) => ids[i]) : ids
  }
  restoreMenu(saved: string[]) {
    this.order = wireOrder(saved, semanticIds(this.current))
  }
  private wireIndex(side: Side, key: string) {
    const i = Number(key.slice(key.indexOf('.') + 1))
    if (side !== this.current.side || !this.current.options[i] || key !== this.generation + '.' + i)
      throw Error('Invalid or stale input')
    return i
  }
  /** Persist this alongside the resulting frame. Simulations can use apply
   * directly to avoid constructing or retaining a replay transcript. */
  record(side: Side, key: string, plan: MovePlan = {}): ReplayInput {
    const input = control(key) ? { control: key } : { choice: this.menu()[this.wireIndex(side, key)] }
    this.route = new TimingRoute()
    try {
      const { trashInstalled, breakPlan, discards } = plan
      this.apply(side, key, plan)
      if (input.choice !== undefined && discards !== undefined)
        return { choice: input.choice, discards: discards.slice(), route: this.route.points }
      if (input.choice !== undefined && breakPlan !== undefined)
        return { choice: input.choice, breakPlan: { ice: breakPlan.ice, subs: breakPlan.subs.slice() }, route: this.route.points }
      if (input.choice !== undefined && trashInstalled !== undefined)
        return { choice: input.choice, trashInstalled: trashInstalled.slice(), route: this.route.points }
      return { ...input, route: this.route.points }
    } finally {
      this.route = undefined
    }
  }
  /** Only the recorded action must match at an intermediate decision. The
   * pending head separately requires a match for every published wire key. */
  resume(side: Side, input: ReplayInput) {
    if (!Array.isArray(input.route)) throw Error('Missing timing history')
    let key: string
    if ('control' in input) {
      if ('choice' in input || !control(input.control)) throw Error('Invalid saved control')
      key = input.control
    } else {
      const index = this.menu().indexOf(input.choice)
      if (index < 0) throw Error('Saved action is no longer legal')
      if (
        input.trashIce !== undefined &&
        (input.trashInstalled !== undefined ||
          this.current.options[this.order?.[index] ?? index].serverInstall?.zone !== 'ice')
      )
        throw new InvalidInstall('Invalid saved ice install')
      key = this.generation + '.' + index
    }
    this.route = new TimingRoute(input.route)
    try {
      this.apply(side, key, {
        trashInstalled: input.trashInstalled ?? input.trashIce,
        breakPlan: input.breakPlan, discards: input.discards,
      })
      this.route.finish()
    } finally {
      this.route = undefined
    }
  }
  apply(side: Side, key: string, { trashInstalled, breakPlan, discards }: MovePlan = {}) {
    if (discards !== undefined && (breakPlan !== undefined || trashInstalled !== undefined || control(key)))
      throw new InvalidDiscard('Invalid discard plan')
    if (this.winner) throw Error('Match finished')
    if (breakPlan !== undefined && (trashInstalled !== undefined || control(key)))
      throw new InvalidBreak('Invalid subroutine selection')
    if (trashInstalled !== undefined && control(key)) throw new InvalidInstall('Invalid install plan')
    if (key === 'concede') {
      this.winner = other(side)
      this.reason = 'Concession'
      this.log(side + ' concedes')
      this.current = { side: this.winner, phase: 'finished', options: [] }
      this.reversible = false
    } else if (key === 'windows') {
      this.manualWindows[side] = !this.manualWindows[side]
      this.reversible = false
    } else if (key === 'funding') {
      this.manualFunding[side] = !this.manualFunding[side]
      this.reversible = false
    } else if (key === 'hold') {
      this.holds[side] = !this.holds[side]
      this.reversible = false
    } else if (key.startsWith('stop/')) {
      const policy = parseStop(key)
      if (!policy) throw Error('Invalid stop')
      this.policies[side][policy.name] = policy.mode
      this.reversible = false
    } else {
      const d = this.current
      const wire = this.wireIndex(side, key)
      const i = this.order?.[wire] ?? wire
      const option = d.options[i]
      const barrier = this.disclosure
      if (breakPlan !== undefined) this.selectedBreak = plannedBreak(option, breakPlan)
      if (discards !== undefined) {
        validateDiscards(d, option, this[side].hand, discards)
        if (option.kind === 'end-turn') this.next(i)
        // Feed the ordinary discard choices in order. A lone forced card
        // may already have been picked. Never consume an unrelated prompt.
        for (const [j, uid] of discards.entries()) {
          const next = this.current
          if (next.phase !== 'choice' || next.side !== side) break
          const target = next.options.findIndex(a => a.discardCount === discards.length - j && a.card === uid)
          if (target < 0) break
          this.next(target)
        }
      } else if (trashInstalled === undefined) this.next(i)
      else {
        this.installPlan = this.planServerInstall(option, trashInstalled)
        try {
          this.next(i)
        } finally {
          this.installPlan = undefined
        }
      }
      this.reversible =
        (option.kind === 'credit' || option.kind === 'advance') &&
        barrier === this.disclosure &&
        this.current.side === side &&
        this.current.phase === 'action'
    }
    if (
      this.current.phase === 'action' &&
      this.current.window === 'response' &&
      (key === 'hold' || key === 'windows' || key.startsWith('stop/response/'))
    )
      this.next(-1)
    for (const log of Object.values(this.transcript)) log.endStep()
    this.generation++
    this.order = undefined
  }
  get actingSeat(): Side {
    return this.current.side
  }
  project(viewer: Side | 'omni', includeDeck = true): View {
    const d = this.current,
      side = viewer === 'omni' ? d.side : viewer,
      r = this.run
    const { face, pile, player } = boardView(this, viewer)
    const flatline = this.flatline && { ...this.flatline }
    if (
      flatline?.kind === 'damage' &&
      this.privateSource &&
      this.privateSource !== viewer &&
      viewer !== 'omni'
    )
      delete flatline.source
    return {
      side,
      ...(flatline ? { flatline } : {}),
      ...(this.mission ? { mission: this.mission.view(this) } : {}),
      ...(this.agendaWin ? { agendaWin: { ...this.agendaWin } } : {}),
      ...(this.failedDraw ? { failedDraw: this.failedDraw } : {}),
      ...(includeDeck && viewer !== 'omni' ? { decklist: this.lists[viewer] } : {}),
      turn: this.turn,
      active: this.active,
      decision: d.side,
      phase: d.phase,
      holding: this.holds[side],
      manualFunding: this.manualFunding[side],
      manualWindows: this.manualWindows[side],
      stops: { ...this.policies[side] },
      window: d.window,
      corp: player('corp'),
      runner: player('runner'),
      rig: pile(this.rig.filter((p) => !p.host)),
      servers: this.servers.map(({ id, label, ice, root }) => ({
        id,
        label,
        marked: !!this.flags['mark:' + id],
        ice: pile(ice),
        root: pile(root),
      })),
      log: this.transcript[viewer].entries.slice(),
      logCount: this.transcript[viewer].count,
      ...(this.winner ? { winner: this.winner, reason: this.reason } : {}),
      ...(r
        ? {
            run: {
              server: r.server,
              position: r.position,
              ice: r.ice?.uid,
              phase: r.phase,
              credits:
                r.credits +
                (r.source?.card.type === 'event' &&
                duringRun(this) &&
                def(r.source).creditFor?.(this, r.source, '')
                  ? r.source.counters.credit || 0
                  : 0),
            },
          }
        : {}),
      ...(side === d.side
        ? {
            prompt: d.prompt,
            ...(d.pickProgress ? { pickProgress: d.pickProgress } : {}),
            focus: d.focus ? face(d.focus, side === 'runner' && d.focus === this.reveal) : undefined,
            actions: d.options.map((option, i) => {
              const { exec, breakSelected, [sourcePiece]: _source, [choiceValue]: _value, ...publicAction } =
                this.order ? d.options[this.order[i]] : option
              if (publicAction.breakQuote) {
                const quote = publicAction.breakQuote
                publicAction.breakQuote = { ...quote, eligible: quote.eligible.slice() }
                if (quote.native) publicAction.breakQuote.native = quote.native.slice()
              }
              if (publicAction.serverInstall) {
                const quote = { ...publicAction.serverInstall }
                if (quote.required) quote.required = quote.required.slice()
                publicAction.serverInstall = quote
              }
              return { ...publicAction, key: this.generation + '.' + i }
            }),
          }
        : { actions: [] }),
    }
  }
  frame(): Frame {
    return {
      // Seat setup already persists initial decklists once per match.
      corp: this.project('corp', false),
      runner: this.project('runner', false),
      omni: this.project('omni'),
      reversible: this.reversible,
    }
  }
}
