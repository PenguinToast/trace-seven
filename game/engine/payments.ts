import type { Side } from '../types.ts'
import { duringRun, type Flow, type Game, type Piece } from './api.ts'
import type { Match } from './match.ts'
import { def, sub, title } from './pieces.ts'
import type { ReactionWindow } from './reactions.ts'
import type { Occurrence } from './state.ts'

export function creditSources(g: Game, side: Side, purpose: string, target?: Piece) {
  return g.activeCards(side).filter(p =>
    p.counters.credit > 0 &&
    (purpose !== 'stealth' || sub(p, 'stealth')) &&
    def(p).creditFor?.(g, p, purpose, target),
  )
}

function poolCredits(g: Game, side: Side, purpose: string) {
  return purpose === 'stealth' || (side === 'runner' && g.flags.freezePool) ? 0 : g[side].credits
}

function runCredits(g: Game, side: Side, purpose: string) {
  return side === 'runner' && purpose !== 'stealth' ? g.run?.credits ?? 0 : 0
}

// Affordability checks run for each prospective action. Avoid building
// a funding menu or ordering the sources until a cost is actually paid.
export function money(g: Game, side: Side, purpose: string, target?: Piece) {
  if (side === 'runner' && g.flags.noSpend) return 0
  let n = poolCredits(g, side, purpose) + runCredits(g, side, purpose)
  for (const p of creditSources(g, side, purpose, target)) n += p.counters.credit
  return n
}

function corpDemand(g: Game) {
  if (duringRun(g)) g.corp.credits += g.mod('corpDemand')
}

export function gain(g: Game, side: Side, n: number, causedBy?: Side) {
  if (n < 0 && side === 'runner') {
    if (g.flags.freezePool) return
    if (g.runner.credits && causedBy === 'corp') corpDemand(g)
  }
  g[side].credits = Math.max(0, g[side].credits + n)
}

export function* gainFrom(g: Game, source: Piece, n: number): Flow {
  g.gain(source.owner, n)
  if (n > 0 && (source.card.type === 'agenda' || source.card.type === 'operation'))
    yield* g.emit('agendaOpCredit', source)
}

type Payment = {
  side: Side
  amount: number
  purpose: string
  target?: Piece
  causedBy?: Side
  extraPlayCost?: boolean
  stealFee?: boolean
}

type Account = { source: 'run' | 'pool' | Piece; total: number; used: number }

// The default spends run credits first, followed by the initiating event,
// other eligible cards and finally the pool. Manual choices use the same
// order, and each choice must leave enough to complete the payment.
function* allocate(g: Match, { side, amount, purpose, target }: Payment): Flow<Account[]> {
  const accounts: Account[] = []
  const temporary = runCredits(g, side, purpose)
  if (temporary) accounts.push({ source: 'run', total: temporary, used: 0 })
  const sources = creditSources(g, side, purpose, target)
  const event = g.run?.source
  if (event?.card.type === 'event' && sources.indexOf(event) > 0) {
    sources.splice(sources.indexOf(event), 1)
    sources.unshift(event)
  }
  for (const p of sources) accounts.push({ source: p, total: p.counters.credit, used: 0 })
  const pool = poolCredits(g, side, purpose)
  if (pool) accounts.push({ source: 'pool', total: pool, used: 0 })

  let available = accounts.reduce((sum, a) => sum + a.total, 0)
  let owed = amount
  if (available < owed) throw Error('Unpayable cost')
  for (const a of accounts) {
    available -= a.total
    const min = Math.max(0, owed - available)
    const max = Math.min(owed, a.total)
    a.used = max
    if (min < max && g.manualFunding[side]) {
      const card = typeof a.source === 'string' ? undefined : a.source
      const label = card ? title(card) : a.source === 'run' ? 'Run credits' : 'Credit pool'
      const numbers = Array.from({ length: max - min + 1 }, (_, i) => max - i)
      const index = yield* g.choose(
        side,
        'Pay ' + owed + ' credits · How many from ' + label + ' (' + a.total + ' available)?',
        numbers.map(n => ({
          value: JSON.stringify(['fund', card?.uid ?? a.source, purpose, target?.uid, n]),
          label: n + ' from ' + label,
        })),
        card ?? target,
      )
      a.used = numbers[index]
    }
    owed -= a.used
    if (!owed) break
  }
  return accounts
}

// One cost, one checkpoint (CR 10.3.4). Synchronous effects can queue
// occurrences here too. Collect them in order before granting priority.
type PendingEvent = 'usedHardware' | 'badPub' | 'spendOutside' | 'spendInstalled'

export class Payments {
  private events = new Set<PendingEvent>()
  private emptied = new Set<Piece>()
  private playCost?: Occurrence[]

  note(event: PendingEvent) {
    this.events.add(event)
  }

  get pending() {
    return this.events.size > 0 || this.emptied.size > 0
  }

  private spend(g: Match, side: Side, accounts: Account[]) {
    let outside = false, installed = false, companion = false
    for (const { source, used } of accounts) {
      if (!used) continue
      if (source === 'pool') g[side].credits -= used
      else if (source === 'run') {
        g.run!.credits -= used
        outside = true
      } else {
        source.counters.credit -= used
        if (side === 'runner') {
          if (duringRun(g)) {
            outside = true
            if (source.card.type === 'hardware') this.note('usedHardware')
          }
          if (source.zone === 'installed') installed = true
        }
        if (!source.counters.credit && def(source).empty) this.emptied.add(source)
        if (sub(source, 'companion')) companion = true
        g.log('Spent ' + used + ' from ' + title(source))
      }
    }
    if (outside) this.note('spendOutside')
    if (installed) {
      if (companion) g.flags.companion = (g.flags.companion || 0) + 1
      g.flags.spentCompanion = companion ? g.flags.companion : 0
      g.flags.spendInstalled = (g.flags.spendInstalled || 0) + 1
      this.note('spendInstalled')
    }
  }

  private outcomes() {
    const batch: Occurrence[] = Array.from(this.events, event => ({ event }))
    this.events.clear()
    for (const p of this.emptied) {
      if (p.zone === 'installed' && !p.counters.credit)
        batch.push({ event: 'empty', target: p, extra: def(p).empty })
    }
    this.emptied.clear()
    return batch
  }

  *settle(g: Match): Flow {
    const batch = this.outcomes()
    if (batch.length) yield* g.triggers({ event: 'payment', batch })
  }

  // Additional play costs supply a checkpoint of their own. Include the
  // payment in it, or settle it alone if that cost produced no checkpoint.
  combine(window: ReactionWindow): ReactionWindow {
    if (!this.playCost) return window
    const batch = [...this.playCost, ...(window.batch ?? [window])]
    this.playCost = undefined
    return { ...window, batch }
  }

  *finishPlayCost(g: Match): Flow {
    if (this.playCost) yield* g.triggers({ event: 'payment', batch: [] })
  }

  *fund(g: Match, payment: Payment): Flow {
    if (payment.amount <= 0) return
    const accounts = yield* allocate(g, payment)
    const corpEffect = payment.side === 'runner' && payment.causedBy === 'corp'
    if (corpEffect) corpDemand(g)
    this.spend(g, payment.side, accounts)
    if (this.pending) {
      if (payment.extraPlayCost) this.playCost = this.outcomes()
      else yield* this.settle(g)
    }
    // A steal fee imposed on an ordinary access counts after payment. A
    // Corp effect that initiated the access already counted the same cost.
    if (payment.stealFee && !corpEffect) corpDemand(g)
  }
}
