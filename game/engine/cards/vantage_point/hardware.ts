import { labeled, msg } from '../../messages.ts'
import { orderAs } from '../../api.ts'
import { turnLimit } from '../../turnLimits.ts'
import type { Definition, Effect, Game, Piece } from '../../api.ts'
import { earn, is, mu, runCredit } from '../shared/rig.ts'

const credit: Effect = function* (g, p) {
  g.store(p, 1)
}

const firstEvent = (g: Game, p: Piece, t?: Piece) => is(t, 'event') && g.flags['played:event'] === 1

export const hardwareCards: Record<string, Definition> = {
  the_tungsten_tailor: {
    turnLimits: [turnLimit('Weak ice credit', g => g.flags.brokeWeakIce)],
    mod: { strength: (g, p, t) => (is(t, 'ice') ? -1 : 0) },
    when: { break: (g) => !!g.run?.boosts.firstWeakBreak },
    on: { break: earn(1) },
  },
  borrowed_goods: {
    mod: { mu },
    install: orderAs(g => g.runner.tags ? 'noTargets' : undefined, function* (g) {
      if (!g.runner.tags) yield* g.tag(1)
    }),
  },
  rotary: {
    ai: { access: { cards: 1 } },
    tagsBeforeAccess: () => true,
    accessBonus: () => 1,
    mod: { mu },
    when: { breach: (g) => !!(g.run?.flags['breaching:hq'] || g.run?.flags['breaching:rd']) },
    on: {
      breach: function* (g, p) {
        if (yield* g.yes('runner', msg('Take 1 tag for an additional access?'), p)) {
          yield* g.tag(1)
          g.run!.extra++
        }
      },
    },
    abilities: (g, p, s, phase) =>
      s === 'corp' && phase === 'action' && g.corp.clicks && g.runner.tags && g.corp.credits >= 2
        ? [
            {
              kind: 'ability',
              ...labeled(msg('Trash Rotary · 1 click and 2 credits')),
              exec: function* () {
                yield* g.fund(s, 2, { clicks: 1, reason: 'trash' })
                yield* g.trash(p)
              },
            },
          ]
        : [],
  },
  methuselah: {
    mod: { mu },
    creditFor: runCredit,
    on: {
      runStart: orderAs(g => g.runner.hand.length ? undefined : 'unavailable', function* (g, p) {
        const t = yield* g.pick(
          'runner',
          msg('Trash a hardware from your grip for 2 hosted credits'),
          g.runner.hand.filter((q) => is(q, 'hardware')),
          true,
          p,
          { purpose: 'trash' },
        )
        if (t) {
          yield* g.trash(t)
          g.store(p, 2)
        }
      }),
    },
  },
  touchstone: {
    turnLimits: [turnLimit('Event credit', g => g.flags['played:event'])],
    creditFor: runCredit,
    when: { played: firstEvent },
    on: {
      played: orderAs('fixed', function* (g, p) {
        p.marks.used = g.serial
        yield* credit(g, p)
      }),
    },
  },
}
