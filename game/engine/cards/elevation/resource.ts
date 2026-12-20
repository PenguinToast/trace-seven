import { publicCondition, publicQuestion } from '../../publicQuestion.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardName, msg } from '../../messages.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { turnLimit } from '../../turnLimits.ts'
import { income, trashSelf } from '../shared/abilityRules.ts'
import { sabotage } from '../shared/events.ts'
import { bypass } from '../shared/runs.ts'
import { spendPower } from '../shared/rig.ts'
import { campaignOrder, campaignText } from '../shared/gateway.ts'
import {
  R,
  ability,
  addPowerOnce,
  credit,
  ice,
  loaded,
  onStart,
  own,
  power,
  trash,
} from '../shared/resources.ts'

const loadSide = (action: 'install' | 'runStart'): Effect => orderAs((_g, p) => credit(p) < 5 ? 'fixed' : undefined, function* (g, p) {
  g.store(p, 1, action)
  if (credit(p) >= 6) {
    g.withdraw(p, credit(p), 'poolFirst')
    return yield* sideHustleRule.resolve({ g }, g.trash(p))
  }
})

const rentIncome = income(R, 9)
const rentRiotersRule = cardRule('rent_rioters', function* ({ g }: { g: Game }): Flow {
  rentIncome.apply(g)
}, child => child.trash)
function* rentRioters(g: Game, p: Piece): Flow {
  return yield* rentRiotersRule.resolve({ g }, trashSelf.pay(g, p))
}

const spendForSabotage = publicQuestion({ card: 'cacophony', choose: 'spend-power-to-sabotage' }, {
  offer: ({ g, p }) => g.yes(R, msg('Spend 2 power counters to sabotage 3?'), p),
  resolve: function* ({ g, p }, answer): Flow {
    if (answer) {
      spendPower(g, p, 2, { sabotage: 3 })
      yield* sabotage(g, 3)
    }
  },
})

export const resourceCards: Record<string, Definition> = {
  cacophony: {
    turnLimits: [turnLimit('Power gain', g => g.flags.steal || g.flags.runnerTrash)],
    when: {
      steal: (g) => g.flags.steal === 1 && !g.flags.runnerTrash,
      trash: (g, p, t) => t?.marks.runnerTrash === 1 && !g.flags.steal,
      actionEnd: publicCondition((g, p) => own(g, p) && power(p) >= 2),
    },
    on: {
      steal: addPowerOnce,
      trash: addPowerOnce,
      actionEnd: spendForSabotage,
    },
  },
  rent_rioters: {
    runnerPayoff: { credits: true },
    abilities: ability({ ...rentIncome.terms, cue: 'credits', cost: trashSelf.cost }, rentRioters, 3),
  },
  fransofia_ward: {
    ai: { optional: { kind: 'bypass', cost: 'trash' }, iceRezModifier: { amount: 1 } },
    mod: { rezCost: (_g, _p, t) => (t && ice(t) ? 1 : 0) },
    when: { encounter: (g) => g.corp.credits >= 15 },
    on: {
      encounter: function* (g, p) {
        return yield* fransofiaTrashResourceConfirm({ g, p })
      },
    },
  },
  open_market: {
    runnerPayoff: { credits: true },
    orderText: campaignText(1),
    install: loaded(6),
    empty: trash,
    creditFor: (g, p, k, t) =>
      k === 'install' && t?.card.type === 'resource' && (g.subtype(t, 'job') || g.subtype(t, 'connection')),
    ...onStart(orderAs(campaignOrder(1), function* (g, p) {
      g.withdraw(p, 1)
      if (!credit(p)) yield* g.trash(p)
    })),
  },
  knickknack_obrian: {
    runnerPayoff: { draw: true, credits: true },
    turnLimits: [turnLimit('Trash for credits and a draw', g => g.flags.runs)],
    when: { runStart: (g) => g.flags.runs === 1 },
    on: {
      runStart: orderAs(g => g.rig.length > 1 ? undefined : 'unavailable', function* (g, p) {
        return yield* knickknackTrashCardTarget({ g, p })
      }),
    },
  },
  side_hustle: {
    runnerPayoff: { draw: true, credits: true },
    install: loadSide('install'), on: { runStart: loadSide('runStart') },
  },
}

const sideHustleRule = cardRule('side_hustle', function* ({ g }: { g: Game }): Flow {
  yield* g.draw('runner', 1)
}, child => child.trash)

const fransofiaTrashResourceConfirm = ask({ card: 'fransofia_ward', choose: 'trash-to-bypass' },
  ({ g, p }: CardContext) => g.yes(R, msg('Trash {0} to bypass this ice?', cardName(p)), p, 'optional'),
  function* ({ g, p }, answer): Flow {
    if (answer) return yield* fransofiaWardRule.resolve({ g, p }, g.trash(p))
  })

const knickknackTrashCardTarget = ask({ card: 'knickknack_obrian', choose: 'trash-for-credits-and-draw' },
  ({ g, p }: CardContext) => g.pick(
    R,
    msg('Trash a card for its printed cost and draw 1?'),
    g.rig.filter((t) => t !== p),
    true,
    p,
    { purpose: 'trash' },
  ),
  function* ({ g }, q): Flow {
    if (q) return yield* knickknackObrianRule.resolve({ g, q }, g.trashAsCost(q))
  })

const fransofiaWardRule = cardRule('fransofia_ward', function* ({ g, p }: CardContext): Flow {
    bypass(g, p)
  }, child => child.trash)

const knickknackObrianRule = cardRule('knickknack_obrian', function* ({ g, q }: { g: Game; q: Piece }): Flow {
    g.gain(R, q.card.cost || 0)
    yield* g.draw(R, 1)
  }, child => child.trash)
