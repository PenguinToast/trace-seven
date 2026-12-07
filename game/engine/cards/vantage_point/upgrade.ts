import { after, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { duringRun } from '../../api.ts'
import type { Definition, Flow, Game, Piece } from '../../api.ts'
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
        return yield* follow(g.pick(C, msg('Reveal 1 card from HQ'), g.corp.hand, false, p, {
          verb: 'Reveal', hint: msg('The Runner can’t steal or trash copies of this card for the rest of the run.'),
        }), perfectRecallAbilitiesAfterPick, { g, p })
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
        g.log(L.corp(L.text('Corp spends {counter}', { counter: L.counter(1, 'power') }), L.card(p.card.title)))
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
        return yield* follow(g.pick(
          C,
          msg('Place 1 advancement counter'),
          server(g, p)?.root.filter(advanceable) || [],
          false,
          undefined,
          { purpose: 'advance' },
        ), hypeMachineAbilitiesAfterPick, { g, p })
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
        return yield* follow(g.yes(C, { prompt: msg('Do {0} meat damage?', 4), repeatDuringBreak: 'spendOutside' }, p), shackletonGridOnSpendOutsideAfterYes, { g, p })
      },
    },
  },
}

const perfectRecallAbilitiesAfterPick = after('perfect_recall', 'abilities-after-pick',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) {
      increase(p, 'power', -1)
      g.log(L.corp(L.text('Corp spends {counter} to protect copies of the revealed card', { counter: L.counter(1, 'power') }), L.card(p.card.title)))
      g.revealCards(C, [q])
      const titles = g.run!.protectedTitles ??= new Map()
      titles.set(q.id, p.card.title)
      runChoice(g, p, { value: cardName(q.card.title), effect: msg('Copies of this card can’t be stolen or trashed this run.') })
    }
  })

const hypeMachineAbilitiesAfterPick = after('hype_machine', 'abilities-after-pick',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) {
      return yield* follow(g.trash(p), hypeMachineAbilitiesAfterTrash, { g, p, q })
    }
  })

const shackletonGridOnSpendOutsideAfterYes = after('shackleton_grid', 'on-spend-outside-after-yes',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      used(g, p)
      yield* g.damage(4, 'meat', p)
    }
  })

const hypeMachineAbilitiesAfterTrash = after('hype_machine', 'abilities-after-trash',
  function* ({ g, p, q }: { g: Game; p: Piece; q: Piece }): Flow {
    g.placeAdvancement(q, 1, p)
  })
