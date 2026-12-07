import type { Definition, Flow, Game, Piece } from '../../api.ts'
import { after, follow } from '../../effects.ts'
import { cardName, msg } from '../../messages.ts'
import { C, attacks, ice, moveGrid, own } from '../shared/resources.ts'

export const upgradeCards: Record<string, Definition> = {
  mercia_b4ll4rd: {
    when: { actionEnd: own },
    on: {
      actionEnd: function* (g, p) {
        return yield* follow(g.pick(
          C,
          msg('Install ice with a {0}-credit discount and move Mercia?', 1),
          g.corp.hand.filter(ice),
          true,
          p,
          { installDiscount: 1 },
        ), merciaInstall, { g, p })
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
        if (old) return yield* follow(g.yes(C, msg('Trash Mitra Aman for 3 credits and a possible swap?'), p),
          mitraSwap, { g, p, old })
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

const merciaInstall = after('mercia_b4ll4rd', 'install',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) return yield* follow(g.install(q, undefined, 1), merciaMove, { g, p, q })
  })

const mitraChooseReplacement = after('mitra_aman', 'choose-replacement',
  function* ({ g, old }: { g: Game; old: Piece }): Flow {
    g.gain(C, 3)
    return yield* follow(g.pick(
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
    ), mitraSwapIce, { g, old })
  })

const merciaMove = after('mercia_b4ll4rd', 'move',
  function* ({ g, p, q }: { g: Game; p: Piece; q: Piece }): Flow {
    if (q.zone === 'installed') yield* moveGrid(g, p, q.server)
  })

const mitraSwapIce = after('mitra_aman', 'swap-ice',
  function* ({ g, old }: { g: Game; old: Piece }, q: Piece | undefined): Flow {
    if (!q) return
    yield* g.swapCorpCard(old, q)
  })

const mitraSwap = after('mitra_aman', 'trash-to-swap',
  function* ({ g, p, old }: { g: Game; p: Piece; old: Piece }, accepted: boolean): Flow {
    if (accepted) return yield* follow(g.trash(p), mitraChooseReplacement, { g, old })
  })
