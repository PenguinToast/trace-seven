import { msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { optionalWhen, orderAs, type Definition } from '../../api.ts'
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
        yield* g.removeTags(1, p)
        yield* g.badPublicity(-1)
      }),
      turnEnd: function* (g, p) {
        yield* g.tag(1)
        yield* g.badPublicity(1)
        if (plus(p, 'power', -1) <= 0) yield* g.trash(p)
      },
    },
  },
  luana_campos: atStart(optionalWhen(g => g.corp.badPub > 0, function* (g, p) {
    if (yield* g.yes(C, msg('Host 1 bad publicity, gain 3 and draw 1?'), p, 'draw')) {
      yield* g.badPublicity(-1)
      plus(p, 'hostedBadPub')
      g.gain(C, 3)
      yield* g.draw(C, 1)
    }
  })),
}
