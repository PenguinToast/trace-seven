import { ask, after, follow } from '../../effects.ts'
import { labeled, msg } from '../../messages.ts'
import { shuffleIntoRD } from '../shared/selection.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import * as corpTiming from '../shared/corpTiming.ts'
import { campaignOrder, click, load, ownerTurn, take } from '../shared/gateway.ts'

const recycleArchives = { count: 2, drawOnRez: 2 }
const urtica = { base: 2, cost: 0, installedOnly: true, perAdvancement: true } as const

export const assetCards: Record<string, Definition> = {
  nico_campaign: {
    ai: { deferredIncome: true },
    orderText: { turnStart: (_g, p) => p.counters.credit > 3
      ? msg('Take 3₡.') : msg('Take the last {0}₡, trash Nico and draw 1.', p.counters.credit) },
    rez: load(9),
    when: { turnStart: ownerTurn },
    on: {
      turnStart: orderAs(campaignOrder(3, true), function* (g, p) {
        return yield* follow(take(3, true)(g, p), nicoCampaignOnTurnStartAfterTake3true, { g, p })
      }),
    },
  },
  urtica_cipher: {
    ai: { accessDamage: urtica },
    advanceable: true,
    when: { access: (_g, p) => p.zone === 'installed' },
    access: function* (g, p) {
      yield* g.damage({ base: urtica.base, bonus: p.counters.advancement || 0, reason: 'advancement' }, 'net', p)
    },
  },
  spin_doctor: {
    ai: { recycleArchives },
    smartRez: ctx => {
      const { game: g, window } = ctx
      if (window !== 'approach-server' || g.corp.deck.length < recycleArchives.drawOnRez) return false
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
      yield* g.draw('corp', recycleArchives.drawOnRez)
    },
    abilities: (g, p, side) =>
      side === 'corp'
        ? [
            {
              kind: 'ability',
              ...labeled(msg('Remove from game · recycle up to 2 cards')), pickVerb: 'Remove',
              exec: function* () {
                g.removeFromGame(p)
                yield* spinRecycle({ g, p })
              },
            },
          ]
        : [],
  },
  clearinghouse: {
    threatensTurnStartDamage: (_g, p) => p.counters.advancement > 0,
    orderText: { turnStart: (_g, p) => msg('You may trash this to do {0} meat damage.', p.counters.advancement || 0) },
    usesAdvancementsAtTurnStart: true,

    advanceable: true,
    when: { turnStart: ownerTurn },
    on: {
      turnStart: function* (g, p) {
        const n = p.counters.advancement || 0
        return yield* clearinghouseOnTurnStartConfirm({ g, p, n })
      },
    },
  },
  regolith_mining_license: {
    ai: { deferredIncome: true },
    rez: load(15),
    abilities: click('Take 3 credits', msg('Take {0}₡', 3), take(3, true)),
  },
}

const nicoCampaignOnTurnStartAfterTake3true = after('nico_campaign', 'on-turn-start-after-take3true',
  function* ({ g, p }: CardContext): Flow {
    if (p.zone === 'discard') yield* g.draw('corp', 1)
  })

const clearinghouseOnTurnStartConfirm = ask('clearinghouse', 'on-turn-start-confirm',
  ({ g, p, n }: { g: Game; p: Piece; n: number }) => g.yes('corp', msg('Trash Clearinghouse to do {0} meat damage?', n), p),
  function* ({ g, p, n }, answer): Flow {
    if (answer) {
      return yield* follow(g.trash(p), clearinghouseOnTurnStartAfterTrash, { g, p, n })
    }
  })

const clearinghouseOnTurnStartAfterTrash = after('clearinghouse', 'on-turn-start-after-trash',
  function* ({ g, p, n }: { g: Game; p: Piece; n: number }): Flow {
    yield* g.damage(n, 'meat', p)
  })

const spinRecycle = shuffleIntoRD('spin_doctor', 'discard', () => ({ count: recycleArchives.count, optional: true }))
