import type { Definition } from '../../api.ts'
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
    smartStop: ({ window }) => window === 'approach-server',

    rez: earned,
    when: { score: fromHere, steal: fromHere },
    on: { score: earned, steal: earned },
    abilities: ability(
      'Spend 1 power to protect copies of a revealed HQ card',
      function* (g, p) {
        const q = yield* g.pick(C, 'Choose a card to protect', g.corp.hand)
        if (q) {
          increase(p, 'power', -1)
          g.revealCards(C, [q])
          g.run!.flags['block:' + q.id] = 1
        }
      },
      0,
      (g, p) => !!g.run && power(p) > 0 && g.corp.hand.length > 0,
    ),
  },
  the_red_room: {
    smartStop: corpTiming.endRunWindow,

    location: central,
    when: { score: firstAgenda, steal: firstAgenda },
    on: { score: earned, steal: earned },
    abilities: ability(
      'Spend 1 power to end this run',
      function* (g, p) {
        increase(p, 'power', -1)
        g.endRun()
      },
      0,
      (g, p) => !!g.run && !attacks(g, p) && power(p) > 0,
    ),
  },
  hype_machine: {
    smartStop: corpTiming.advanceRoot,

    cost: (g) => (g.flags.score || g.flags.steal ? -6 : 0),
    abilities: ability(
      'Trash to add 1 advancement counter',
      function* (g, p) {
        const q = yield* g.pick(
          C,
          'Place 1 advancement counter',
          server(g, p)?.root.filter(advanceable) || [],
          false,
          undefined,
          { purpose: 'advance' },
        )
        if (q) {
          yield* g.trash(p)
          g.placeAdvancement(q, 1, p)
        }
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
    when: { spendOutside: (g, p) => attacks(g, p) && once(g, p) },
    on: {
      spendOutside: function* (g, p) {
        if (yield* g.yes(C, 'Do 4 meat damage?', p)) {
          used(g, p)
          yield* g.damage(4, 'meat', p)
        }
      },
    },
  },
}
