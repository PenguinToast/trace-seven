import { after, follow } from '../../effects.ts'
import { msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { optionalWhen, orderAs } from '../../api.ts'
import type { Definition, Flow, Game, Piece } from '../../api.ts'
import { C, R, atStart, own, plus } from '../shared/assets.ts'
import { beforeSteal } from '../shared/corpTiming.ts'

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
    access: orderAs(g => !g.runner.credits && !g.runner.tags ? 'dormant' : undefined, function* (g, p) {
      g.gain(R, -1)
      if (g.runner.tags) yield* g.damage(1, 'net', p)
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
      plus(p, 'power', 3)
    }),
    when: { turnStart: own, turnEnd: own },
    on: {
      turnStart: orderAs(g => g.runner.tags || g.corp.badPub ? undefined : 'noTargets', function* (g, p) {
        return yield* follow(g.removeTags(1, p), nihiloAgentOnTurnStartAfterRemoveTags, { g })
      }),
      turnEnd: function* (g, p) {
        return yield* follow(g.tag(1), nihiloAgentOnTurnEndAfterTag, { g, p })
      },
    },
  },
  luana_campos: atStart(optionalWhen(g => g.corp.badPub > 0, function* (g, p) {
    return yield* follow(g.yes(C, msg('Host 1 bad publicity, gain 3 and draw 1?'), p, 'draw'), luanaCamposAfterYes, { g, p })
  })),
}

const nihiloAgentOnTurnStartAfterRemoveTags = after('nihilo_agent', 'on-turn-start-after-remove-tags',
  function* ({ g }: { g: Game }): Flow {
    yield* g.badPublicity(-1)
  })

const nihiloAgentOnTurnEndAfterTag = after('nihilo_agent', 'on-turn-end-after-tag',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    return yield* follow(g.badPublicity(1), nihiloAgentOnTurnEndAfterBadPublicity, { g, p })
  })

const luanaCamposAfterYes = after('luana_campos', 'after-yes',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      return yield* follow(g.badPublicity(-1), luanaCamposAfterBadPublicity, { g, p })
    }
  })

const nihiloAgentOnTurnEndAfterBadPublicity = after('nihilo_agent', 'on-turn-end-after-bad-publicity',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    if (plus(p, 'power', -1) <= 0) yield* g.trash(p)
  })

const luanaCamposAfterBadPublicity = after('luana_campos', 'after-bad-publicity',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    plus(p, 'hostedBadPub')
    g.gain(C, 3)
    yield* g.draw(C, 1)
  })
