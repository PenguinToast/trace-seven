import type { Definition, Effect, Piece } from '../../api.ts'
import { duringRun, orderAs } from '../../api.ts'
import {
  C,
  R,
  allCentrals,
  chargeOne,
  counter,
  draw,
  freeRun,
  gain,
  hwProg,
  install,
  mark,
  modes,
  placePower,
  prog,
  reveal,
  run,
  runAt,
  sabotage,
  searchAndInstall,
  setAsideAccess,
  trashHand,
} from '../shared/events.ts'

const coreCost: Effect = function* (g, p) {
  yield* g.damage(1, 'core', p, true)
}

export const eventCards: Record<string, Definition> = {
  chastushka: {
    play: runAt('hq'),
    on: {
      replaceBreach: function* (g) {
        if (g.run?.server === 'hq') {
          g.run.flags.noBreach = 1
          yield* sabotage(g, 4)
        }
      },
    },
  },
  running_hot: {
    payExtra: coreCost,
    play: function* (g) {
      g.runner.clicks += 3
    },
  },
  steelskin_scarring: {
    when: { selfTrash: (_g, p) => !!p.marks.trashedFromHandOrDeck },
    play: draw(R, 3),
    trash: trashHand(draw(R, 2)),
  },
  carpe_diem: {
    play: function* (g, p) {
      const s = mark(g)
      g.gain(R, 4)
      if (yield* g.yes(R, 'Run your mark?', p)) yield* g.makeRun(s, p)
    },
  },
  pinhole_threading: {
    play: freeRun,
    on: {
      replaceBreach: function* (g) {
        const r = g.run!
        r.flags.noBreach = 1
        if (r.flags.onlyAccess) return
        const q = yield* g.pick(
          R,
          'Access a card in the root of another server',
          g.servers.filter((s) => s.id !== r.server).flatMap((s) => s.root),
          false, undefined, { purpose: 'access' },
        )
        if (q) {
          r.flags.blockAgenda = 1
          yield* g.access(q)
          r.flags.blockAgenda = 0
        }
      },
    },
  },
  deep_dive: {
    canPlay: allCentrals,
    play: function* (g) {
      yield* setAsideAccess(g, 8, true)
    },
  },
  into_the_depths: {
    play: freeRun,
    on: {
      success: function* (g, p) {
        yield* modes(g, p, g.run!.flags.passed || 0, {
          'gain-4-credits': { label: 'Gain 4 credits', effect: gain(R, 4) },
          'install-a-program-from-the-stack': {
            label: 'Install a program from the stack',
            effect: function* (g) {
              yield* searchAndInstall(g, g.runner.deck.filter(prog))
            },
          },
          'charge-an-installed-card': { label: 'Charge an installed card', effect: chargeOne },
        })
      },
    },
  },
  rigging_up: {
    play: function* (g, p) {
      const q = yield* install(g, R, g.runner.hand.filter(hwProg), 3, false)
      if (q && q.counters.power > 0 && (yield* g.yes(R, 'Charge ' + q.card.title + '?', p)))
        yield* placePower(g, q)
    },
  },
  finality: {
    payExtra: coreCost,
    play: function* (g, p) {
      yield* g.makeRun('rd', p)
    },
    on: {
      success: orderAs(g => g.run?.server === 'rd' ? 'fixed' : 'noTargets', function* (g) {
        if (g.run?.server === 'rd') g.run.extra += 3
      }),
    },
  },
  katorga_breakout: {
    play: freeRun,
    on: {
      success: orderAs(g => g.runner.discard.length ? undefined : 'noTargets', function* (g) {
        const q = yield* g.pick(R, 'Return a card to the grip', g.runner.discard, false, undefined, { purpose: 'recover' })
        if (q) g.move(q, 'hand')
      }),
    },
  },
  raindrops_cut_stone: {
    play: freeRun,
    on: {
      fire: orderAs('fixed', function* (g, p) {
        counter(p, 1, 'power')
      }),
      runEnd: orderAs((_g, p) => p.counters.power ? undefined : 'fixed', function* (g, p) {
        if (p.counters.power) yield* g.draw(R, p.counters.power)
        g.gain(R, 3)
      }),
    },
  },
  concerto: {
    creditFor: (g, p) => duringRun(g) && g.run!.source === p,
    play: function* (g, p) {
      const q = g.runner.deck[0]
      if (q) {
        reveal(g, [q])
        g.move(q, 'hand')
      }
      g.store(p, q?.card.cost ?? 0)
      yield* run(g, p)
    },
  },
  reprise: {
    canPlay: (g) => !!g.flags.steal,
    play: function* (g, p) {
      const q = yield* g.pick(R, 'Return a Corp card to HQ', g.installed(C))
      if (q) {
        yield* g.uninstall(q, 'hand')
      }
      if (yield* g.yes(R, 'Run a server?', p)) yield* run(g, p)
    },
  },
  spark_of_inspiration: {
    play: function* (g) {
      const set: Piece[] = []
      while (g.runner.deck.length) {
        const q = g.runner.deck[0]
        set.push(q)
        g.move(q, 'other')
        if (prog(q)) break
      }
      reveal(g, set)
      yield* install(g, R, set.filter(prog), 10)
      for (const t of set) if (t.zone === 'other') g.move(t, 'deck')
      if (set.length) g.shuffle(R)
    },
  },
}
