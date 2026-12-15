import { needRun, needCounter, needCards } from '../../activated.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { duringRun } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { mayAccessDuringRun } from '../../approach.ts'
import { canSpendOutsidePool } from '../../payments.ts'
import { runChoice } from '../../persistentChoices.ts'
import { firstAgenda } from '../shared/assets.ts'
import { trashSelf } from '../shared/abilityRules.ts'
import * as corpTiming from '../shared/corpTiming.ts'
import {
  C,
  ability,
  advanceable,
  attacks,
  central,
  earned,
  fromHere,
  increase,
  main,
  once,
  server,
  used,
} from '../shared/resources.ts'

const powerCost = 1
const powerCounter = L.counter(powerCost, 'power')
const spendPower = msg('Spend {0}', powerCounter)
const protectCopies = {
  effect: msg('Reveal 1 card from HQ'), cost: spendPower,
  detail: msg('The Runner can’t steal or trash copies of this card for the rest of the run.'),
}
const hypeAdvance = msg('Place 1 advancement counter')

export const upgradeCards: Record<string, Definition> = {
  perfect_recall: {
    smartRez: ({ game, window }) => window === 'approach-server' && !!game.corp.hand.length && mayAccessDuringRun(game),
    smartStop: ({ game, window }) => window === 'approach-server' && mayAccessDuringRun(game),

    rez: earned,
    when: { score: fromHere, steal: fromHere },
    on: { score: earned, steal: earned },
    abilities: ability(
      protectCopies,
      function* (g, p) {
        return yield* recallCard({ g, p })
      },
      0,
      (g, p) => needRun(g) ?? needCounter(p, 'power', powerCost) ?? needCards(g.corp.hand, msg('HQ')),
    ),
  },
  the_red_room: {
    turnLimits: [turnLimit('Power gain', g => g.flags.steal || g.flags.score)],
    rezBluff: { beforeSteal: true },
    smartRez: corpTiming.firstSteal,
    smartStop: corpTiming.endRunWindow,

    location: central,
    when: { score: firstAgenda, steal: firstAgenda },
    on: { score: earned, steal: earned },
    abilities: ability(
      { effect: msg('End the run'), cost: spendPower },
      function* (g, p) {
        increase(p, 'power', -powerCost)
        g.logBoard({ kind: 'counter', uid: p.uid, counter: 'power', amount: -powerCost }, L.corp(L.text('Corp spends {counter}', { counter: powerCounter }), L.card(p)))
        g.endRun()
      },
      0,
      (g, p) => duringRun(g) && !attacks(g, p) ? needCounter(p, 'power', powerCost) : msg('Only during a run on another server.'),
    ),
  },
  hype_machine: {
    smartRez: ({ game, window }) => window === 'end-window' && !!(game.flags.score || game.flags.steal),
    smartStop: corpTiming.advanceRoot,

    cost: (g) => (g.flags.score || g.flags.steal ? -6 : 0),
    abilities: ability(
      { effect: hypeAdvance, cost: trashSelf.cost, detail: msg('Choose another card you can advance in this server’s root.') },
      function* (g, p) {
        return yield* hypeMachineTarget({ g, p })
      },
      0,
      (g, p) => server(g, p)?.root.some(advanceable) ? undefined : msg('No eligible card to advance in this server’s root.'),
    ),
  },
  flagship: {
    persistent: { mod: ['oneOtherAccess'] },
    location: main,
    mod: {
      noSuccess: (g, p) => Number(attacks(g, p)),
      oneOtherAccess: (g, p) => Number(attacks(g, p) && !g.run!.flags.offRun),
    },
  },
  shackleton_grid: {
    turnLimits: [turnLimit('Meat damage')],
    ...corpTiming.encounterRez('root', (g, ice) => ice.rezzed && canSpendOutsidePool(g)),
    when: { spendOutside: (g, p) => attacks(g, p) && once(g, p) },
    on: {
      spendOutside: function* (g, p) {
        // Changing stop preferences cannot change the meaning of a decline
        // while this particular damage offer is open.
        return yield* shackletonDamage({ g, p, ...g.groupBreakDeclines(C) && { declineForBreak: true } })
      },
    },
  },
}

const recallCard = ask({ card: 'perfect_recall', choose: 'hq-card-to-protect' },
  ({ g, p }: CardContext) => g.pick(C, protectCopies.effect, g.corp.hand, false, p, {
    verb: 'Reveal', hint: protectCopies.detail,
  }),
  function* ({ g, p }, q): Flow {
    if (q) {
      increase(p, 'power', -powerCost)
      g.logBoard({ kind: 'counter', uid: p.uid, counter: 'power', amount: -powerCost }, L.corp(L.text('Corp spends {counter} to protect copies of the revealed card', { counter: powerCounter }), L.card(p)))
      g.revealCards(C, [q])
      const titles = g.run!.protectedTitles ??= new Map()
      titles.set(q.id, p.id)
      runChoice(g, p, { rule: 'protectCopies', print: q.id })
    }
  })

const hypeMachineTarget = ask({ card: 'hype_machine', choose: 'card-to-advance' },
  ({ g, p }: CardContext) => g.pick(
    C,
    hypeAdvance,
    server(g, p)?.root.filter(advanceable) || [],
    false,
    undefined,
    { purpose: 'advance' },
  ),
  function* ({ g, p }, q): Flow {
    if (q) {
      return yield* hypeMachineRule.resolve({ g, p, target: q }, trashSelf.pay(g, p))
    }
  })

const shackletonDamage = ask({ card: 'shackleton_grid', choose: 'deal-damage' },
  ({ g, p, declineForBreak }: { g: Game; p: Piece; declineForBreak?: boolean }) => g.yes(C, {
    prompt: msg('Do {0} meat damage?', 4), repeatDuringBreak: declineForBreak ? 'spendOutside' : undefined,
  }, p),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      used(g, p)
      yield* g.damage(4, 'meat', p)
    }
  })

const hypeMachineRule = cardRule('hype_machine', function* ({ g, p, target }: { g: Game; p: Piece; target: Piece }): Flow {
  g.placeAdvancement(target, 1, p)
}, { owns: child => child.trash })
