import { creditText } from '../../pieces.ts'
import { risk } from '../../encounterData.ts'
export { central } from '../../state.ts'
import { duringRun, orderAs, type Definition, type Effect, type Game, type Piece } from '../../api.ts'
import { agendaGainOrder } from './extras.ts'

const gainOrder = (g: Game, p: Piece) =>
  p.card.type === 'agenda' || p.card.type === 'operation' ? agendaGainOrder(g) : 'fixed'

export const gain = (n: number): Effect =>
  orderAs(gainOrder, risk({ credit: true }, function* (g, p) {
    g.log(p.card.title + ' · gain ' + creditText(n))
    if (p.owner === 'corp') yield* g.gainFrom(p, n)
    else g.gain(p.owner, n)
  }))

export const tag: Effect = risk({ tag: true }, function* (g) {
  yield* g.tag(1)
})

export const ice = (g: Game) => g.servers.flatMap((s) => s.ice)

const opponentTurn = (g: Game, p: Piece) => g.active !== p.owner

export const ownerTurn = (g: Game, p: Piece) => !opponentTurn(g, p)

export const attacked = (g: Game, p: Piece) => duringRun(g) && !g.run!.ended && g.run!.server === p.server

export const source = (g: Game, p: Piece) => g.run?.source === p

export const add = (p: Piece, key: string, n = 1) => (p.counters[key] = (p.counters[key] || 0) + n)

export const once = (g: Game, p: Piece) => p.marks.used !== g.serial

export const click =
  (label: string, exec: Effect, allowed = (g: Game, p: Piece) => true): Definition['abilities'] =>
  (g, p, side, phase) =>
    phase === 'action' && side === p.owner && g[side].clicks > 0 && allowed(g, p)
      ? [
          {
            kind: 'ability',
            label,
            exec: function* () {
              g[side].clicks--
              p.marks.used = g.serial
              yield* exec(g, p)
            },
          },
        ]
      : []

export const take = (n: number, empty = false): Effect =>
  orderAs((g, p) => empty && (p.counters.credit || 0) <= n ? undefined : gainOrder(g, p), function* (g, p) {
    const amount = Math.min(n, p.counters.credit || 0)
    g.store(p, -amount)
    yield* gain(amount)(g, p)
    if (empty && !p.counters.credit) yield* g.trash(p)
  })

export const load = (n: number): Effect =>
  orderAs('fixed', function* (g, p) {
    g.store(p, n)
  })

export const trashPair: Effect = function* (g, p) {
  const side = p.owner,
    label = side === 'corp' ? 'Trash from HQ' : 'Trash from grip'
  const hand = g[side].hand
  const first = (yield* g.pick(side, label, hand, false, p, { purpose: 'trash' }))!
  const second = (yield* g.pick(
    side,
    label,
    hand.filter((t) => t !== first),
    false,
    p,
    { purpose: 'trash' },
  ))!
  yield* g.trashMany([first, second], side)
}

export const runEvent = (ids?: string[], bonus = 0): Effect =>
  function* (g, p) {
    const sites = g.servers.filter((s) => !ids || ids.includes(s.id))
    const i = yield* g.choose(
      'runner',
      'Choose a server to run',
      sites.map((s) => ({ value: s.id, label: s.label })),
      p,
      'run',
    )
    if (bonus) g.store(p, bonus)
    const flags = Object.fromEntries(sites.map((s) => ['eligible:' + s.id, 1]))
    yield* g.makeRun(sites[i].id, p, { flags })
  }

export const opMoney = (n: number): Definition => ({ play: gain(n) })

export const trashRunner = (types: string[], optional = false): Effect =>
  orderAs(g => g.rig.some(q => !q.faceup || types.includes(q.card.type)) ? undefined : 'noTargets', risk({ trash: true }, function* (g, p) {
    const t = yield* g.pick(
      'corp',
      'Trash an installed Runner card',
      g.rig.filter((q) => types.includes(q.card.type)),
      optional,
      p,
      { purpose: 'trash' },
    )
    if (t) yield* g.trash(t)
  }))

export const toDeck = (zone: 'hand' | 'discard', max: number, optional = true): Effect =>
  function* (g, p) {
    for (let n = 0; n < max; n++) {
      const t = yield* g.pick(
        'corp',
        'Shuffle a card from ' + (zone === 'hand' ? 'HQ' : 'Archives') + ' into R&D?',
        g.corp[zone],
        optional,
        p,
        { purpose: 'recycle' },
      )
      if (!t) break
      g.move(t, 'deck')
    }
    g.shuffle('corp')
    g.report({ kind: 'shuffle', side: 'corp' }, 'Corp shuffles R&D')
  }

export const tagUnless = (cost: number): Effect =>
  risk({ tag: true }, function* (g, p) {
    if (
      g.money('runner') >= cost &&
      (yield* g.choose(
        'runner',
        'Avoid 1 tag?',
        [
          { value: 'take-tag', label: 'Take 1 tag', subEffect: { tag: true } },
          { value: 'pay', label: 'Pay ' + creditText(cost), creditCost: cost },
        ],
        p,
        'mode',
      ))
    )
      yield* g.fund('runner', cost)
    else yield* g.tag(1)
  })
