import { ask, after, follow } from '../../effects.ts'
import { creditMessage, labeled, msg, type Message } from '../../messages.ts'
import { printed } from '../../pieces.ts'
import { risk } from '../../encounterData.ts'
export { central } from '../../state.ts'
import { duringRun, orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, OrderHint, Piece } from '../../api.ts'
import { agendaGainOrder } from './extras.ts'
import { click as clickAction } from './click.ts'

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

export { once } from '../../turnLimits.ts'

export const click = (
  label: string, badge: Message, fx: Effect, allowed?: (g: Game, p: Piece) => boolean, cost?: { additionalCost: true },
) => clickAction(label, badge, fx, allowed, { markUsed: true, ...cost })

export const take = (n: number, empty = false): Effect =>
  orderAs((g, p) => empty && (p.counters.credit || 0) <= n ? undefined : gainOrder(g, p), function* (g, p) {
    const amount = Math.min(n, p.counters.credit || 0)
    g.store(p, -amount)
    return yield* follow(gain(amount)(g, p), sharedTakeResolveAfterGainamount, { g, p, empty })
  })

export const load = (n: number): Effect =>
  orderAs('fixed', function* (g, p) {
    g.store(p, n)
  })

export const opMoney = (n: number): Definition => ({ play: gain(n) })

export function trashRunner(id: string, types: string[], optional = false): Effect {
  const matches = (p: Piece) => types.includes(printed(p)?.type ?? '')
  const target = ask(id, 'trash-runner-card', ({ g, p }: CardContext) =>
    g.pick('corp', msg('Trash an installed Runner card'), g.rig.filter(matches), optional, p, { purpose: 'trash' }),
    sharedTrashRunnerResolveAfterPick)
  return orderAs(g => g.rig.some(matches) ? undefined : optional ? 'unavailable' : 'noTargets', risk({ trash: true }, function* (g, p) {
    return yield* target({ g, p })
  }))
}

export const tagUnless = (cost: number): Effect =>
  risk({ tag: true }, function* (g, p) {
    if (g.money('runner') < cost) return yield* g.tag(1)
    return yield* avoidTagChoice({ g, p, cost })
  })

const avoidTagChoice = ask('tagUnless', 'choice-payment',
  ({ g, p, cost }: { g: Game; p: Piece; cost: number }) => g.choose(
    'runner',
    msg('Avoid {0} tag?', 1),
    [
      { value: 'take-tag', ...labeled(msg('Take 1 tag')), subEffect: { tag: true } },
      { value: 'pay', ...labeled(msg('Pay {0}', creditMessage(cost))), creditCost: cost },
    ],
    p,
    'mode',
  ),
  function* ({ g, cost }, pay): Flow {
    if (pay) return yield* g.fund('runner', cost, { reason: 'avoidTag' })
    return yield* g.tag(1)
  })

const sharedTakeResolveAfterGainamount = after('shared-take', 'resolve-after-gainamount',
  function* ({ g, p, empty }: { g: Game; p: Piece; empty: boolean }): Flow {
    if (empty && !p.counters.credit) yield* g.trash(p)
  })

const sharedTrashRunnerResolveAfterPick = after('shared-trashRunner', 'resolve-after-pick',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    if (t) yield* g.trash(t)
  })
