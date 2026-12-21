import { publicCondition } from '../../publicQuestion.ts'
import { addCounters } from './counters.ts'
import { ask } from '../../effects.ts'
import { counterCost } from './abilityRules.ts'
import { activated, needCounter, type Requirement } from '../../activated.ts'
import { abilityDisplay, type AbilityLabel } from './abilityDisplay.ts'
import { labeled, msg } from '../../messages.ts'
import * as L from '../../logMessages.ts'
import { hasPrintedType as is } from '../../pieces.ts'
import { publicCard } from '../../projection.ts'
import { central as isCentral } from '../../state.ts'
import { duringRun, orderAs } from '../../api.ts'
import type { Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { sabotage as doSabotage } from '../shared/events.ts'

export { is }

export const own = publicCondition((g: Game) => g.active === 'runner')

export const at = (id: string) => (g: Game) => g.run?.server === id

export const central = (g: Game) => isCentral(g.run?.server)

export const first = (g: Game) => g.flags.success === 1

export const firstHQ = (g: Game) => at('hq')(g) && g.flags['success:hq'] === 1

export const mu = () => 1

export const earn = (n: number): Effect =>
  orderAs('fixed', function* (g) {
    g.gain('runner', n)
  })

export const place = (n: number, type: 'power' | 'virus' = 'power'): Effect =>
  orderAs('fixed', function* (g, p) {
    addCounters(g, p, type, n)
  })

export const increment = place(1)

export const oneCard: Effect = orderAs('runnerDraw', function* (g) {
  yield* g.draw('runner', 1)
})

export const remove = (g: Game, p: Piece) => {
  g.removeFromGame(p, L.event(L.text('Removed {card} from the game', { card: L.card(p) })))
}

// The Runner buys an access allowance. A small HQ, a replacement or a
// later restriction can still reduce how many cards are actually accessed.
export function accessBonus(g: Game, n: number, credits?: L.Message) {
  const r = g.run!
  const hq = r.flags['breaching:hq'] || (!r.flags['breaching:rd'] && r.server === 'hq')
  const server = L.msg(hq ? 'HQ' : 'R&D')
  return credits ? L.text(n === 1 ? 'Runner pays {credits} for {n} extra {server} access'
    : 'Runner pays {credits} for {n} extra {server} accesses', { credits, n, server })
    : L.text(n === 1 ? 'Runner spends {counter} for {n} extra {server} access'
      : 'Runner spends {counter} for {n} extra {server} accesses', { counter: L.counter(n, 'power'), n, server })
}

type PowerEffect = { draw: number } | { sabotage: number } | { credits: number } | 'removeTag' | 'breachRD' | 'access'
export function spendPower(g: Game, p: Piece, n: number, purpose?: PowerEffect) {
  if (!n) return
  if (needCounter(p, 'power', n)) throw Error('Insufficient hosted counters')
  if (!purpose) {
    addCounters(g, p, 'power', -n)
    return
  }
  p.counters.power -= n
  const counter = L.counter(n, 'power')
  const cost = purpose === 'access' ? accessBonus(g, n)
    : purpose === 'breachRD' ? L.text('Runner spends {counter} to breach {server}', { counter, server: L.msg('R&D') })
    : purpose === 'removeTag' ? L.text('Runner spends {counter} to remove {tags}', { counter, tags: L.tags(1) })
    : 'credits' in purpose ? L.text('Runner spends {counter} to gain {credits}', { counter, credits: L.credits(purpose.credits) })
    : 'sabotage' in purpose ? L.text('Runner spends {counter} to sabotage {n}', { counter, n: purpose.sabotage })
    : L.text(purpose.draw === 1 ? 'Runner spends {counter} to draw {n} card' : 'Runner spends {counter} to draw {n} cards',
      { counter, n: purpose.draw })
  if (publicCard(p)) g.logBoard({ kind: 'counter', uid: p.uid, counter: 'power', amount: -n }, L.runner(cost, L.card(p)))
  else g.log(L.runner(cost))
}

export function spendForAccess(g: Game, p: Piece, n: number) {
  if (!n) return
  spendPower(g, p, n, 'access')
  g.run!.extra += n
}

export const extra = (max: number): Effect =>
  function* (g, p) {
    const n = Math.min(max, p.counters.power || 0)
    return yield* sharedExtraResolveChoice({ g, p, n })
  }

export const hostedIce = (g: Game, p: Piece, t?: Piece) => p.host === t

export { click } from './click.ts'

export function paid(
  label: AbilityLabel, fx: Effect, need?: Requirement, pickVerb?: string,
): NonNullable<Definition['abilities']> {
  const display = abilityDisplay(label, 0)
  return activated({ ...display.action, side: 'runner', need }, (g, p) =>
    [{ kind: 'ability', ...display.offer(g, p), pickVerb, exec: () => fx(g, p) }])
}

export { combineAbilities as both } from '../../api.ts'

export const turn = (fx: Effect): Definition => ({ when: { turnStart: own }, on: { turnStart: fx } })

export { derez } from './extras.ts'

export const money = (g: Game, p: Piece, stealth = false) =>
  g.money('runner', stealth ? 'stealth' : 'ability', p)

export const pay = (g: Game, p: Piece, n: number, stealth = false) =>
  g.fund('runner', n, { purpose: stealth ? 'stealth' : 'ability', target: p })

export const runCredit = duringRun

export const sabotage = (n: number): Effect =>
  function* (g) {
    yield* doSabotage(g, n)
  }

// The last counter pays for the effect, even though its source is trashed.
export const depletePower = {
  ...counterCost('power', 1),
  *pay(g: Game, p: Piece, purpose?: PowerEffect): Flow {
    spendPower(g, p, depletePower.amount, purpose)
    if (!p.counters.power) yield* g.trash(p)
  },
}

export const ice = (g: Game) => g.servers.flatMap((s) => s.ice)

export const firstTrash = (g: Game, p: Piece, t?: Piece) => t?.marks.runnerTrash === 1

export const program = (q: Piece) => is(q, 'program')

export { once } from '../../turnLimits.ts'

export const faced = (g: Game, q: Piece) => {
  const from = q.zone === 'deck' ? q.zone : undefined
  g.move(q, 'other')
  q.zone = 'aside'
  g.report({ kind: 'aside', side: q.owner, from, ids: [q.id] }, L.event(L.text('Set aside {card}', { card: L.card(q) })))
}

const sharedExtraResolveChoice = ask({ choose: 'spend-power-for-accesses' },
  ({ g, p, n }: { g: Game; p: Piece; n: number }) => g.choose(
    'runner',
    msg('Spend power counters for extra accesses?'),
    Array.from({ length: n + 1 }, (_, i) => ({ value: i, mode: i, ...labeled(i ? msg('Spend {0}', i) : msg('None')) })),
    p,
  ),
  function* ({ g, p }, choice): Flow {
    spendForAccess(g, p, choice)
    if (choice && p.card.type === 'hardware') yield* g.emit('usedHardware', p)
  })
