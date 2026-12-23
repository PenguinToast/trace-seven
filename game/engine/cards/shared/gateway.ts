import { hostedCredits } from './hostedCredits.ts'
import { gainCredits, payCredits, type ActionTerms } from '../../actionTerms.ts'
import { publicCondition } from '../../publicQuestion.ts'
import { reply, ask } from '../../effects.ts'
import { opaque, joinMessages, labeled, msg, type Message } from '../../messages.ts'
import { printed } from '../../pieces.ts'
import { risk } from '../../encounterData.ts'
export { central } from '../../state.ts'
import { duringRun, orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, OrderHint, Piece } from '../../api.ts'
import { agendaGainOrder } from './extras.ts'
import type { Requirement } from '../../activated.ts'
import { click as clickAction } from './click.ts'
import { publicQuote, type AbilityLabel } from './abilityDisplay.ts'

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

// Still quote the last installment when a trash reaction makes its order
// significant. Only campaignOrder decides what Smart can resolve together.
export function campaignText(installment: number, afterTrash?: Message) {
  return { turnStart: (_g: Game, p: Piece) => {
    const left = p.counters.credit
    if (left > installment) return msg('Gain {0}₡.', installment)
    return joinMessages([msg('{0}₡', opaque('+' + left)), msg('Trash this card'), ...(afterTrash ? [afterTrash] : [])])
  } }
}

export const gain = (n: number): Effect =>
  orderAs(gainOrder, risk({ credit: true }, function* (g, p) {
    if (p.owner === 'corp') yield* g.gainFrom(p, n)
    else g.gain(p.owner, n)
  }))

export const incomeFrom = (amount: number) => ({ terms: gainCredits(amount), apply: gain(amount) })

export const tag: Effect = risk({ tag: true }, function* (g) {
  yield* g.tag(1)
})

export const ice = (g: Game) => g.servers.flatMap((s) => s.ice)

const opponentTurn = (g: Game, p: Piece) => g.active !== p.owner

export const ownerTurn = publicCondition((g: Game, p: Piece) => !opponentTurn(g, p))

export const attacked = publicCondition((g: Game, p: Piece) => duringRun(g) && !g.run!.ended && g.run!.server === p.server)

export const source = (g: Game, p: Piece) => g.run?.source === p

export const add = (p: Piece, key: string, n = 1) => (p.counters[key] = (p.counters[key] || 0) + n)

export { once } from '../../turnLimits.ts'

export const click = (
  label: AbilityLabel, badge: Message | undefined, fx: Effect, need?: Requirement, cost?: { additionalCost: true },
) => clickAction(label, badge, fx, need, { markUsed: true, ...cost })

export const take = (n: number, empty = false): Effect =>
  orderAs((g, p) => empty && (p.counters.credit || 0) <= n ? undefined : gainOrder(g, p),
    (g, p) => hostedCredits(g, p, { kind: empty ? 'installment' : 'reserve', amount: n }))

export function takeByClick(n: number, need?: Requirement) {
  const payout = (amount: number): ActionTerms => ({
    effect: msg('Take {0}₡', amount), detail: msg('Trashed when empty'), creditGain: true,
  })
  const quote = publicQuote((_g, p) => payout(Math.min(n, p.counters.credit || 0)), payout(n))
  return click(quote, undefined, take(n, true), need)
}

export const load = (n: number, action?: 'install' | 'rez' | 'click'): Effect =>
  orderAs('fixed', function* (g, p) {
    g.store(p, n, action)
  })

export const loadByClick = (n: number, detail?: Message) =>
  click({ effect: msg('Place {0}₡', n), stores: 'credit', ...(detail && { detail }) }, undefined, load(n, 'click'))

export const gainByClick = (n: number) => {
  const income = incomeFrom(n)
  return click(income.terms, undefined, income.apply)
}

export const opClicks = (n: number): Definition => ({
  ai: { gainClicks: n }, play: function* (g, p) { g.changeClicks(p.owner, n, p) },
})
export const opMoney = (n: number): Definition => ({ ai: { refill: { credits: n } }, play: gain(n) })

export function trashRunner(id: string, types: string[], optional = false): Effect {
  const matches = (p: Piece) => types.includes(printed(p)?.type ?? '')
  const target = ask({ card: id, choose: 'trash-runner-card' }, ({ g, p }: CardContext) =>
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

const avoidTagChoice = ask({ choose: 'pay-to-avoid-tag' },
  ({ g, p, cost }: { g: Game; p: Piece; cost: number }) => g.choose(
    'runner',
    msg('Avoid {0} tag?', 1),
    [
      { value: 'take-tag', ...labeled(msg('Take 1 tag')), subEffect: { tag: true } },
      { value: 'pay', ...payCredits(cost), creditCost: cost },
    ],
    p,
    'mode',
  ),
  function* ({ g, cost }, pay): Flow {
    if (pay) return yield* g.fund('runner', cost, { reason: 'avoidTag' })
    return yield* g.tag(1)
  })

const sharedTrashRunnerResolveAfterPick = reply(
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    if (t) yield* g.trash(t)
  })
