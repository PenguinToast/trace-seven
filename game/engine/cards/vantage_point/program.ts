import { needCredits } from '../../requirements.ts'
import { needUnused, needHosted } from '../../activated.ts'
import { choiceLabels } from '../modeLabels.ts'
import { programRunEffects } from '../../gameplayMessages.ts'
import { trashSelf } from '../shared/abilityRules.ts'
import { publicCondition, publicQuestion } from '../../publicQuestion.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { labeled, msg } from '../../messages.ts'
import { lampadesTrash } from './text.ts'
import { turnLimit } from '../../turnLimits.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { breaker, stealthPump, swapIce } from '../shared/ice.ts'
import { at, click, earn, ice, money, paid, pay, place, turn } from '../shared/rig.ts'
import { runAt } from '../shared/runs.ts'
import { redirectRun } from '../../run.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'

const hostDrawLimit = 4
const turnHand: Effect = orderAs(
  (g, p) => g.hosted(p).length >= hostDrawLimit || !g.runner.hand.length ? 'unavailable' : 'soloChoice',
  function* (g, p) {
    if (g.hosted(p).length >= hostDrawLimit) return
    return yield* readWriteHost({ g, p })
  },
)

export const programCards: Record<string, Definition> = {
  corsair: {
    smartStop: runnerTiming.canAffectIce,
    iceRemoval: (g, p, ice) => ({
      stealthReduction: g.subtype(ice, 'barrier') ? 3 * g.money('runner', 'stealth', p) : 0,
    }),
    pumpBenefit: (g, p, ice) => !!ice && g.strength(ice) > 0,
    pumpTarget: () => false,
    ...breaker('barrier', 1, 1, 0, 0),
    ...stealthPump('barrier', -3),
  },
  lampades: {
    stealthCost: true,
    install: place(3),
    accessAbilities: (g, p, t) => {
      const cost = t.card.cost
      return cost !== null && p.counters.power > 0 && money(g, p, true) >= cost
        ? [
            {
              kind: 'choice',
              creditCost: cost,
              ...lampadesTrash(cost),
              exec: function* () {
                return yield* lampadesRule.resolve({ g, p, cost, t }, g.fund('runner', cost, { purpose: 'stealth', target: p, receipt: 'included' }))
              },
            },
          ]
        : []
    },
  },
  baker: {
    stealthCost: true,
    turnLimits: [turnLimit('Archives run')],
    approachTargets: (g, p) => at('archives')(g) && money(g, p, true) > 0 ? ['archives', 'hq', 'rd'] : undefined,
    abilities: click(
      { effect: msg('Run Archives'), cue: 'run', detail: programRunEffects.baker },
      msg('Run Archives'),
      runAt('archives', function (g, p) { p.marks.used = g.serial }, { useSource: 1 }),
      (g, p) => needUnused(g, p) ?? needCredits(g.runFee('archives'), g.money('runner')),
    ),
    when: { beforeApproach: publicCondition((g, p) => g.run?.source === p && at('archives')(g) && money(g, p, true) > 0) },
    on: {
      beforeApproach: publicQuestion({ card: 'baker', choose: 'redirect-server' }, {
        offer: bakerChoices,
        resolve: function* ({ g, p }, i): Flow {
          if (i) {
            return yield* bakerRule.resolve({ g, server: i === 1 ? 'hq' : 'rd' }, pay(g, p, 1, true))
          }
        },
      }),
    },
  },
  read_write_share: {
    hosts: { side: 'runner', installed: false, face: 'down', limit: hostDrawLimit },
    ai: { hostDrawLimit },
    smartStop: runnerTiming.beforeStackDraw,
    readsStackAtTurnStart: (g, p) => !!g.runner.hand.length && g.hosted(p).length < hostDrawLimit,

    install: turnHand,
    ...turn(turnHand),
    abilities: paid(
      { effect: msg('Shuffle hosted cards into the stack'), cost: trashSelf.cost },
      function* (g, p) {
        const hostedCards = g.hosted(p)
        for (const q of hostedCards) {
          q.host = undefined
          q.zone = 'aside'
        }
        return yield* readWriteShareRule.resolve({ g, p, hostedCards }, trashSelf.pay(g, p))
      },
      (g, p) => needHosted(g, p),
    ),
  },
  sipa: {
    turnLimits: [turnLimit('Ice swap', g => g.flags.breakOuter)],
    when: {
      passIce: (g, p, t) => {
        const s = g.servers.find((s) => s.id === t?.server)
        return !!s && s.ice.at(-1) === t && !!g.run?.flags.lastFullyBroken && g.flags.breakOuter === 1
      },
    },
    on: {
      passIce: orderAs((g, _p, t) => ice(g).some(q => q !== t) ? undefined : 'unavailable', function* (g, p, t) {
        return yield* sipaSwap({ g, p, t })
      }),
    },
  },
  stowaway: {
    hostIce: true,
    when: { success: (g, p) => g.run?.server === p.host?.server },
    on: { success: earn(2) },
  },
}

const readWriteHost = ask({ card: 'read_write_share', choose: 'host-card-from-grip' },
  ({ g, p }: CardContext) => g.pick('runner', msg('Host a card facedown to draw 1'), g.runner.hand, true, p, {
    purpose: 'host', declineLabel: 'Skip draw',
  }),
  function* ({ g, p }, q): Flow {
    if (q) {
      g.host(p, q, false)
      yield* g.draw('runner', 1)
    }
  })

const lampadesRule = cardRule('lampades', function* ({ g, p, cost, t }: { g: Game; p: Piece; cost: number | null; t: Piece }): Flow {
    p.counters.power--
    const counter = L.counter(1, 'power')
    const entry = g.logBoard({ kind: 'counter', uid: p.uid, counter: 'power', amount: -1 }, L.runner(cost ? L.text('Runner spends {counter} and {credits}', { counter, credits: L.credits(cost, true) })
      : L.text('Runner spends {counter}', { counter }), L.card(p)))
    if (cost) g.claimPayment(entry)
    yield* g.trash(t, true)
  }, { owns: child => child.pays('runner', child.source, undefined, 'stealth'),
    allows: (child, state) => state.cost !== null && child.pays('runner', state.p, state.cost, 'stealth') })

function bakerChoices({ g, p }: CardContext) {
  return g.choose(
    'runner',
    msg('Pay 1 stealth credit to redirect the run past the ice on HQ or R&D?'),
    [
      { value: 'archives', mode: 'stay', ...labeled(choiceLabels.baker.stay) },
      { value: 'hq', ...labeled(msg('HQ')) },
      { value: 'rd', ...labeled(msg('R&D')) },
    ],
    p,
    'targetServer',
  )
}

const readWriteShareRule = cardRule('read_write_share', function* ({ g, p, hostedCards }: { g: Game; p: Piece; hostedCards: Piece[] }): Flow {
    g.logBoard(hostedCards.map(q => ({ kind: 'move', uid: q.uid })), L.runner(L.text(hostedCards.length === 1 ? '{card} shuffled {n} hosted card into the stack'
      : '{card} shuffled {n} hosted cards into the stack', { card: L.card(p), n: hostedCards.length })))
    for (const q of hostedCards) g.move(q, 'deck', q.owner, 'hostedShuffle')
    g.shuffle('runner')
  }, child => child.trash)

const sipaSwap = ask({ card: 'sipa', choose: 'swap-with-outermost-ice' },
  ({ g, p, t }: { g: Game; p: Piece; t: Piece | undefined }) => g.pick(
    'runner',
    msg('Swap the outermost ice with another ice'),
    ice(g).filter((q) => q !== t),
    true,
    p,
  ),
  function* ({ g, t }, q): Flow {
    if (t && q) {
      swapIce(g, t, q, 'runner')
      g.run!.flags.keepPosition = 1
    }
  })

const bakerRule = cardRule('baker', function* ({ g, server }: { g: Game; server: 'hq' | 'rd' }): Flow {
    redirectRun(g, server, 'inside')
  }, { owns: child => child.paying })
