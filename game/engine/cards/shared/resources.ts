import { addCounters, setCounters } from './counters.ts'
import { publicCondition, publicQuestion } from '../../publicQuestion.ts'
import { cardName, labeled, msg, serverName } from '../../messages.ts'
import { abilityOffer, type ActionTerms, type OfferLabel } from '../../actionTerms.ts'
import { trashSelf } from './abilityRules.ts'
import * as L from '../../logMessages.ts'
import { risk } from '../../encounterData.ts'
import { central } from '../../state.ts'
import { abilityMode, duringRun, orderAs, registry } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Option, Piece } from '../../api.ts'
import { once, turnLimit } from '../../turnLimits.ts'

export const R = 'runner'

export const C = 'corp'

export { central }

export const remote = (server: string) => !central(server)

export const main = (server: string) => server === 'hq' || server === 'rd'

export const server = (g: Game, p: Piece) => g.servers.find((s) => s.id === p.server)

export const threat = (g: Game) => Math.max(g.corp.points, g.runner.points)

export const advanceable = (t: Piece) => t.card.type === 'agenda' || registry[t.id].advanceable

export const own = publicCondition((g: Game, p: Piece) => g.active === p.owner)

export { once }

export const used = (g: Game, p: Piece) => {
  p.marks.used = g.serial
}

export const attacks = publicCondition((g: Game, p: Piece) => duringRun(g) && g.run!.server === p.server)

export const power = (p: Piece) => p.counters.power || 0

export const credit = (p: Piece) => p.counters.credit || 0

export const increase = (p: Piece, key = 'power', n = 1) => {
  p.counters[key] = (p.counters[key] || 0) + n
}

export const ice = (p: Piece) => p.card.type === 'ice'

export const equipment = (p: Pick<Piece, 'card'>) => ['program', 'hardware'].includes(p.card.type)

export const earned: Effect = orderAs('fixed', function* (g, p) {
  addCounters(g, p, 'power')
})

export const loaded = (n: number, key = 'credit'): Effect =>
  orderAs('fixed', function* (g, p) {
    if (key === 'credit') g.store(p, n - credit(p), 'install')
    else if (key === 'power' && !n) setCounters(g, p, key, n)
    else p.counters[key] = n
  })

export const trash: Effect = risk({ selfTrash: true }, function* (g, p) {
  yield* g.trash(p)
})

const single = (g: Game, p: Piece, label: OfferLabel, fx: Effect, clicks = 0): Option[] => [
  {
    kind: 'ability',
    ...abilityOffer(label, clicks),
    card: p.uid,
    id: p.id,
    ...(clicks && p.owner === R ? { dynamic: 'resource-action' } : {}),
    ...(fx.runTargets && { runTargets: fx.runTargets(g, clicks) }),
    ...(fx.runTargets && clicks > 1 ? { clickCost: clicks } : {}),
    exec: function* () {
      g.spendClicks(p.owner, clicks, p)
      yield* fx(g, p)
    },
  },
]

type Filter = (g: Game, p: Piece) => boolean

export function ability(
  label: OfferLabel | ((g: Game, p: Piece) => OfferLabel),
  fx: Effect,
  clicks = 0,
  when?: Filter,
): NonNullable<Definition['abilities']> {
  return (g, p, side, phase) =>
    p.zone === 'installed' &&
    side === p.owner &&
    (!clicks || (phase === 'action' && g[side].clicks >= clicks)) &&
    (!when || when(g, p))
      ? single(g, p, typeof label === 'function' ? label(g, p) : label, fx, clicks)
      : []
}

type Abilities = NonNullable<Definition['abilities']>

// Keep the chosen mode in the printed rule's progress while trash reactions
// resolve. The rule retains the source only when its effect needs it.
export function trashMode<M extends string>(
  mode: M, terms: ActionTerms, resolve: (state: CardContext & { ability: M }, payment: Flow) => Flow,
  clicks = 0, when?: Filter,
) {
  return abilityMode(mode, ability({ ...terms, cost: trashSelf.cost },
    (g, p) => resolve({ ability: mode, g, p }, trashSelf.pay(g, p)), clicks, when))
}

export const both =
  (a: Abilities, b: Abilities): Abilities =>
  (...args) => [...a(...args), ...b(...args)]

export const onStart = (fx: Effect): Definition => ({ when: { turnStart: own }, on: { turnStart: fx } })

export const addPowerOnce: Effect = orderAs((g, p) => once(g, p) ? 'fixed' : 'inert', function* (g, p) {
  if (once(g, p)) {
    used(g, p)
    addCounters(g, p, 'power')
  }
})

export const fromHere = (_g: Game, p: Piece, t?: Piece) => !!t?.marks['from:' + p.server]

export const startCredit: Effect = orderAs('fixed', function* (g, p) {
  g.store(p, 1)
})

export function* moveGrid(g: Game, p: Piece, id?: string): Flow {
  if (!id) return yield* chooseGridMove(g, p)
  if (inRoot(g, p)) return yield* moveTo({ g, p }, gridSites(g, p).findIndex(t => t.id === id))
}

type GridMove = CardContext
const gridSites = (g: Game, p: Piece) => g.servers.filter(s => s.id !== p.server)
const inRoot = (g: Game, p: Piece) => !!server(g, p)?.root.includes(p)
function* moveTo({ g, p }: GridMove, index: number): Flow {
  const old = server(g, p)!
  const next = gridSites(g, p)[index]
  if (next) {
    old.root.splice(old.root.indexOf(p), 1)
    next.root.push(p)
    p.server = next.id
    g.logBoard({ kind: 'move', uid: p.uid }, L.line(p.owner, 'other', L.text('{card} moves to {server}', { card: L.card(p), server: L.server(next) })))
    yield* g.emit('moveGrid', p)
  }
}

export const firstVirus = (label: string, fx: Effect): Definition => ({
  turnLimits: [turnLimit(label, g => g.flags.installedVirus)],
  when: {
    install: (g, p, t) => t?.card.type === 'program' && g.subtype(t, 'virus') && g.flags.installedVirus === 1,
  },
  on: { install: fx },
})

export const thereIsRemote = (g: Game) => g.servers.some((s) => remote(s.id))

export const breachMain = (g: Game) => !!(g.run?.flags['breaching:hq'] || g.run?.flags['breaching:rd'])

export const ownRun = (g: Game, p: Piece) => g.run?.source === p

function gridChoices({ g, p }: GridMove) {
  return g.choose(
    C,
    msg('Move {0}?', cardName(p)),
    [...gridSites(g, p).map((s) => ({ value: s.id, ...labeled(serverName(s.label)) })), { value: 'decline', ...labeled(msg('Decline')) }],
    p,
    'moveUpgrade',
  )
}

export const chooseGridMove = publicQuestion({ choose: 'move-grid' }, {
  canAsk: inRoot,
  order: g => g.observes('moveGrid') ? undefined : 'moveGrid',
  offer: gridChoices,
  resolve: moveTo,
})
