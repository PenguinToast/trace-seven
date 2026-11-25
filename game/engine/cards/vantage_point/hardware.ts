import type { Definition, Effect, Game, Piece } from '../../api.ts'
import { is, mu, runCredit } from '../shared/rig.ts'

const credit: Effect = function* (g, p) {
  p.counters.credit = (p.counters.credit || 0) + 1
}

const firstEvent = (g: Game, p: Piece, t?: Piece) => is(t, 'event') && g.flags['played:event'] === 1

export const hardwareCards: Record<string, Definition> = {
  the_tungsten_tailor: {
    mod: { strength: (g, p, t) => (is(t, 'ice') ? -1 : 0) },
    when: { break: (g, p) => p.marks.used !== g.serial && g.strength(g.run!.ice!) <= 0 },
    on: {
      break: function* (g, p) {
        p.marks.used = g.serial
        g.gain('runner', 1)
      },
    },
  },
  borrowed_goods: {
    mod: { mu },
    install: function* (g) {
      if (!g.runner.tags) yield* g.tag(1)
    },
  },
  rotary: {
    mod: { mu },
    when: { breach: (g) => !!(g.run?.flags['breaching:hq'] || g.run?.flags['breaching:rd']) },
    on: {
      breach: function* (g, p) {
        if (yield* g.yes('runner', 'Take 1 tag for an additional access?', p)) {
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
              label: 'Trash Rotary · 1 click and 2 credits',
              exec: function* () {
                g.corp.clicks--
                yield* g.fund(s, 2)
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
      runStart: function* (g, p) {
        const t = yield* g.pick(
          'runner',
          'Trash a hardware from your grip for 2 hosted credits',
          g.runner.hand.filter((q) => is(q, 'hardware')),
          true,
          p,
        )
        if (t) {
          yield* g.trash(t)
          p.counters.credit = (p.counters.credit || 0) + 2
        }
      },
    },
  },
  touchstone: {
    creditFor: runCredit,
    when: { played: firstEvent },
    on: {
      played: function* (g, p) {
        p.marks.used = g.serial
        yield* credit(g, p)
      },
    },
  },
}
