import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardAlias, cardName, msg } from '../../messages.ts'
import { precedesIce } from '../../timing.ts'
import { publicQuestion } from '../../publicQuestion.ts'
import { C, attacks, ice, moveGrid, own } from '../shared/resources.ts'

export const upgradeCards: Record<string, Definition> = {
  mercia_b4ll4rd: {
    when: { actionEnd: own },
    on: {
      actionEnd: function* (g, p) {
        return yield* merciaInstallTarget({ g, p })
      },
    },
  },
  mitra_aman: {
    rezBluff: { beforeApproach: true },
    smartRez: ({ window, game, source }) =>
      precedesIce(window) && attacks(game, source) && !!game.run!.position,
    couldReact: { approachIce: attacks },
    when: { approachIce: attacks },
    on: {
      approachIce: publicQuestion({ card: 'mitra_aman', choose: 'trash-for-credits-and-swap' }, {
        canAsk: (_g, _p, old) => !!old,
        data: (g, p, old) => ({ g, p, old: old! }),
        offer: ({ g, p }, mode) => {
          const prompt = msg('Trash {0} for 3 credits and a possible swap?', cardName(p))
          return g.yes(C, mode ? { prompt, yes: msg('Trash'), no: msg('Keep upgrade') } : prompt, p)
        },
        resolve: function* ({ g, p, old }, accepted): Flow {
          if (accepted) return yield* mitraAmanRule.resolve({ g, old }, g.trash(p))
        },
      }),
    },
  },
  mahkota_langit_grid: {
    ai: { rootAssetTrash: 2 },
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

const merciaInstallTarget = ask({ card: 'mercia_b4ll4rd', choose: 'ice-to-install' },
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Install ice with a {0}-credit discount and move {1}?', 1, cardAlias('Mercia')),
    g.corp.hand.filter(ice),
    true,
    p,
    { installDiscount: 1 },
  ),
  function* ({ g, p }, q): Flow {
    if (q) return yield* merciaB4ll4rdRule.resolve({ g, p, q }, g.install(q, undefined, 1))
  })

const mitraAmanRule = cardRule('mitra_aman', function* ({ g, old }: { g: Game; old: Piece }): Flow {
    g.gain(C, 3)
    return yield* mitraSwapIceTarget({ g, old })
  }, child => child.trash)

const merciaB4ll4rdRule = cardRule('mercia_b4ll4rd', function* ({ g, p, q }: { g: Game; p: Piece; q: Piece }): Flow {
    if (q.zone === 'installed') yield* moveGrid(g, p, q.server)
  }, { owns: child => child.install })

const mitraSwapIceTarget = ask({ card: 'mitra_aman', choose: 'replacement-ice' },
  ({ g, old }: { g: Game; old: Piece }) => g.pick(
    C,
    msg('Replace {0}?', cardName(old)),
    [...g.corp.hand, ...g.corp.discard].filter(ice),
    true,
    undefined,
    {
      verb: 'Swap in',
      hint: msg('The old ice goes to HQ or Archives, wherever the new ice came from. You keep the 3 credits either way.'),
      declineLabel: 'Keep current ice',
    },
  ),
  function* ({ g, old }, q): Flow {
    if (!q) return
    yield* g.swapCorpCard(old, q)
  })
