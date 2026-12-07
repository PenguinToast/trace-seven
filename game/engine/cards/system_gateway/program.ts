import { ask, after, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { labeled, msg } from '../../messages.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece, Value } from '../../api.ts'
import { toolBreak } from '../../breakers.ts'
import { add, central, click, gain, ownerTurn, source } from '../shared/gateway.ts'
import { derez } from '../shared/rig.ts'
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
  add(p, 'virus')
})

const virusCard = (fx = virus): Definition => ({
  install: fx,
  when: { turnStart: ownerTurn },
  on: { turnStart: fx },
})

const botulus = { kind: 'break', amount: 1, counter: 'virus', cost: 1, target: 'host' } as const
const leech = { kind: 'weaken', amount: 1, counter: 'virus', cost: 1 } as const

export const programCards: Record<string, Definition> = {
  botulus: {
    ai: { discount: botulus },
    ...virusCard(),
    hostIce: true,
    abilities: toolBreak(
      'Break 1 · spend a virus', botulus.amount, '1 virus',
      function* (g, p) {
        add(p, botulus.counter, -botulus.cost)
      },
      (g, p) => g.run?.ice === p.host && p.counters.virus >= botulus.cost,
    ),
  },
  buzzsaw: breaker('code gate', 3, 1, 1, 2),
  cleaver: breaker('barrier', 2, 1, 1, 2),
  fermenter: {
    purgeBefore: { response: (_g, p) => p.counters.virus >= 2 },
    orderText: { turnStart: msg('Place 1 virus counter here.') },
    ...virusCard(),
    abilities: click('Trash · gain twice the virus count', msg('Cash out'), function* (g, p) {
      const n = p.counters.virus || 0
      return yield* follow(g.trash(p), fermenterAbilitiesAfterTrash, { g, p, n })
    }, undefined, { additionalCost: true }),
  },
  leech: {
    ai: { discount: leech },
    smartStop: runnerTiming.canAffectIce,
    iceRemoval: (g, p) => ({ reduction: p.counters.virus || 0 }),
    when: { success: (g) => central(g.run?.server) },
    on: { success: virus },
    abilities: (g, p, s, ph) =>
      s === 'runner' && ph === 'encounter-ice' && p.counters.virus >= leech.cost
        ? [
            {
              kind: 'ability',
              ...labeled(msg('Ice −1 strength · spend a virus')),
              pickVerb: 'Weaken',
              exec: function* () {
                const r = g.run!
                add(p, leech.counter, -leech.cost)
                r.boosts[r.ice!.uid] = (r.boosts[r.ice!.uid] || 0) - leech.amount
              },
            },
          ]
        : [],
  },
  carmen: { ...breaker('sentry', 2, 3), cost: (g) => (g.flags.success ? -2 : 0) },
  marjanah: breaker('barrier', 1, 1, (g) => (g.flags.success ? 1 : 2)),
  tranquilizer: {
    purgeBefore: { 'start-window': (_g, p) => p.counters.virus >= 2 && !!p.host?.rezzed },
    hostIce: true,
    ...virusCard(orderAs(
      (_g, p) => (p.counters.virus || 0) < 2 || !p.host?.rezzed ? 'fixed' : undefined,
      function* (g, p) {
        if (add(p, 'virus') >= 3 && p.host?.rezzed) yield* derez(g, p.host)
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
        return yield* conduitOnRunEndConfirm({ g, p })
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

const fermenterAbilitiesAfterTrash = after('fermenter', 'abilities-after-trash',
  function* ({ g, p, n }: { g: Game; p: Piece; n: number }): Flow {
    yield* gain(n * 2)(g, p)
  })

const conduitOnRunEndConfirm = ask('conduit', 'on-run-end-confirm',
  ({ g, p }: CardContext) => g.yes('runner', msg('Add a virus counter to Conduit? Each counter adds 1 access when you use Conduit to run R&D.'), p),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      const total = add(p, 'virus')
      g.log(L.source('Conduit', L.text('{counter} ({n} total)', { counter: L.msg('+{0}', L.counter(1, 'virus')), n: total })))
    }
  })
