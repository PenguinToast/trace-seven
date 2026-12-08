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
  power,
  server,
  used,
} from '../shared/resources.ts'

export const upgradeCards: Record<string, Definition> = {
  perfect_recall: {
    smartRez: ({ game, window }) => window === 'approach-server' && !!game.corp.hand.length && mayAccessDuringRun(game),
    smartStop: ({ game, window }) => window === 'approach-server' && mayAccessDuringRun(game),

    rez: earned,
    when: { score: fromHere, steal: fromHere },
    on: { score: earned, steal: earned },
    abilities: ability(
      'Spend 1 power to protect copies of a revealed HQ card',
      function* (g, p) {
        return yield* recallCard({ g, p })
      },
      0,
      (g, p) => duringRun(g) && power(p) > 0 && g.corp.hand.length > 0,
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
      'Spend 1 power to end this run',
      function* (g, p) {
        increase(p, 'power', -1)
        g.logBoard({ kind: 'counter', uid: p.uid, counter: 'power', amount: -1 }, L.corp(L.text('Corp spends {counter}', { counter: L.counter(1, 'power') }), L.card(p.card.title)))
        g.endRun()
      },
      0,
      (g, p) => duringRun(g) && !attacks(g, p) && power(p) > 0,
    ),
  },
  hype_machine: {
    smartRez: ({ game, window }) => window === 'end-window' && !!(game.flags.score || game.flags.steal),
    smartStop: corpTiming.advanceRoot,

    cost: (g) => (g.flags.score || g.flags.steal ? -6 : 0),
    abilities: ability(
      'Trash to add 1 advancement counter',
      function* (g, p) {
        return yield* hypeMachineTarget({ g, p })
      },
      0,
      (g, p) => !!server(g, p)?.root.some(advanceable),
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
  ({ g, p }: CardContext) => g.pick(C, msg('Reveal 1 card from HQ'), g.corp.hand, false, p, {
    verb: 'Reveal', hint: msg('The Runner can’t steal or trash copies of this card for the rest of the run.'),
  }),
  function* ({ g, p }, q): Flow {
    if (q) {
      increase(p, 'power', -1)
      g.logBoard({ kind: 'counter', uid: p.uid, counter: 'power', amount: -1 }, L.corp(L.text('Corp spends {counter} to protect copies of the revealed card', { counter: L.counter(1, 'power') }), L.card(p.card.title)))
      g.revealCards(C, [q])
      const titles = g.run!.protectedTitles ??= new Map()
      titles.set(q.id, p.id)
      runChoice(g, p, { rule: 'protectCopies', print: q.id })
    }
  })

const hypeMachineTarget = ask({ card: 'hype_machine', choose: 'card-to-advance' },
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Place 1 advancement counter'),
    server(g, p)?.root.filter(advanceable) || [],
    false,
    undefined,
    { purpose: 'advance' },
  ),
  function* ({ g, p }, q): Flow {
    if (q) {
      return yield* hypeMachineRule.resolve({ g, p, target: q }, g.trash(p))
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
