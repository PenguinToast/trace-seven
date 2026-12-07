import { after, follow } from '../../effects.ts'
import { labeled, msg } from '../../messages.ts'
import { orderAs } from '../../api.ts'
import type { Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { turnLimit } from '../../turnLimits.ts'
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
        return yield* follow(g.yes('runner', msg('Take 1 tag for an additional access?'), p), rotaryOnBreachAfterYes, { g })
      },
    },
    abilities: (g, p, s, phase) =>
      s === 'corp' && phase === 'action' && g.corp.clicks && g.runner.tags && g.corp.credits >= 2
        ? [
            {
              kind: 'ability',
              ...labeled(msg('Trash Rotary · 1 click and 2 credits')),
              exec: function* () {
                return yield* follow(g.fund(s, 2, { clicks: 1, reason: 'trash' }), rotaryAbilitiesExecAfterFund, { g, p })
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
        return yield* follow(g.pick(
          'runner',
          msg('Trash a hardware from your grip for 2 hosted credits'),
          g.runner.hand.filter((q) => is(q, 'hardware')),
          true,
          p,
          { purpose: 'trash' },
        ), methuselahOnRunStartAfterPick, { g, p })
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

const rotaryOnBreachAfterYes = after('rotary', 'on-breach-after-yes',
  function* ({ g }: { g: Game }, answer: boolean): Flow {
    if (answer) {
      return yield* follow(g.tag(1), rotaryOnBreachAfterTag, { g })
    }
  })

const rotaryAbilitiesExecAfterFund = after('rotary', 'abilities-exec-after-fund',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    yield* g.trash(p)
  })

const methuselahOnRunStartAfterPick = after('methuselah', 'on-run-start-after-pick',
  function* ({ g, p }: { g: Game; p: Piece }, t: Piece | undefined): Flow {
    if (t) {
      return yield* follow(g.trash(t), methuselahOnRunStartAfterTrash, { g, p })
    }
  })

const rotaryOnBreachAfterTag = after('rotary', 'on-breach-after-tag',
  function* ({ g }: { g: Game }): Flow {
    g.run!.extra++
  })

const methuselahOnRunStartAfterTrash = after('methuselah', 'on-run-start-after-trash',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    g.store(p, 2)
  })
