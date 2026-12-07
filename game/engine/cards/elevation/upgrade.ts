import { cardName, msg } from '../../messages.ts'
import type { Definition } from '../../api.ts'
import { C, attacks, ice, moveGrid, own } from '../shared/resources.ts'

export const upgradeCards: Record<string, Definition> = {
  mercia_b4ll4rd: {
    when: { actionEnd: own },
    on: {
      actionEnd: function* (g, p) {
        const q = yield* g.pick(
          C,
          msg('Install ice with a {0}-credit discount and move Mercia?', 1),
          g.corp.hand.filter(ice),
          true,
          p,
          { installDiscount: 1 },
        )
        if (q) {
          yield* g.install(q, undefined, 1)
          if (q.zone === 'installed') yield* moveGrid(g, p, q.server)
        }
      },
    },
  },
  mitra_aman: {
    rezBluff: { beforeApproach: true },
    smartRez: ({ window, game, source }) =>
      (window === 'initiation' || window === 'inward') && attacks(game, source) && !!game.run!.position,
    couldReact: { approachIce: attacks },
    when: { approachIce: attacks },
    on: {
      approachIce: function* (g, p, old) {
        if (!old || !(yield* g.yes(C, msg('Trash Mitra Aman for 3 credits and a possible swap?'), p))) return
        yield* g.trash(p)
        g.gain(C, 3)
        const q = yield* g.pick(
          C,
          msg('Replace {0}?', cardName(old.card.title)),
          [...g.corp.hand, ...g.corp.discard].filter(ice),
          true,
          undefined,
          {
            verb: 'Swap in',
            hint: msg('The old ice goes to HQ or Archives, wherever the new ice came from. You keep the 3 credits either way.'),
            declineLabel: 'Keep current ice',
          },
        )
        if (!q) return
        yield* g.swapCorpCard(old, q)
      },
    },
  },
  mahkota_langit_grid: {
    persistent: { mod: ['trashCost'] },
    recurring: 2,
    creditFor: (_g, p, k, t) =>
      k === 'rez' && !!t && t.server === p.server && (ice(t) || t.card.type === 'asset'),
    mod: {
      trashCost: (_g, p, t) =>
        t?.zone === 'installed' && t.server === p.server && t.card.type === 'asset' ? 2 : 0,
    },
  },
}
