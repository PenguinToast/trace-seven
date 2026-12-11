import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { publicQuestion } from '../../publicQuestion.ts'
import { cardRule } from '../../effects.ts'
import { describe } from '../../actionTerms.ts'
import { joinMessages, msg } from '../../messages.ts'
import { shuffleIntoRD } from '../shared/selection.ts'
import { orderAs } from '../../api.ts'
import * as corpTiming from '../shared/corpTiming.ts'
import { campaignOrder, click, load, ownerTurn, take } from '../shared/gateway.ts'

const recycleArchives = { count: 2, drawOnRez: 2 }
const recycleTerms = { cue: 'remove' as const, cost: msg('Remove from game'), effect: msg('Shuffle up to {0} from Archives into R&D', recycleArchives.count) }
const urtica = { base: 2, cost: 0, installedOnly: true, perAdvancement: true } as const

export const assetCards: Record<string, Definition> = {
  nico_campaign: {
    ai: { deferredIncome: true },
    orderText: { turnStart: (_g, p) => p.counters.credit > 3
      ? msg('Take 3₡.') : msg('Take the last {0}₡, trash Nico and draw 1.', p.counters.credit) },
    rez: load(9, 'rez'),
    when: { turnStart: ownerTurn },
    on: {
      turnStart: orderAs(campaignOrder(3, true), function* (g, p) {
        return yield* nicoCampaignRule.resolve({ g, p }, take(3, true)(g, p))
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
              ...describe(joinMessages([recycleTerms.cost, recycleTerms.effect]), recycleTerms),
              pickVerb: 'Remove',
              exec: function* () {
                g.removeFromGame(p)
                yield* spinRecycle({ g, p })
              },
            },
          ]
        : [],
  },
  clearinghouse: {
    threatensTurnStartDamage: (g, p) => clearinghouseDamage(g, p) > 0,
    orderText: { turnStart: (g, p) => msg('You may trash this to do {0} meat damage.', clearinghouseDamage(g, p)) },
    usesAdvancementsAtTurnStart: true,

    advanceable: true,
    when: { turnStart: ownerTurn },
    on: {
      turnStart: publicQuestion({ card: 'clearinghouse', choose: 'trash-to-deal-damage' }, {
        amount: clearinghouseDamage,
        data: (g, p) => ({ g, p, amount: clearinghouseDamage(g, p) }),
        offer: clearinghouseChoices,
        resolve: function* ({ g, p, amount }, answer): Flow {
          if (answer) {
            return yield* clearinghouseRule.resolve({ g, p, amount }, g.trash(p))
          }
        },
      }),
    },
  },
  regolith_mining_license: {
    ai: { deferredIncome: true },
    rez: load(15, 'rez'),
    abilities: click('Take 3 credits', msg('Take {0}₡', 3), take(3, true)),
  },
}

const nicoCampaignRule = cardRule('nico_campaign', function* ({ g, p }: CardContext): Flow {
    if (p.zone === 'discard') yield* g.draw('corp', 1)
  }, { owns: child => child.trash })

function clearinghouseDamage(_g: Game, p: Piece) {
  return p.counters.advancement || 0
}

function clearinghouseChoices({ g, p, amount = clearinghouseDamage(g, p) }: CardContext & { amount?: number }, mode?: 'preview') {
  const prompt = msg('Trash Clearinghouse to do {0} meat damage?', amount)
  return g.yes('corp', mode === 'preview' ? {
    prompt, yes: msg('Trash to do {0} meat damage', amount), no: msg('Decline'),
  } : prompt, p)
}

const clearinghouseRule = cardRule('clearinghouse', function* ({ g, p, amount }: { g: Game; p: Piece; amount: number }): Flow {
  yield* g.damage(amount, 'meat', p)
}, { owns: child => child.trash })

const spinRecycle = shuffleIntoRD('spin_doctor', 'discard', () => ({ count: recycleArchives.count, optional: true }))
