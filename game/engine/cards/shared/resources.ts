import { amounts, resolvePsi } from './events.ts'
import { central } from '../../state.ts'
import type { Definition, Effect, Flow, Game, Option, Piece } from '../../api.ts'
import { duringRun, orderAs, registry } from '../../api.ts'

export const R = 'runner'

export const C = 'corp'

export { central }

export const remote = (server: string) => !central(server)

export const main = (server: string) => server === 'hq' || server === 'rd'

export const server = (g: Game, p: Piece) => g.servers.find((s) => s.id === p.server)

export const threat = (g: Game) => Math.max(g.corp.points, g.runner.points)

export const advanceable = (t: Piece) => t.card.type === 'agenda' || registry[t.id].advanceable

export const own = (g: Game, p: Piece) => g.active === p.owner

export const once = (g: Game, p: Piece) => p.marks.used !== g.serial

export const used = (g: Game, p: Piece) => {
  p.marks.used = g.serial
}

export const attacks = (g: Game, p: Piece) => duringRun(g) && g.run!.server === p.server

export const power = (p: Piece) => p.counters.power || 0

export const credit = (p: Piece) => p.counters.credit || 0

export const increase = (p: Piece, key = 'power', n = 1) => {
  p.counters[key] = (p.counters[key] || 0) + n
}

export const ice = (p: Piece) => p.card.type === 'ice'

export const equipment = (p: Piece) => ['program', 'hardware'].includes(p.card.type)

export const earned: Effect = orderAs('fixed', function* (g, p) {
  increase(p)
})

export const loaded = (n: number, key = 'credit'): Effect =>
  function* (g, p) {
    if (key === 'credit') g.store(p, n - credit(p))
    else p.counters[key] = n
  }

export const trash: Effect = function* (g, p) {
  yield* g.trash(p)
}

const single = (g: Game, p: Piece, label: string, fx: Effect, clicks = 0): Option[] => [
  {
    kind: 'ability',
    label,
    card: p.uid,
    id: p.id,
    ...(clicks && p.owner === R ? { dynamic: 'resource-action' } : {}),
    ...(fx.runTargets && { runTargets: fx.runTargets(g, clicks) }),
    ...(fx.runTargets && clicks > 1 ? { clickCost: clicks } : {}),
    exec: function* () {
      g[p.owner].clicks -= clicks
      yield* fx(g, p)
    },
  },
]

type Filter = (g: Game, p: Piece) => boolean

export function ability(
  label: string,
  fx: Effect,
  clicks = 0,
  when?: Filter,
): NonNullable<Definition['abilities']> {
  return (g, p, side, phase) =>
    p.zone === 'installed' &&
    side === p.owner &&
    (!clicks || (phase === 'action' && g[side].clicks >= clicks)) &&
    (!when || when(g, p))
      ? single(g, p, label, fx, clicks)
      : []
}

type Abilities = NonNullable<Definition['abilities']>

export const both =
  (a: Abilities, b: Abilities): Abilities =>
  (...args) => [...a(...args), ...b(...args)]

export const onStart = (fx: Effect): Definition => ({ when: { turnStart: own }, on: { turnStart: fx } })

export const addPowerOnce: Effect = orderAs((g, p) => once(g, p) ? 'fixed' : 'inert', function* (g, p) {
  if (once(g, p)) {
    used(g, p)
    increase(p)
  }
})

export const fromHere = (_g: Game, p: Piece, t?: Piece) => !!t?.marks['from:' + p.server]

export const startCredit: Effect = orderAs('fixed', function* (g, p) {
  g.store(p, 1)
})

export const gainNine: Effect = function* (g, p) {
  yield* g.trash(p)
  g.gain(R, 9)
}

export function* moveGrid(g: Game, p: Piece, id?: string): Flow {
  const old = server(g, p)
  if (!old || !old.root.includes(p)) return
  const options = g.servers.filter((s) => s !== old)
  const next = id
    ? options.find((t) => t.id === id)
    : options[
        yield* g.choose(
          C,
          'Move ' + p.card.title + '?',
          [...options.map((s) => ({ value: s.id, label: s.label })), { value: 'decline', label: 'Decline' }],
          p,
          'moveUpgrade',
        )
      ]
  if (next) {
    old.root.splice(old.root.indexOf(p), 1)
    next.root.push(p)
    p.server = next.id
    g.log(p.card.title + ' moves to ' + next.label)
    yield* g.emit('moveGrid', p)
  }
}

export function* psi(g: Game, source: Piece, stakes: string, focus?: Piece): Flow<boolean> {
  const prompt = 'Psi game · Secretly spend 0–2₡. ' + stakes
  const bids = amounts(2, '₡')
  const c = yield* g.choose(C, prompt, bids.slice(0, g.money(C) + 1), focus, 'psiBid')
  const r = yield* g.choose(R, prompt, bids.slice(0, g.money(R) + 1), focus, 'psiBid')
  return yield* resolvePsi(g, source, c, r)
}

export const firstVirus = (fx: Effect): Definition => ({
  when: {
    install: (g, p, t) => t?.card.type === 'program' && g.subtype(t, 'virus') && g.flags.installedVirus === 1,
  },
  on: { install: fx },
})

export const thereIsRemote = (g: Game) => g.servers.some((s) => remote(s.id))

export const breachMain = (g: Game) => !!(g.run?.flags['breaching:hq'] || g.run?.flags['breaching:rd'])

export const ownRun = (g: Game, p: Piece) => g.run?.source === p
