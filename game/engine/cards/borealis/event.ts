import { cardName, labeled, msg } from '../../messages.ts'
import type { Definition, Effect, Piece } from '../../api.ts'
import { replaceBreach } from '../shared/runs.ts'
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

const finalityAccess = 3
const coreDamage = 1
const coreCost: Effect = function* (g, p) {
  yield* g.damage(coreDamage, 'core', p, true)
}

export const eventCards: Record<string, Definition> = {
  chastushka: {
    breachPreview: { from: 'hq' },
    play: runAt('hq'),
    when: { replaceBreach: g => g.run?.server === 'hq' },
    on: {
      replaceBreach: function* (g, p) {
        replaceBreach(g, p)
        yield* sabotage(g, 4)
      },
    },
  },
  running_hot: {
    payExtra: coreCost,
    play: function* (g, p) {
      g.changeClicks('runner', 3, p)
    },
  },
  steelskin_scarring: {
    when: { selfTrash: (_g, p) => !!p.marks.trashedFromHandOrDeck },
    play: draw(R, 3),
    trash: trashHand(msg('Draw 2 cards for trashing Steelskin Scarring?'), draw(R, 2)),
  },
  carpe_diem: {
    play: function* (g, p) {
      const s = mark(g)
      g.gain(R, 4)
      if (yield* g.yes(R, msg('Run your mark?'), p)) yield* g.makeRun(s, p)
    },
  },
  pinhole_threading: {
    breachPreview: { single: 'otherRoot' },
    play: freeRun,
    on: {
      replaceBreach: function* (g, p) {
        const r = g.run!
        replaceBreach(g, p)
        if (r.flags.onlyAccess) return
        const q = yield* g.pick(
          R,
          msg('Access a card in the root of another server'),
          g.servers.filter((s) => s.id !== r.server).flatMap((s) => s.root),
          false, p, { purpose: 'access', hint: msg('If you find an agenda, you can’t steal or trash it on this access.') },
        )
        if (q) {
          if (q.card.type === 'agenda') r.protectedAccess = { card: q, source: p.card.title }
          yield* g.access(q)
          delete r.protectedAccess
        }
      },
    },
  },
  deep_dive: {
    ai: { allCentrals: 'access' },
    canPlay: allCentrals,
    play: function* (g, p) {
      yield* setAsideAccess(g, 8, p)
    },
  },
  into_the_depths: {
    play: freeRun,
    when: { success: g => !!g.run?.flags.passed },
    on: {
      success: function* (g, p) {
        const passed = g.run!.flags.passed || 0
        yield* modes(g, p, passed, {
          'gain-4-credits': { ...labeled(msg('Gain 4₡')), effect: gain(R, 4) },
          'install-a-program-from-the-stack': {
            ...labeled(msg('Install a program from the stack')),
            warning: () => g.runner.deck.some(t => prog(t) && g.canInstall(t)) ? undefined : msg('Shuffle only'),
            effect: function* (g) {
              yield* searchAndInstall(g, g.runner.deck.filter(prog), 0, undefined, msg('Install a program from the stack?'))
            },
          },
          'charge-an-installed-card': {
            ...labeled(msg('Charge · add 1 power counter')),
            warning: () => g.rig.some(t => t.counters.power > 0) ? undefined : msg('No card to charge'),
            effect: chargeOne,
          },
        }, { first: passed === 1 ? msg('Passed 1 ice. Choose one effect.') : msg('Passed {0} ice. Choose the first effect.', passed) })
      },
    },
  },
  rigging_up: {
    play: function* (g, p) {
      const q = yield* install(g, R, g.runner.hand.filter(hwProg), 3, false)
      if (q && q.counters.power > 0 && (yield* g.yes(R, msg('Charge {0}?', cardName(q.card.title)), p)))
        yield* placePower(g, q)
    },
  },
  finality: {
    ai: { access: { server: 'rd', when: 'source', cards: finalityAccess, coreDamage } },
    accessBonus: (_g, _p, { success }) => success === 'rd' ? finalityAccess : 0,
    payExtra: coreCost,
    when: { success: g => g.run?.server === 'rd' },
    play: function* (g, p) {
      yield* g.makeRun('rd', p)
    },
    on: {
      success: orderAs('fixed', function* (g) {
        g.run!.extra += finalityAccess
      }),
    },
  },
  katorga_breakout: {
    play: freeRun,
    on: {
      success: orderAs(g => g.runner.discard.length ? undefined : 'noTargets', function* (g) {
        const q = yield* g.pick(R, msg('Return a card to the grip'), g.runner.discard, false, undefined, { purpose: 'recover' })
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
      const q = yield* g.pick(R, msg('Return a Corp card to HQ'), g.installed(C))
      if (q) {
        yield* g.uninstall(q, 'hand')
      }
      if (yield* g.yes(R, msg('Run a server?'), p)) yield* run(g, p)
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
