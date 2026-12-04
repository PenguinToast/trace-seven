import { hasPrintedType as is } from '../../pieces.ts'
import { publicCard } from '../../projection.ts'
import { central as isCentral } from '../../state.ts'
import type { Definition, Effect, Game, Piece } from '../../api.ts'
import { duringRun, orderAs } from '../../api.ts'
import { sabotage as doSabotage } from '../shared/events.ts'

export { is }

export const own = (g: Game) => g.active === 'runner'

export const at = (id: string) => (g: Game) => g.run?.server === id

export const central = (g: Game) => isCentral(g.run?.server)

export const first = (g: Game) => g.flags.success === 1

export const firstHQ = (g: Game) => at('hq')(g) && g.flags['success:hq'] === 1

export const mu = () => 1

export const earn = (n: number): Effect =>
  orderAs('fixed', function* (g) {
    g.gain('runner', n)
  })

export const place = (n: number, type = 'power'): Effect =>
  orderAs('fixed', function* (g, p) {
    p.counters[type] = (p.counters[type] ?? 0) + n
  })

export const increment: Effect = orderAs('fixed', function* (g, p) {
  p.counters.power = (p.counters.power || 0) + 1
})

export const oneCard: Effect = orderAs('runnerDraw', function* (g) {
  yield* g.draw('runner', 1)
})

export const remove = (g: Game, p: Piece) => {
  g.removeFromGame(p, 'Removed ' + p.card.title + ' from the game')
}

// The Runner buys an access allowance. A small HQ, a replacement or a
// later restriction can still reduce how many cards are actually accessed.
export function accessBonusText(g: Game, n: number) {
  const r = g.run!
  const hq = r.flags['breaching:hq'] || (!r.flags['breaching:rd'] && r.server === 'hq')
  return n + ' extra ' + (hq ? 'HQ' : 'R&D') + (n === 1 ? ' access' : ' accesses')
}

export function spendPower(g: Game, p: Piece, n: number, purpose?: string) {
  p.counters.power -= n
  if (!purpose) return
  g.log('Runner spends ' + n + (n === 1 ? ' power counter ' : ' power counters ') + purpose +
    (publicCard(p) ? ' · ' + p.card.title : ''))
}

export function spendForAccess(g: Game, p: Piece, n: number) {
  if (!n) return
  spendPower(g, p, n, 'for ' + accessBonusText(g, n))
  g.run!.extra += n
}

export const extra = (max: number): Effect =>
  function* (g, p) {
    const n = Math.min(max, p.counters.power || 0)
    const choice = yield* g.choose(
      'runner',
      'Spend power counters for extra accesses?',
      Array.from({ length: n + 1 }, (_, i) => ({ value: i, mode: i, label: i ? 'Spend ' + i : 'None' })),
      p,
    )
    spendForAccess(g, p, choice)
    if (choice && p.card.type === 'hardware') yield* g.emit('usedHardware', p)
  }

export const hostedIce = (g: Game, p: Piece, t?: Piece) => p.host === t

export { click } from './click.ts'

export const paid =
  (label: string | ((g: Game, p: Piece) => string), fx: Effect, ok = (g: Game, p: Piece) => true, pickVerb?: string): NonNullable<Definition['abilities']> =>
  (g, p, s) =>
    s === 'runner' && ok(g, p)
      ? [{ kind: 'ability', label: typeof label === 'string' ? label : label(g, p), pickVerb, exec: () => fx(g, p) }]
      : []

export const both =
  (...choices: NonNullable<Definition['abilities']>[]): Definition['abilities'] =>
  (g, p, s, phase) =>
    choices.flatMap((fn) => fn(g, p, s, phase))

export const turn = (fx: Effect): Definition => ({ when: { turnStart: own }, on: { turnStart: fx } })

export const derez: Effect = function* (g, p) {
  p.rezzed = false
  g.log(p.card.title + ' derezzed')
  yield* g.emit('derez', p)
}

export const money = (g: Game, p: Piece, stealth = false) =>
  g.money('runner', stealth ? 'stealth' : 'ability', p)

export const pay = (g: Game, p: Piece, n: number, stealth = false) =>
  g.fund('runner', n, { purpose: stealth ? 'stealth' : 'ability', target: p })

export const runCredit = duringRun

export const sabotage = (n: number): Effect =>
  function* (g) {
    yield* doSabotage(g, n)
  }

export function* expend(g: Game, p: Piece, purpose?: string) {
  spendPower(g, p, 1, purpose)
  if (!p.counters.power) yield* g.trash(p)
}

export const ice = (g: Game) => g.servers.flatMap((s) => s.ice)

export const firstTrash = (g: Game, p: Piece, t?: Piece) => t?.marks.runnerTrash === 1

export const program = (q: Piece) => is(q, 'program')

export const alone = (g: Game, p: Piece) => p.marks.used !== g.serial

export const faced = (g: Game, q: Piece) => {
  const from = q.zone === 'deck' ? q.zone : undefined
  g.move(q, 'other')
  q.zone = 'aside'
  g.report({ kind: 'aside', side: q.owner, from }, 'Set aside ' + q.card.title)
}
