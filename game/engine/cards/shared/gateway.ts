import { creditText, printed } from '../../pieces.ts'
import { risk } from '../../encounterData.ts'
export { central } from '../../state.ts'
import { duringRun, orderAs, type Definition, type Effect, type Game, type OrderHint, type Piece } from '../../api.ts'
import { agendaGainOrder } from './extras.ts'

const gainOrder = (g: Game, p: Piece) =>
  p.card.type === 'agenda' || p.card.type === 'operation' ? agendaGainOrder(g) : 'fixed'

// Turn-start income that trashes its own source on the last installment.
export function campaignOrder(installment: number, finalDraw = false): OrderHint {
  return (g, p) => {
    if (p.counters.credit > installment) return { income: installment }
    if (g.hosted(p).length || g.observes('trash')) return
    if (finalDraw) {
      if (g.observes('beforeDraw', g.corp.identity) || g.observes('draw', g.corp.identity)) return
      // Budget for every copy still due to draw, without looking at R&D.
      const copies = g.activeCards('corp').filter(t => t.id === p.id && t.counters.credit <= installment)
      if (g.corp.deck.length < copies.length) return
    }
    return 'finalPayout'
  }
}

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
            ...(exec.runTargets && { runTargets: exec.runTargets(g, 1) }),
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

export const opMoney = (n: number): Definition => ({ play: gain(n) })

export function trashRunner(types: string[], optional = false): Effect {
  const matches = (p: Piece) => types.includes(printed(p)?.type ?? '')
  return orderAs(g => g.rig.some(matches) ? undefined : optional ? 'unavailable' : 'noTargets', risk({ trash: true }, function* (g, p) {
    const t = yield* g.pick(
      'corp',
      'Trash an installed Runner card',
      g.rig.filter(matches),
      optional,
      p,
      { purpose: 'trash' },
    )
    if (t) yield* g.trash(t)
  }))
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
