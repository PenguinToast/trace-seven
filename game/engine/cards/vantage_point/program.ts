import { after, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { labeled, msg } from '../../messages.ts'
import { choiceLabel, choiceText } from '../../gameplayMessages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { orderAs } from '../../api.ts'
import type { Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { breaker, stealthPump, swapIce } from '../shared/ice.ts'
import { once, at, click, earn, ice, money, paid, pay, place, turn } from '../shared/rig.ts'
import { runAt } from '../shared/runs.ts'
import { redirectRun } from '../../run.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'

const turnHand: Effect = orderAs(
  (g, p) => g.hosted(p).length >= 4 || !g.runner.hand.length ? 'unavailable' : 'soloChoice',
  function* (g, p) {
    if (g.hosted(p).length >= 4) return
    return yield* follow(g.pick('runner', msg('Host a card facedown to draw 1'), g.runner.hand, true, p, {
      purpose: 'host', declineLabel: 'Skip draw',
    }), vantagePointProgramTurnHandAfterPick, { g, p })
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
    abilities: stealthPump('barrier', -3),
  },
  lampades: {
    install: place(3),
    accessAbilities: (g, p, t) => {
      const cost = t.card.cost
      return cost !== null && p.counters.power > 0 && money(g, p, true) >= cost
        ? [
            {
              kind: 'choice',
              creditCost: cost,
              ...choiceLabel({ kind: 'lampades', cost, compact: false }),
              pickVerb: choiceText({ kind: 'lampades', cost, compact: true }),
              exec: function* () {
                return yield* follow(g.fund('runner', cost, { purpose: 'stealth', target: p, receipt: 'included' }), lampadesAccessAbilitiesExecAfterFund, { g, p, cost, t })
              },
            },
          ]
        : []
    },
  },
  baker: {
    turnLimits: [turnLimit('Archives run')],
    approachTargets: (g, p) => at('archives')(g) && money(g, p, true) > 0 ? ['archives', 'hq', 'rd'] : undefined,
    abilities: click(
      'Run Archives · may redirect for 1 stealth credit',
      msg('Run Archives'),
      runAt('archives', function* (g, p) { p.marks.used = g.serial }, { useSource: 1 }),
      (g, p) => once(g, p) && g.money('runner') >= g.runFee('archives'),
    ),
    when: { beforeApproach: (g, p) => g.run?.source === p && at('archives')(g) && money(g, p, true) > 0 },
    on: {
      beforeApproach: function* (g, p) {
        return yield* follow(g.choose(
          'runner',
          msg('Pay 1 stealth credit to redirect the run past the ice on HQ or R&D?'),
          [
            { value: 'archives', mode: 'stay', ...labeled(msg('Stay on Archives')) },
            { value: 'hq', ...labeled(msg('HQ')) },
            { value: 'rd', ...labeled(msg('R&D')) },
          ],
          p,
          'targetServer',
        ), bakerOnBeforeApproachAfterChoose, { g, p })
      },
    },
  },
  read_write_share: {
    smartStop: runnerTiming.beforeStackDraw,
    readsStackAtTurnStart: (g, p) => !!g.runner.hand.length && g.hosted(p).length < 4,

    install: turnHand,
    ...turn(turnHand),
    abilities: paid(
      'Shuffle hosted cards into the stack',
      function* (g, p) {
        const held = g.hosted(p)
        for (const q of held) {
          q.host = undefined
          q.zone = 'aside'
        }
        return yield* follow(g.trash(p), readWriteShareAbilitiesAfterTrash, { g, p, held })
      },
      (g, p) => g.hosted(p).length > 0,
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
        return yield* follow(g.pick(
          'runner',
          msg('Swap the outermost ice with another ice'),
          ice(g).filter((q) => q !== t),
          true,
          p,
        ), sipaOnPassIceAfterPick, { g, t })
      }),
    },
  },
  stowaway: {
    hostIce: true,
    when: { success: (g, p) => g.run?.server === p.host?.server },
    on: { success: earn(2) },
  },
}

const vantagePointProgramTurnHandAfterPick = after('vantage_point-program', 'turn-hand-after-pick',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) {
      g.host(p, q, false)
      yield* g.draw('runner', 1)
    }
  })

const lampadesAccessAbilitiesExecAfterFund = after('lampades', 'access-abilities-exec-after-fund',
  function* ({ g, p, cost, t }: { g: Game; p: Piece; cost: number | null; t: Piece }): Flow {
    p.counters.power--
    const counter = L.counter(1, 'power')
    g.log(L.runner(cost ? L.text('Runner spends {counter} and {credits}', { counter, credits: L.credits(cost, true) })
      : L.text('Runner spends {counter}', { counter }), L.card(p.card.title)))
    yield* g.trash(t, true)
  })

const bakerOnBeforeApproachAfterChoose = after('baker', 'on-before-approach-after-choose',
  function* ({ g, p }: { g: Game; p: Piece }, i: number): Flow {
    if (i) {
      return yield* follow(pay(g, p, 1, true), bakerOnBeforeApproachAfterPay, { g, i })
    }
  })

const readWriteShareAbilitiesAfterTrash = after('read_write_share', 'abilities-after-trash',
  function* ({ g, p, held }: { g: Game; p: Piece; held: Piece[] }): Flow {
    g.log(L.runner(L.text(held.length === 1 ? '{card} shuffled {n} hosted card into the stack'
      : '{card} shuffled {n} hosted cards into the stack', { card: L.card(p.card.title), n: held.length })))
    for (const q of held) g.move(q, 'deck', q.owner, 'hostedShuffle')
    g.shuffle('runner')
  })

const sipaOnPassIceAfterPick = after('sipa', 'on-pass-ice-after-pick',
  function* ({ g, t }: { g: Game; t: Piece | undefined }, q: Piece | undefined): Flow {
    if (t && q) {
      swapIce(g, t, q, 'runner')
      g.run!.flags.keepPosition = 1
    }
  })

const bakerOnBeforeApproachAfterPay = after('baker', 'on-before-approach-after-pay',
  function* ({ g, i }: { g: Game; i: number }): Flow {
    redirectRun(g, i === 1 ? 'hq' : 'rd', 'inside', L.run(L.text('{card} redirects the run to {server}',
      { card: L.card('Baker'), server: L.msg(i === 1 ? 'HQ' : 'R&D') })))
  })
