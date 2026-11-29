import { hasPrintedType as is } from '../../pieces.ts'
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

export const extra = (max: number): Effect =>
  function* (g, p) {
    const n = Math.min(max, p.counters.power || 0)
    const choice = yield* g.choose(
      'runner',
      'Spend power counters for extra accesses?',
      Array.from({ length: n + 1 }, (_, i) => ({ value: i, label: i ? 'Spend ' + i : 'None' })),
      p,
    )
    p.counters.power -= choice
    g.run!.extra += choice
    if (choice && p.card.type === 'hardware') yield* g.emit('usedHardware', p)
  }

export const hostedIce = (g: Game, p: Piece, t?: Piece) => p.host === t

export const click =
  (label: string, fx: Effect, ok = (g: Game, p: Piece) => true): NonNullable<Definition['abilities']> =>
  (g, p, s, phase) =>
    s === 'runner' && phase === 'action' && g.runner.clicks > 0 && ok(g, p)
      ? [
          {
            kind: 'ability',
            label,
            ...(fx.runTargets && { runTargets: fx.runTargets(g, 1) }),
            exec: function* () {
              g.runner.clicks--
              yield* fx(g, p)
            },
          },
        ]
      : []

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
  g.fund('runner', n, stealth ? 'stealth' : 'ability', p)

export const runCredit = duringRun

export const sabotage = (n: number): Effect =>
  function* (g) {
    yield* doSabotage(g, n)
  }

export const expend: Effect = function* (g, p) {
  if (--p.counters.power === 0) yield* g.trash(p)
}

export const ice = (g: Game) => g.servers.flatMap((s) => s.ice)

export const swap = (g: Game, p: Piece, q: Piece) => {
  if (q.host) {
    const list = g.servers.find((s) => s.id === p.server)!.ice
    list[list.indexOf(p)] = q
    g.corp.other[g.corp.other.indexOf(q)] = p
    p.host = q.host
    q.host = undefined
    q.server = p.server
    p.server = undefined
    g.log('Runner swaps a piece of ice with hosted ice')
    return
  }
  const a = g.servers.find((s) => s.id === p.server)!,
    b = g.servers.find((s) => s.id === q.server)!
  const i = a.ice.indexOf(p),
    j = b.ice.indexOf(q)
  a.ice[i] = q
  b.ice[j] = p
  q.server = a.id
  p.server = b.id
  g.log('Runner swaps ice between ' + a.label + ' and ' + b.label)
}

export const firstTrash = (g: Game, p: Piece, t?: Piece) => t?.marks.runnerTrash === 1

export const program = (q: Piece) => is(q, 'program')

export const alone = (g: Game, p: Piece) => p.marks.used !== g.serial

export const faced = (g: Game, q: Piece) => {
  g.move(q, 'other')
  q.zone = 'aside'
  g.report({ kind: 'aside', side: q.owner }, 'Set aside ' + q.card.title)
}
