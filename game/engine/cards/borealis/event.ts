import { ask, after, follow, resolved } from '../../effects.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { replaceBreach } from '../shared/runs.ts'
import { duringRun, orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece, Run } from '../../api.ts'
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
  defineInstall,
  mark,
  defineModes,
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
    trash: trashHand('steelskin_scarring', msg('Draw 2 cards for trashing Steelskin Scarring?'), { type: 'draw', amount: 2 }),
  },
  carpe_diem: {
    play: function* (g, p) {
      const s = mark(g)
      g.gain(R, 4)
      return yield* carpeDiemRunConfirm({ g, p, s })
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
        return yield* pinholeAccessTarget({ g, p, r })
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
        yield* intoTheDepthsModes(g, p, passed)
      },
    },
  },
  rigging_up: {
    play: function* (g, p) {
      return yield* follow(riggingInstall({ g }), riggingOfferCharge, { g, p })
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
        return yield* katorgaReturnCardTarget({ g })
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
        return yield* follow(p.counters.power ? g.draw(R, p.counters.power) : resolved(), raindropsGainCredits, { g })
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
      return yield* repriseUninstallTarget({ g, p })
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
      return yield* follow(sparkInstall({ g, set }), sparkReturnCards, { g, set })
    },
  },
}

const carpeDiemRunConfirm = ask('carpe_diem', 'confirm-run',
  ({ g, p }: { g: Game; p: Piece; s: string }) => g.yes(R, msg('Run your mark?'), p),
  function* ({ g, p, s }, answer): Flow {
    if (answer) yield* g.makeRun(s, p)
  })

const pinholeAccessTarget = ask('pinhole_threading', 'target-access',
  ({ g, p, r }: { g: Game; p: Piece; r: Run }) => g.pick(
    R,
    msg('Access a card in the root of another server'),
    g.servers.filter((s) => s.id !== r.server).flatMap((s) => s.root),
    false, p, { purpose: 'access', hint: msg('If you find an agenda, you can’t steal or trash it on this access.') },
  ),
  function* ({ g, p, r }, q): Flow {
    if (q) {
      if (q.card.type === 'agenda') r.protectedAccess = { card: q, source: p.id }
      return yield* follow(g.access(q), pinholeClearProtection, { r })
    }
  })

const riggingOfferCharge = after('rigging_up', 'offer-charge',
  function* ({ g, p }: CardContext, q: Piece | undefined): Flow {
    if (q && q.counters.power > 0)
      return yield* riggingChargeConfirm({ g, p, q })
  })

const katorgaReturnCardTarget = ask('katorga_breakout', 'target-return-card',
  ({ g }: { g: Game }) => g.pick(R, msg('Return a card to the grip'), g.runner.discard, false, undefined, { purpose: 'recover' }),
  function* ({ g }, q): Flow {
    if (q) g.move(q, 'hand')
  })

const raindropsGainCredits = after('raindrops_cut_stone', 'gain-credits',
  function* ({ g }: { g: Game }): Flow {
    g.gain(R, 3)
  })

const repriseUninstallTarget = ask('reprise', 'target-uninstall',
  ({ g }: CardContext) => g.pick(R, msg('Return a Corp card to HQ'), g.installed(C)),
  function* ({ g, p }, q): Flow {
    return yield* follow(q ? g.uninstall(q, 'hand') : resolved(), repriseReturned, { g, p })
  })

const sparkReturnCards = after('spark_of_inspiration', 'return-cards',
  function* ({ g, set }: { g: Game; set: Piece[] }): Flow {
    for (const t of set) if (t.zone === 'other') g.move(t, 'deck')
    if (set.length) g.shuffle(R)
  })

const pinholeClearProtection = after('pinhole_threading', 'clear-protection',
  function* ({ r }: { r: Run }): Flow {
    delete r.protectedAccess
  })

const repriseRunConfirm = ask('reprise', 'confirm-run',
  ({ g, p }: CardContext) => g.yes(R, msg('Run a server?'), p),
  function* ({ g, p }, answer): Flow {
    if (answer) yield* run(g, p)
  })

const riggingChargeConfirm = ask('rigging_up', 'confirm-charge-installed',
  ({ g, p, q }: { g: Game; p: Piece; q: Piece }) => g.yes(R, msg('Charge {0}?', cardName(q.card.title)), p),
  function* ({ g, q }, charge): Flow {
    if (charge) yield* placePower(g, q)
  })
const repriseReturned = after('reprise', 'offer-run',
  function* ({ g, p }: CardContext): Flow {
    return yield* repriseRunConfirm({ g, p })
  })

const intoTheDepthsModes = defineModes('into_the_depths', (g, p) => ({
  'gain-4-credits': { ...labeled(msg('Gain 4₡')), effect: gain(R, 4) },
  'install-a-program-from-the-stack': {
    ...labeled(msg('Install a program from the stack')),
    warning: () => g.runner.deck.some(t => prog(t) && g.canInstall(t)) ? undefined : msg('Shuffle only'),
    effect: function* (g) {
      yield* depthsProgram({ g })
    },
  },
  'charge-an-installed-card': {
    ...labeled(msg('Charge · add 1 power counter')),
    warning: () => g.rig.some(t => t.counters.power > 0) ? undefined : msg('No card to charge'),
    effect: chargeOne,
  },
}), {
  first: passed => passed === 1 ? msg('Passed 1 ice. Choose one effect.') : msg('Passed {0} ice. Choose the first effect.', passed),
})

const riggingInstall = defineInstall('rigging_up', R, ({ g }) => ({
  cards: g.runner.hand.filter(hwProg), discount: 3, optional: false,
}))

const sparkInstall = defineInstall('spark_of_inspiration', R, ({ g, set }: { g: Game; set: Piece[] }) => ({
  cards: set.filter(prog), discount: 10,
}))

const depthsProgram = searchAndInstall('into_the_depths', ({ g }) => ({
  cards: g.runner.deck.filter(prog), prompt: msg('Install a program from the stack?'),
}))
