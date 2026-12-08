import { ask, after, follow, result } from '../../effects.ts'
import { msg } from '../../messages.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { turnLimit } from '../../turnLimits.ts'
import { sabotage } from '../shared/events.ts'
import { bypass } from '../shared/runs.ts'
import { spendPower } from '../shared/rig.ts'
import { campaignOrder } from '../shared/gateway.ts'
import {
  R,
  ability,
  addPowerOnce,
  credit,
  gainNine,
  ice,
  loaded,
  onStart,
  own,
  power,
  trash,
} from '../shared/resources.ts'

const loadSide: Effect = orderAs((_g, p) => credit(p) < 5 ? 'fixed' : undefined, function* (g, p) {
  g.store(p, 1)
  if (credit(p) >= 6) {
    g.gain(R, credit(p))
    return yield* follow(g.trash(p), sideHustleDraw, { g })
  }
})

export const resourceCards: Record<string, Definition> = {
  cacophony: {
    turnLimits: [turnLimit('Power gain', g => g.flags.steal || g.flags.runnerTrash)],
    when: {
      steal: (g) => g.flags.steal === 1 && !g.flags.runnerTrash,
      trash: (g, p, t) => t?.marks.runnerTrash === 1 && !g.flags.steal,
      actionEnd: (g, p) => own(g, p) && power(p) >= 2,
    },
    on: {
      steal: addPowerOnce,
      trash: addPowerOnce,
      actionEnd: function* (g, p) {
        return yield* cacophonySpendPowerConfirm({ g, p })
      },
    },
  },
  rent_rioters: { abilities: ability('Spend 3 clicks and trash to gain 9 credits', gainNine('rent_rioters'), 3) },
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
    install: loaded(6),
    empty: trash,
    creditFor: (g, p, k, t) =>
      k === 'install' && t?.card.type === 'resource' && (g.subtype(t, 'job') || g.subtype(t, 'connection')),
    ...onStart(orderAs(campaignOrder(1), function* (g, p) {
      g.store(p, -1)
      g.gain(R, 1)
      if (!credit(p)) yield* g.trash(p)
    })),
  },
  knickknack_obrian: {
    turnLimits: [turnLimit('Trash for credits and a draw', g => g.flags.runs)],
    when: { runStart: (g) => g.flags.runs === 1 },
    on: {
      runStart: orderAs(g => g.rig.length > 1 ? undefined : 'unavailable', function* (g, p) {
        return yield* knickknackTrashCardTarget({ g, p })
      }),
    },
  },
  side_hustle: { install: loadSide, on: { runStart: loadSide } },
}

const sideHustleDraw = result({ card: 'side_hustle', do: 'draw', side: 'runner', amount: 1 })

const cacophonySpendPowerConfirm = ask({ card: 'cacophony', choose: 'spend-power-to-sabotage' },
  ({ g, p }: CardContext) => g.yes(R, msg('Spend 2 power counters to sabotage 3?'), p),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      spendPower(g, p, 2, { sabotage: 3 })
      yield* sabotage(g, 3)
    }
  })

const fransofiaTrashResourceConfirm = ask({ card: 'fransofia_ward', choose: 'trash-to-bypass' },
  ({ g, p }: CardContext) => g.yes(R, msg('Trash Fransofia Ward to bypass this ice?'), p, 'optional'),
  function* ({ g, p }, answer): Flow {
    if (answer) return yield* follow(g.trash(p), fransofiaBypass, { g, p })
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
    if (q) return yield* follow(g.trash(q), knickknackGainAndDraw, { g, q })
  })

const fransofiaBypass = after({ card: 'fransofia_ward', do: 'bypass-ice' },
  function* ({ g, p }: CardContext): Flow {
    bypass(g, p)
  })

const knickknackGainAndDraw = after({ card: 'knickknack_obrian', do: 'gain-printed-cost-and-draw', side: 'runner', cards: 1 },
  function* ({ g, q }: { g: Game; q: Piece }): Flow {
    g.gain(R, q.card.cost || 0)
    yield* g.draw(R, 1)
  })
