import { publicQuote } from '../shared/abilityDisplay.ts'
import { needHostIce, needIce } from '../../breakRequirements.ts'
import { activated, needCounter } from '../../activated.ts'
import { addCounters } from '../shared/counters.ts'
import { trashSelf } from '../shared/abilityRules.ts'
import { gainCredits } from '../../actionTerms.ts'
import { ask, cardRule } from '../../effects.ts'
import { msg } from '../../messages.ts'
import { counter } from '../../logMessages.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece, Value } from '../../api.ts'
import { toolBreak } from '../../breakers.ts'
import { add, central, click, ownerTurn, source } from '../shared/gateway.ts'
import { derez } from '../shared/rig.ts'
import { weakenIceOffer } from '../shared/ice.ts'
import { runAt } from '../shared/runs.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'

const breakers = (g: Game) => g.rig.filter((t) => t.card.subtypes.includes('icebreaker')).length

const breaker = (
  type: string,
  pumpCost: number,
  pump: number | Value,
  breakCost: number | Value = 1,
  breaks = 1,
  onBreak?: Effect,
): Definition => ({ breaker: { type, pumpCost, pump, breakCost, breaks, onBreak } })

const virus: Effect = orderAs('fixed', function* (g, p) {
  addCounters(g, p, 'virus')
})

const virusCard = (fx = virus): Definition => ({
  install: fx,
  when: { turnStart: ownerTurn },
  on: { turnStart: fx },
})

const botulus = { kind: 'break', amount: 1, counter: 'virus', cost: 1, target: 'host' } as const
const leech = { kind: 'weaken', amount: 1, counter: 'virus', cost: 1 } as const
const fermenter = { growth: 1, cashPerCounter: 2 }
const fermenterPayout = (p: Piece) => (p.counters.virus || 0) * fermenter.cashPerCounter
const tranquilizer = { growth: 1, derezAt: 3 }

const leechOffer = weakenIceOffer(leech.amount, counter(leech.cost, leech.counter))

export const programCards: Record<string, Definition> = {
  botulus: {
    counterBreak: botulus,
    ai: { discount: botulus, virus: { growth: 1 } },
    ...virusCard(),
    hostIce: true,
    abilities: toolBreak(
      'Break 1 · spend a virus', botulus.amount, '1 virus',
      function* (g, p) {
        g.spendBreakCounter(p, botulus.counter, botulus.cost)
      },
      { target: needHostIce, cost: (_g, p) => needCounter(p, 'virus', botulus.cost) },
    ),
  },
  buzzsaw: breaker('code gate', 3, 1, 1, 2),
  cleaver: breaker('barrier', 2, 1, 1, 2),
  fermenter: {
    ai: { virus: fermenter },
    purgeBefore: { response: (_g, p) => p.counters.virus >= 2 },
    orderText: { turnStart: msg('Place 1 virus counter here.') },
    ...virusCard(),
    abilities: click(
      publicQuote((_g, p) => ({ ...gainCredits(fermenterPayout(p)), cost: trashSelf.cost })),
      msg('Cash out'),
      function* (g, p) {
        return yield* fermenterRule.resolve({ g, amount: fermenterPayout(p) }, trashSelf.pay(g, p))
      },
      undefined, { additionalCost: true },
    ),
  },
  leech: {
    quickAbility: { repeat: true, spend: { type: leech.counter, count: leech.cost } },
    ai: { discount: leech },
    smartStop: runnerTiming.canAffectIce,
    iceRemoval: (g, p) => ({ reduction: p.counters.virus || 0 }),
    when: { success: (g) => central(g.run?.server) },
    on: { success: virus },
    abilities: activated({
      terms: leechOffer.terms,
      need: (g, p, _s, phase) => needIce(g, phase) ?? needCounter(p, 'virus', leech.cost),
    }, (g, p) => [
      {
        kind: 'ability',
        ...leechOffer,
        pickVerb: 'Weaken',
        exec: function* () {
          const r = g.run!
          add(p, leech.counter, -leech.cost)
          r.boosts[r.ice!.uid] = (r.boosts[r.ice!.uid] || 0) - leech.amount
        },
      },
    ]),
  },
  carmen: { ...breaker('sentry', 2, 3), cost: (g) => (g.flags.success ? -2 : 0) },
  marjanah: breaker('barrier', 1, 1, (g) => (g.flags.success ? 1 : 2)),
  tranquilizer: {
    ai: { virus: tranquilizer },
    purgeBefore: { 'start-window': (_g, p) => p.counters.virus >= tranquilizer.derezAt - 1 && !!p.host?.rezzed },
    hostIce: true,
    ...virusCard(orderAs(
      (_g, p) => (p.counters.virus || 0) < tranquilizer.derezAt - 1 || !p.host?.rezzed ? 'fixed' : undefined,
      function* (g, p) {
        if (addCounters(g, p, 'virus') >= tranquilizer.derezAt && p.host?.rezzed) yield* derez(g, p.host)
      },
    )),
  },
  conduit: {
    ai: { access: { server: 'rd', when: 'source', cards: { counter: 'virus' } } },
    accessBonus: (g, p, { success, server }) =>
      success && server === 'rd' && source(g, p) ? p.counters.virus || 0 : 0,
    abilities: click('Run R&D · extra access per virus', msg('Run R&D'), runAt('rd')),
    mod: {
      access: (g, p) =>
        source(g, p) && g.run!.successful && g.run!.flags['breaching:rd'] ? p.counters.virus || 0 : 0,
    },
    when: { runEnd: (g) => !!g.run?.successful && g.run.server === 'rd' },
    on: {
      runEnd: function* (g, p) {
        return yield* conduitCounter({ g, p })
      },
    },
  },
  echelon: { ...breaker('sentry', 3, 2), strength: breakers },
  unity: breaker('code gate', 1, breakers),
  mayfly: {
    ...breaker('all', 1, 1, 1, 1, function* (g, p) {
      g.run!.flags[p.uid] = 1
    }),
    when: { runEnd: (g, p) => !!g.run!.flags[p.uid] },
    on: {
      runEnd: function* (g, p) {
        yield* g.trash(p)
      },
    },
  },
}

const fermenterRule = cardRule('fermenter', function* ({ g, amount }: { g: Game; amount: number }): Flow {
  g.gain('runner', amount)
}, child => child.trash)

const conduitCounter = ask({ card: 'conduit', choose: 'add-virus-counter' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Add a virus counter to Conduit? Each counter adds 1 access when you use Conduit to run R&D.'), p),
  function* ({ g, p }, answer): Flow {
    if (answer) addCounters(g, p, 'virus')
  })
