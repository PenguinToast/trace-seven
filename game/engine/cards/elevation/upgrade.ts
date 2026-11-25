import type { Definition } from '../../api.ts'
import { C, attacks, ice, moveGrid, own, server } from '../shared/resources.ts'

export const upgradeCards: Record<string, Definition> = {
  mercia_b4ll4rd: {
    when: { actionEnd: own },
    on: {
      actionEnd: function* (g, p) {
        const q = yield* g.pick(
          C,
          'Install ice with a 1-credit discount and move Mercia?',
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
    when: { approachIce: attacks },
    on: {
      approachIce: function* (g, p, old) {
        if (!old || !(yield* g.yes(C, 'Trash Mitra Aman for 3 credits and a possible swap?', p))) return
        yield* g.trash(p)
        g.gain(C, 3)
        const q = yield* g.pick(
          C,
          'Swap an ice with ' + old.card.title + '?',
          [...g.corp.hand, ...g.corp.discard].filter(ice),
          true,
        )
        if (!q) return
        const dest = server(g, old)!
        const pos = dest.ice.indexOf(old),
          zone = q.zone === 'hand' ? 'hand' : 'discard'
        for (const t of g.hosted(old)) yield* g.trash(t)
        g.move(old, zone)
        g.move(q, 'hand')
        g.corp.hand.splice(g.corp.hand.indexOf(q), 1)
        q.server = dest.id
        q.zone = 'installed'
        q.installed = g.serial
        dest.ice.splice(pos, 0, q)
        g.run!.ice = q
        g.log('Corp swaps the approached ice')
      },
    },
  },
  mahkota_langit_grid: {
    recurring: 2,
    creditFor: (_g, p, k, t) =>
      k === 'rez' && !!t && t.server === p.server && (ice(t) || t.card.type === 'asset'),
    mod: {
      trashCost: (_g, p, t) =>
        t?.zone === 'installed' && t.server === p.server && t.card.type === 'asset' ? 2 : 0,
    },
  },
}
