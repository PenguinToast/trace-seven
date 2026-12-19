import { isTagged } from '../../requirements.ts'
import { publicQuestion } from '../../publicQuestion.ts'
import type { CardContext, Definition, Flow, Game } from '../../api.ts'
import { cardRule } from '../../effects.ts'
import { msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { orderAs } from '../../api.ts'
import { addCounters } from '../shared/counters.ts'
import { C, R, atStart, own } from '../shared/assets.ts'
import { beforeSteal } from '../shared/corpTiming.ts'

const luanaPayout = publicQuestion({ card: 'luana_campos', choose: 'host-bad-publicity' }, {
  optionalWhen: g => g.corp.badPub > 0,
  offer: ({ g, p }) => g.yes(C, msg('Host 1 bad publicity, gain 3 and draw 1?'), p, 'draw'),
  resolve: function* ({ g, p }, answer): Flow {
    if (!answer) return
    g.removeBadPublicity(1, p)
    g.gain(C, 3)
    yield* g.draw(C, 1)
  },
})

export const assetCards: Record<string, Definition> = {
  synchrocyclotron: {
    turnLimits: [turnLimit('Double discount', g => g.flags.double)],
    mod: {
      playClicks: (g, p, t) =>
        t?.owner === C && t.card.subtypes.includes('double') && !g.flags.double ? -1 : 0,
    },
  },
  esca: {
    revealFromRD: true,
    access: orderAs(g => !g.runner.credits && !isTagged(g) ? 'dormant' : undefined, function* (g, p) {
      g.gain(R, -1)
      if (isTagged(g)) yield* g.damage(1, 'net', p)
    }),
  },
  magistrate_revontulet: {
    rezBluff: { beforeSteal: true },
    smartRez: beforeSteal,
    mod: { stealCost: () => 3 },
    on: {
      score: function* (g) {
        g.gain(R, -3)
      },
    },
  },
  nihilo_agent: {
    smartRez: ({ game, window }) => own(game) && window === 'end-window',
    rez: orderAs('fixed', function* (g, p) {
      g.loadCounters(p, 'power', 3, 'rez')
    }),
    when: { turnStart: own, turnEnd: own },
    on: {
      turnStart: orderAs(g => g.runner.tags || g.corp.badPub ? undefined : 'noTargets', function* (g, p) {
        return yield* nihiloAgentRule.resolve({ action: 'remove-tag', g }, g.removeTags(1, p))
      }),
      turnEnd: function* (g, p) {
        return yield* nihiloAgentRule.resolve({ action: 'give-tag', g, p }, g.tag(1))
      },
    },
  },
  luana_campos: atStart(luanaPayout),
}

type NihiloAgentProgress =
  | { g: Game; action: 'remove-tag' }
  | CardContext & { action: 'give-tag' }
  | CardContext & { action: 'bad-publicity' }
const nihiloAgentRule = cardRule('nihilo_agent', function* (state: NihiloAgentProgress): Flow {
  switch (state.action) {
    case 'remove-tag': {
      const { g } = state
      g.removeBadPublicity(1)
      return
    }
    case 'give-tag': {
      const { g, p } = state
      return yield* nihiloAgentRule.resolve({ action: 'bad-publicity', g, p }, g.badPublicity(1))
    }
    case 'bad-publicity': {
      const { g, p } = state
      if (addCounters(g, p, 'power', -1) <= 0) yield* g.trash(p)
      return
    }
  }
}, { owns: child =>
  child.event === 'removeTag' ? { action: 'remove-tag' } :
  child.tag ? { action: 'give-tag' } :
  child.event === 'badPub' ? { action: 'bad-publicity' } :
  false })
