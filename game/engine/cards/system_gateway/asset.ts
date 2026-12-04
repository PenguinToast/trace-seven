import { shuffleIntoRD } from '../shared/selection.ts'
import { orderAs, type Definition } from '../../api.ts'
import * as corpTiming from '../shared/corpTiming.ts'
import { campaignOrder, click, load, ownerTurn, take } from '../shared/gateway.ts'

export const assetCards: Record<string, Definition> = {
  nico_campaign: {
    orderText: { turnStart: (_g, p) => p.counters.credit > 3
      ? 'Take 3₡.' : 'Take the last ' + p.counters.credit + '₡, trash Nico and draw 1.' },
    rez: load(9),
    when: { turnStart: ownerTurn },
    on: {
      turnStart: orderAs(campaignOrder(3, true), function* (g, p) {
        yield* take(3, true)(g, p)
        if (p.zone === 'discard') yield* g.draw('corp', 1)
      }),
    },
  },
  urtica_cipher: {
    advanceable: true,
    when: { access: (_g, p) => p.zone === 'installed' },
    access: function* (g, p) {
      yield* g.damage({ base: 2, bonus: p.counters.advancement || 0, reason: 'advancement' }, 'net', p)
    },
  },
  spin_doctor: {
    smartRez: ctx => {
      const { game: g, window } = ctx
      if (window !== 'approach-server' || g.corp.deck.length < 2) return false
      const targets = corpTiming.threatenedPiles(g)
      return targets.includes('rd') || targets.includes('archives') || corpTiming.approachShortfall(ctx, 'cards')
    },
    smartStop: (ctx) => {
      const { game: g, window } = ctx
      if (corpTiming.beforeDraw(ctx)) return !g.corp.deck.length && g.corp.discard.length > 0
      if (window !== 'approach-server') return false
      const targets = corpTiming.threatenedPiles(g)
      return corpTiming.threatened(ctx) || targets.includes('rd') || targets.includes('archives')
    },

    rez: function* (g) {
      yield* g.draw('corp', 2)
    },
    abilities: (g, p, side) =>
      side === 'corp'
        ? [
            {
              kind: 'ability',
              label: 'Remove from game · recycle up to 2 cards',
              exec: function* () {
                g.removeFromGame(p)
                yield* shuffleIntoRD(g, p, 'discard', 2, { optional: true })
              },
            },
          ]
        : [],
  },
  clearinghouse: {
    threatensTurnStartDamage: (_g, p) => p.counters.advancement > 0,
    orderText: { turnStart: (_g, p) => 'You may trash this to do ' + (p.counters.advancement || 0) + ' meat damage.' },
    usesAdvancementsAtTurnStart: true,

    advanceable: true,
    when: { turnStart: ownerTurn },
    on: {
      turnStart: function* (g, p) {
        const n = p.counters.advancement || 0
        if (yield* g.yes('corp', 'Trash Clearinghouse to do ' + n + ' meat damage?', p)) {
          yield* g.trash(p)
          yield* g.damage(n, 'meat', p)
        }
      },
    },
  },
  regolith_mining_license: { rez: load(15), abilities: click('Take 3 credits', take(3, true)) },
}
