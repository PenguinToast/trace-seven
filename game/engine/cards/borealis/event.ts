import { preventsDamageCost } from '../../requirements.ts'
import { addCounters } from '../shared/counters.ts'
import { choiceLabels } from '../modeLabels.ts'
import { ask, resolved, cardRule } from '../../effects.ts'
import { cardAlias, cardName, msg } from '../../messages.ts'
import { describe, termsOffer } from '../../actionTerms.ts'
import { grantAccess, replaceBreach } from '../shared/runs.ts'
import { duringRun, orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import {
  C,
  R,
  needAllCentrals,
  chargeOne,
  draw,
  freeRun,
  incomeMode,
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
const coreCostRestriction = (g: Game) => preventsDamageCost(g, 'core') ? msg('Ability blocked') : undefined
const coreCost: Effect = function* (g, p) {
  yield* g.damage(coreDamage, 'core', p, true)
}

const drawOnGripTrash = 2
const steelskin = { draw: 3 }
const carpeDiem = { credits: 4 }

const intoTheDepthsModes = defineModes('into_the_depths', 'success', (g, p) => ({
  'gain-4-credits': incomeMode(R, 4),
  'install-a-program-from-the-stack': {
    during: child => child.install || child.choice === 'install-card',
    ...termsOffer({
      effect: choiceLabels.into_the_depths['install-a-program-from-the-stack'],
      cue: 'install', detail: msg('Pay the program’s install cost.'),
    }),
    warning: () => g.runner.deck.some(t => prog(t) && g.canInstall(t)) ? undefined : msg('Shuffle only'),
    effect: function* (g) {
      yield* depthsProgram({ g })
    },
  },
  'charge-an-installed-card': {
    during: child => child.choice === 'charge' || child.event === 'powerAdded',
    ...describe(choiceLabels.into_the_depths['charge-an-installed-card'], {
      effect: msg('Charge an installed card'), detail: msg('Add 1 power counter'),
    }),
    warning: () => g.rig.some(t => t.counters.power > 0) ? undefined : msg('No card to charge'),
    effect: chargeOne,
  },
}), {
  first: passed => passed === 1 ? msg('Passed 1 ice. Choose one effect.') : msg('Passed {0} ice. Choose the first effect.', passed),
})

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
    ai: { selfCore: coreDamage },
    payExtraRestriction: coreCostRestriction,
    payExtra: coreCost,
    play: function* (g, p) {
      g.changeClicks('runner', 3, p)
    },
  },
  steelskin_scarring: {
    gripTrashDraw: drawOnGripTrash,
    ai: { drawOnGripTrash, refill: steelskin },
    when: { selfTrash: (_g, p) => !!p.marks.trashedFromHandOrDeck },
    play: draw(R, steelskin.draw),
    trash: trashHand('steelskin_scarring', msg('Draw 2 cards for trashing {0}?', cardAlias('Steelskin Scarring')), { type: 'draw', amount: drawOnGripTrash }),
  },
  carpe_diem: {
    ai: { optionalRun: 'mark', refill: carpeDiem },
    play: function* (g, p) {
      const markedServer = mark(g)
      g.gain(R, carpeDiem.credits)
      return yield* carpeDiemRunConfirm({ g, p, markedServer })
    },
  },
  pinhole_threading: {
    breachPreview: { single: 'otherRoot' },
    play: freeRun,
    on: {
      replaceBreach: function* (g, p) {
        replaceBreach(g, p)
        if (g.run!.flags.onlyAccess) return
        return yield* pinholeAccessTarget({ g, p })
      },
    },
  },
  deep_dive: {
    interrupted: (_, child) => !child.access,
    ai: { allCentrals: 'access' },
    playRestriction: needAllCentrals,
    play: function* (g, p) {
      yield* setAsideAccess(g, 8, p)
    },
  },
  into_the_depths: {
    runnerPayoff: { credits: true },
    modes: intoTheDepthsModes,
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
      return yield* riggingUpRule.resolve({ installed: null, g, p }, riggingInstall({ g }))
    },
  },
  finality: {
    ai: { access: { server: 'rd', when: 'source', cards: finalityAccess, coreDamage } },
    accessBonus: (_g, _p, { success }) => success === 'rd' ? finalityAccess : 0,
    payExtraRestriction: coreCostRestriction,
    payExtra: coreCost,
    when: { success: g => g.run?.server === 'rd' },
    play: runAt('rd', { additionalCost: msg('{0} core damage', coreDamage) }),
    on: {
      success: orderAs('fixed', function* (g) {
        grantAccess(g, finalityAccess)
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
    runnerPayoff: { draw: true, credits: true },
    play: freeRun,
    on: {
      fire: orderAs('fixed', function* (g, p) {
        addCounters(g, p, 'power')
      }),
      runEnd: orderAs((_g, p) => p.counters.power ? undefined : 'fixed', function* (g, p) {
        return yield* raindropsCutStoneRule.resolve({ g }, p.counters.power ? g.draw(R, p.counters.power) : resolved())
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
      g.store(p, q?.card.cost ?? 0, 'play')
      yield* run(g, p)
    },
  },
  reprise: {
    ai: { optionalRun: 'any' },
    playRestriction: g => g.flags.steal ? undefined : msg('Play only if you stole an agenda this turn.'),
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
      return yield* sparkOfInspirationRule.resolve({ g, set }, sparkInstall({ g, set }))
    },
  },
}

const carpeDiemRunConfirm = ask({ card: 'carpe_diem', choose: 'run-mark' },
  ({ g, p }: { g: Game; p: Piece; markedServer: string }) => g.yes(R, msg('Run your mark?'), p, 'run'),
  function* ({ g, p, markedServer }, answer): Flow {
    if (answer) yield* g.makeRun(markedServer, p)
  })

const pinholeAccessTarget = ask({ card: 'pinhole_threading', choose: 'other-root-card-to-access' },
  ({ g, p }: CardContext) => g.pick(
    R,
    msg('Access a card in the root of another server'),
    g.servers.filter((s) => s.id !== g.run!.server).flatMap((s) => s.root),
    false, p, { purpose: 'access', hint: msg('If you find an agenda, you can’t steal or trash it on this access.') },
  ),
  function* ({ g, p }, q): Flow {
    if (q) yield* g.access(q, { protectAgenda: p })
  })

const riggingUpRule = cardRule('rigging_up', function* (state: CardContext & { installed: Piece | null }): Flow {
  const { g, p } = state
  const q = state.installed ?? undefined
  if (q && q.counters.power > 0)
    return yield* riggingChargeConfirm({ g, p, q })
}, { owns: child => child.choice === 'install-card' || child.install }, undefined, (state, event) => {
  if (event.kind === 'installed') state.installed = event.card
})

const katorgaReturnCardTarget = ask({ card: 'katorga_breakout', choose: 'heap-card-to-return-to-grip' },
  ({ g }: { g: Game }) => g.pick(R, msg('Return a card to the grip'), g.runner.discard, false, undefined, { purpose: 'recover' }),
  function* ({ g }, q): Flow {
    if (q) g.move(q, 'hand')
  })

const raindropsCutStoneRule = cardRule('raindrops_cut_stone', function* ({ g }: { g: Game }): Flow {
  g.gain('runner', 3)
}, { owns: child => child.draw })

const repriseUninstallTarget = ask({ card: 'reprise', choose: 'corp-card-to-return-to-hq' },
  ({ g }: CardContext) => g.pick(R, msg('Return a Corp card to HQ'), g.installed(C)),
  function* ({ g, p }, q): Flow {
    return yield* repriseRule.resolve({ g, p }, q ? g.uninstall(q, 'hand') : resolved())
  })

const sparkOfInspirationRule = cardRule('spark_of_inspiration', function* ({ g, set }: { g: Game; set: Piece[] }): Flow {
    for (const t of set) if (t.zone === 'other') g.move(t, 'deck')
    if (set.length) g.shuffle(R)
  }, { owns: child => child.choice === 'install-card' || child.install })

const repriseRunConfirm = ask({ card: 'reprise', choose: 'make-run' },
  ({ g, p }: CardContext) => g.yes(R, msg('Run a server?'), p, 'run'),
  function* ({ g, p }, answer): Flow {
    if (answer) yield* run(g, p)
  })

const riggingChargeConfirm = ask({ card: 'rigging_up', choose: 'charge-installed-card' },
  ({ g, p, q }: { g: Game; p: Piece; q: Piece }) => g.yes(R, msg('Charge {0}?', cardName(q)), p),
  function* ({ g, q }, charge): Flow {
    if (charge) yield* placePower(g, q)
  })
const repriseRule = cardRule('reprise', function* ({ g, p }: CardContext): Flow {
    return yield* repriseRunConfirm({ g, p })
  }, child => child.uninstall)

const riggingInstall = defineInstall('rigging_up', R, ({ g }) => ({
  cards: g.runner.hand.filter(hwProg), discount: 3, optional: false,
}))

const sparkInstall = defineInstall('spark_of_inspiration', R, ({ g, set }: { g: Game; set: Piece[] }) => ({
  cards: set.filter(prog), discount: 10,
}))

const depthsProgram = searchAndInstall('into_the_depths', ({ g }) => ({
  cards: g.runner.deck.filter(prog), prompt: msg('Install a program from the stack?'),
}))
