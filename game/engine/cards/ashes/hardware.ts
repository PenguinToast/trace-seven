import { publicQuote } from '../shared/abilityDisplay.ts'
import { needTag } from '../shared/events.ts'
import { needPayment } from '../../requirements.ts'
import { needUnused, needOwnTurn, needCards } from '../../activated.ts'
import { placeOnDeck } from '../shared/deck.ts'
import { publicQuestion } from '../../publicQuestion.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardAlias, cardName, creditMessage, joinMessages, msg } from '../../messages.ts'
import { trashMode } from '../shared/resources.ts'
import { removeTag, trashSelf } from '../shared/abilityRules.ts'
import { combinedCost, describe } from '../../actionTerms.ts'
import * as L from '../../logMessages.ts'
import { selectCards } from '../shared/selection.ts'
import { changeRunStrength } from '../shared/ice.ts'
import { publicCard } from '../../projection.ts'
import { def, prevented, preventRunEnd } from '../../pieces.ts'
import { installFee } from '../../installPlan.ts'
import { optionalWhen, orderAs, registry } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { toolBreak } from '../../breakers.ts'
import { cardBreakLock, iceProtection } from '../../breakRequirements.ts'
import { firstRunEvent, turnLimit } from '../../turnLimits.ts'
import {
  accessBonus,
  once,
  at,
  both,
  earn,
  faced,
  firstTrash,
  ice,
  is,
  money,
  mu,
  oneCard,
  own,
  paid,
  pay,
  program,
  remove,
} from '../shared/rig.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'

const swiftClicks = 1

// Flip Switch is a paid interrupt. Choosing the copy pays the trash cost.
const switches = (g: Game) =>
  g.activeCards('runner').filter(q => q.id === 'flip_switch' && def(q).on?.beforeTrace)

const companionIncome = 1
const keiko: Effect = orderAs('fixed', function* (g, p) {
  g.gain('runner', companionIncome)
  p.marks.used = g.serial
})

const heapSwapDiscount = 3
const gachapon = { top: 6, discount: 2, keep: 3 }
const qLoopCost = 1
const devilCharm = { kind: 'weaken', amount: 6, onEncounter: true } as const
const boomerang = { kind: 'break', amount: 2, target: 'marked' } as const

export const hardwareCards: Record<string, Definition> = {
  demolisher: {
    ai: { trashDiscount: 1, trashRefund: 1 },
    runnerPayoff: { credits: true },
    turnLimits: [turnLimit('Trash refund', g => g.flags.runnerTrash)],
    mod: { mu, trashCost: () => -1 },
    when: { trash: firstTrash },
    on: { trash: earn(1) },
  },
  flip_switch: {
    smartStop: ctx => ctx.option.abilityMode === 'remove-tag'
      ? runnerTiming.tagRemoval(ctx)
      : runnerTiming.jackOut(ctx),
    onSmartPass: runnerTiming.passTagRemoval,

    abilities: both(
      trashMode('jack-out', { effect: msg('Jack out'), cue: 'return' },
        ({ ability, g }, payment) => flipSwitchRule.resolve({ ability, g }, payment), 0, (g, p) => needOwnTurn(g, p) ?? (g.run ? undefined : msg('Only during a run.'))),
      trashMode('remove-tag', removeTag.terms,
        (state, payment) => flipSwitchRule.resolve(state, payment), 0, (g, p) => needOwnTurn(g, p) ?? needTag(g)),
    ),
    when: { beforeTrace: (g, p) => own(g) && !!g.flags.trace && switches(g)[0] === p },
    on: {
      beforeTrace: function* (g, p, t) {
        const copies = switches(g)
        if (copies.length > 1)
          return yield* selectSwitchTarget({ g, p, t })
        return yield* confirmSwitchConfirm({ g, p, t })
      },
    },
  },
  lucky_charm: {
    orderText: { wouldEndRun: msg('May remove from the game to continue.') },
    mod: { interceptEndRun: (g) => (g.flags['success:hq'] ? 1 : 0) },
    when: {
      wouldEndRun: (g) => !!g.flags['success:hq'] && !g.run?.flags.runnerEnd && !g.run?.preventEnd,
    },
    on: {
      wouldEndRun: orderAs(g => g.run?.preventEnd ? 'inert' : undefined, function* (g, p, t) {
        if (g.run?.preventEnd) return
        return yield* removeLuckyCharmConfirm({ g, p, t })
      }),
    },
  },
  masterwork_v37: {
    turnLimits: [turnLimit('Draw on hardware install', g => g.flags['install:hardware'])],
    mod: { mu },
    when: { install: (g, p, t) => is(t, 'hardware') && g.flags['install:hardware'] === 1 },
    on: {
      install: oneCard,
      runStart: orderAs(g => g.runner.hand.length ? undefined : 'unavailable', function* (g, p) {
        return yield* masterworkInstallTarget({ g, p })
      }),
    },
  },
  supercorridor: {
    runnerPayoff: { credits: true },
    mod: { mu: () => 2, handSize: () => 1 },
    when: { turnEnd: own },
    on: {
      turnEnd: publicQuestion({ card: 'supercorridor', choose: 'gain-credits' }, {
        optionalWhen: g => g.corp.credits === g.runner.credits,
        offer: supercorridorChoices,
        resolve: function* ({ g }, answer): Flow {
          if (answer)
            g.gain('runner', 2)
        },
      }),
    },
  },
  devil_charm: {
    ai: { discount: devilCharm },
    strengthReminder: msg('This ice gets −6 strength for the rest of the run.'),
    on: {
      encounter: function* (g, p, t) {
        if (t) return yield* removeDevilCharmConfirm({ g, p, t })
      },
    },
  },
  gachapon: {
    responseInstall: 'top',
    smartStop: runnerTiming.installWindow,

    abilities: paid(
      {
        cost: trashSelf.cost, cue: 'install', effect: msg('Set aside the top {0} stack cards faceup', gachapon.top),
        detail: msg('You may install 1 program or virtual resource for {0}₡ less. Shuffle {1} back. Remove the rest from the game.', gachapon.discount, gachapon.keep),
      },
      function* (g, p) {
        return yield* gachaponRule.resolve({ cost: 'trash', g, p }, trashSelf.pay(g, p))
      },
      g => needCards(g.runner.deck, msg('Stack')),
      'See top 6',
    ),
  },
  keiko: {
    creditRewardIncome: companionIncome,
    creditReward: (g, p, source) => !g.flags.companion && once(g, p) && is(source, 'companion'),
    turnLimits: [turnLimit('Companion credit', g => g.flags.companion)],
    mod: { mu: () => 2 },
    when: {
      install: (g, p, t) => is(t, 'companion') && g.flags.companion === 1 && once(g, p),
      spendInstalled: (g, p) => g.flags.spentCompanion === 1 && once(g, p),
    },
    on: { install: keiko, spendInstalled: keiko },
  },
  boomerang: {
    ai: { discount: boomerang },
    choice: (g, p) => {
      const card = ice(g).find(t => p.marks[t.uid])
      if (!card) return
      if (iceProtection(g, p, card))
        return { card, effect: msg('Still linked. {0} can’t break this ice while it’s protected from Runner cards.', cardName(p)) }
      if (cardBreakLock(g, p))
        return { card, effect: msg('Still linked. {0} can’t break subroutines right now.', cardName(p)) }
      return { card, effect: msg('Trash to break up to 2 subroutines on this ice.') }
    },
    playWarning: g => ice(g).length ? undefined : msg('No ice to choose'),
    install: orderAs(g => ice(g).length ? 'assignment' : 'fixed', function* (g, p) {
      return yield* boomerangMarkIceTarget({ g, p })
    }),
    abilities: toolBreak(
      describe(msg('Trash {0} to break up to 2 subroutines', cardAlias('Boomerang')), {
        effect: msg('Break up to {0} subroutines', boomerang.amount), cost: trashSelf.cost,
        detail: msg('If this run succeeds, you may shuffle a copy from your heap into your stack when it ends.'),
      }), boomerang.amount, msg('Trash'),
      function* (g, p) {
        return yield* boomerangRule.resolve({ g, p }, trashSelf.pay(g, p))
      },
      { target: (g, p) => !p.marks.chosen || p.marks[g.run!.ice!.uid] ? undefined : msg('Only on the chosen ice.') },
    ),
    when: { runEnd: (g, p) => !!g.run?.successful && !!p.marks.returnCopy },
    on: {
      runEnd: orderAs((g, p) => g.runner.discard.some(t => t.id === p.id) ? undefined : 'unavailable', function* (g, p) {
        return yield* boomerangShuffleBackTarget({ g, p })
      }),
    },
  },
  mu_safecracker: {
    stealthCost: true,
    accessBonus: (g, p, { success, server }) => {
      const cost = server === 'hq' ? 1 : 2
      return server === success && money(g, p, true) >= cost ? { cards: 1, cost } : 0
    },
    when: { success: g => at('hq')(g) || at('rd')(g) },
    on: {
      success: optionalWhen((g, p) => money(g, p, true) >= (at('rd')(g) ? 2 : 1), function* (g, p) {
        const stealthCost = at('rd')(g) ? 2 : 1
        return yield* safecrackerPayStealthConfirm({ g, p, stealthCost })
      }),
    },
  },
  prognostic_q_loop: {
    turnLimits: [
      turnLimit('Stack preview', g => g.flags.runs),
      turnLimit('Reveal and install'),
    ],
    responseInstall: 'top',
    smartStop: runnerTiming.installWindow,

    when: { runStart: (g) => g.flags.runs === 1 },
    on: {
      runStart: optionalWhen(g => g.runner.deck.length > 0, function* (g, p) {
        return yield* qLoopLookAtStackConfirm({ g, p })
      }),
    },
    abilities: paid(
      {
        cost: msg('Pay {0}₡', qLoopCost), effect: msg('Reveal the top card of your stack'),
        detail: msg('If it’s a program or hardware, you may pay to install it.'),
      },
      function* (g, p) {
        p.marks.used = g.serial
        return yield* prognosticQLoopRule.resolve({ g }, pay(g, p, qLoopCost))
      },
      (g, p) => needUnused(g, p) ?? needPayment(g, 'runner', qLoopCost, 'ability', p) ?? needCards(g.runner.deck, msg('Stack')),
      'Reveal 1₡',
    ),
  },
  aniccam: {
    turnLimits: [turnLimit('Draw on event trash', g => g.flags.trashedEvents)],
    mod: { mu },
    when: { trash: (g, p, t) => is(t, 'event') && g.flags.trashedEvents === 1 },
    on: { trash: oneCard },
  },
  simulchip: {
    ai: { heapSwapDiscount },
    responseInstall: g => ({
      targets: [...g.runner.discard, ...(g.flags.trashedProgram ? [] : g.rig)].filter(program),
      costWaived: !!g.flags.trashedProgram,
    }),
    smartStop: runnerTiming.installWindow,

    abilities: paid(
      publicQuote(g => ({
        cost: g.flags.trashedProgram ? trashSelf.cost : combinedCost(trashSelf.cost, msg('Trash a program')),
        effect: msg('Install a program from your heap for {0}₡ less', heapSwapDiscount), cue: 'install',
      })),
      function* (g, p) {
        if (!g.flags.trashedProgram) {
          return yield* simulchipProgramTarget({ g, p })
        }
        return yield* trashSimulchip({ g, p })
      },
      g => g.flags.trashedProgram || g.rig.some(program) ? undefined : msg('Requires an installed program.'),
      'Install',
    ),
  },
  buffer_drive: {
    turnLimits: [turnLimit('Return to stack bottom', g => g.flags.firstStackOrGripTrash)],
    smartStop: runnerTiming.beforeStackDraw,

    oncePerTrash: true,
    abilities: paid(
      publicQuote((_g, p) => ({
        cost: msg('Remove {0} from the game', cardName(p)), cue: 'remove',
        effect: msg('Put a heap card on top of your stack'),
      })),
      function* (g, p) {
        remove(g, p)
        return yield* bufferDriveReturnToTopTarget({ g, p })
      },
      g => needCards(g.runner.discard, msg('Heap')),
      'To stack',
    ),
    when: {
      trash: (g, p, t) =>
        t?.owner === 'runner' && !!t.marks.trashedFromHandOrDeck &&
        t.marks.trashBatch === g.flags.firstStackOrGripTrash,
    },
    on: {
      trash: function* (g, p) {
        return yield* bufferDriveReturnToBottomTarget({ g, p })
      },
    },
  },
  swift: {
    firstRunEventRefund: swiftClicks,
    turnLimits: [turnLimit('Click refund', g => g.flags.playedRunEvent)],
    mod: { mu },
    // By the played window, this event has already been counted.
    when: { played: (g, _p, t) => firstRunEvent(t?.card, g.flags.playedRunEvent) },
    on: {
      played: orderAs('fixed', function* (g, p) {
        g.changeClicks('runner', swiftClicks, p)
      }),
    },
  },
}

type FlipSwitchProgress =
  | { g: Game; ability: 'jack-out' }
  | { g: Game; p: Piece; ability: 'remove-tag' }
  | { g: Game; tool: Piece; ability: 'trace' }
const flipSwitchRule = cardRule('flip_switch', function* (state: FlipSwitchProgress): Flow {
  switch (state.ability) {
    case 'jack-out': return yield* state.g.jackOut()
    case 'remove-tag': return yield* removeTag.apply(state.g, state.p)
    case 'trace': {
      const { g, tool } = state
      g.flags.trace = 0
      prevented(g, tool, L.text('Base trace reduced to {n}', { n: 0 }))
      return
    }
  }
}, child => child.trash)

const masterworkInstallTarget = ask({ card: 'masterwork_v37', choose: 'hardware-to-install' },
  ({ g, p }: CardContext) => g.pick(
    'runner',
    msg('Install hardware for 1 credit more?'),
    g.runner.hand.filter((t) => is(t, 'hardware') && g.canInstall(t, -1)),
    true,
    p,
    { installDiscount: -1 },
  ),
  function* ({ g }, q): Flow {
    if (q) yield* g.install(q, undefined, -1)
  })

function supercorridorChoices({ g, p }: CardContext, mode?: 'preview') {
  return g.yes('runner', mode === 'preview' ? {
    prompt: msg('Gain 2 credits if your credit pools match?'),
    yes: msg('Gain 2 credits'), no: msg('Decline'),
  } : msg('Gain 2 credits?'), p)
}

type GachaponProgress =
  | CardContext & { cost: 'trash' }
  | CardContext & { setAside: Piece[]; cost: 'install' }
const gachaponRule = cardRule('gachapon', function* (state: GachaponProgress): Flow {
  switch (state.cost) {
    case 'trash': {
      const { g, p } = state
      const setAside = g.runner.deck.slice(0, gachapon.top)
      for (const t of setAside) faced(g, t)
      return yield* gachaponInstallTarget({ g, p, setAside })
    }
    case 'install': {
      return yield* chooseGachaponCards(state)
    }
  }
}, child =>
  child.trash ? { cost: 'trash' } :
  child.install ? { cost: 'install' } :
  false)

const boomerangMarkIceTarget = ask({ card: 'boomerang', choose: 'ice-to-mark' },
  ({ g, p }: CardContext) => g.pick('runner', msg('Mark ice for {0}', cardName(p)), ice(g), false, p, { purpose: 'markIce' }),
  function* ({ g, p }, q): Flow {
    // Resolving the install ability restricts use even when there was
    // no ice to choose. Turning faceup without installing is different.
    p.marks.chosen = 1
    if (q) {
      p.marks[q.uid] = 1
      const effect = publicCard(q) ? L.card(q) : g.hiddenMessage(q)
      g.log(L.runner(L.text('{card} targets {effect}', { card: L.card(p), effect })))
    }
  })

const boomerangRule = cardRule('boomerang', function* ({ g, p }: CardContext): Flow {
    (g.run!.deferred ??= []).push(p.snapshot({ marks: { returnCopy: 1 } }))
  }, child => child.trash)

const boomerangShuffleBackTarget = ask({ card: 'boomerang', choose: 'copy-to-shuffle-into-stack' },
  ({ g, p }: CardContext) => g.pick(
    'runner',
    msg('Shuffle a copy of {0} into the stack', cardName(p)),
    g.runner.discard.filter((t) => t.id === p.id),
    true,
    p,
  ),
  function* ({ g }, q): Flow {
    if (q) {
      g.move(q, 'deck')
      g.shuffle('runner', { from: 'discard', count: 1 })
    }
  })

const safecrackerPayStealthConfirm = ask({ card: 'mu_safecracker', choose: 'pay-stealth-for-access' },
  ({ g, p, stealthCost }: { g: Game; p: Piece; stealthCost: 1 | 2 }) => g.yes('runner', msg('Pay {0} for an extra access?', creditMessage(stealthCost, 'stealth')), p),
  function* ({ g, p, stealthCost }, answer): Flow {
    if (answer) return yield* muSafecrackerRule.resolve({ g, p, stealthCost }, g.fund('runner', stealthCost, { purpose: 'stealth', target: p, receipt: 'included' }))
  })

const qLoopLookAtStackConfirm = ask({ card: 'prognostic_q_loop', choose: 'inspect-stack' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Privately look at the top 2 cards of your stack?'), p),
  function* ({ g }, answer): Flow {
    if (answer) g.lookAtTop('runner', g.runner.deck.slice(0, 2), { revealed: true })
  })

const prognosticQLoopRule = cardRule('prognostic_q_loop', function* ({ g }: { g: Game }): Flow {
    const q = g.runner.deck[0]
    g.revealCards('runner', [q])
    if ((program(q) || is(q, 'hardware')) && g.canInstall(q))
      return yield* installRevealedConfirm({ g, q })
  }, { owns: child => child.paying })

type SimulchipProgress =
  | CardContext & { cost: 'hardware' }
  | Hardware & { cost: 'program' }
const simulchipRule = cardRule('simulchip', function* (state: SimulchipProgress): Flow {
  switch (state.cost) {
    case 'hardware': {
      const { g, p } = state
      return yield* simulchipInstallTarget({ g, p })
    }
    case 'program': {
      return yield* trashSimulchip(state)
    }
  }
}, child => child.trash)

const bufferDriveReturnToTopTarget = ask({ card: 'buffer_drive', choose: 'heap-card-to-top-of-stack' },
  ({ g, p }: CardContext) => g.pick(
    'runner',
    msg('Return a card to the top of your stack'),
    g.runner.discard,
    false,
    p,
    { purpose: 'recover', verb: 'To top' },
  ),
  function* ({ g }, q): Flow {
    if (q) placeOnDeck(g, q, 'top')
  })

const bufferDriveReturnToBottomTarget = ask({ card: 'buffer_drive', choose: 'trashed-card-to-bottom-of-stack' },
  ({ g, p }: CardContext) => {
    const cards = g.runner.discard.filter(c => c.marks.trashedFromHandOrDeck && c.marks.trashBatch === g.flags.firstStackOrGripTrash)
    return g.pick(
      'runner',
      msg('Move one to the bottom of your stack?'),
      cards,
      true,
      p,
      {
        purpose: 'recover', verb: 'To bottom', declineLabel: 'Leave in heap',
        hint: cards.some(t => registry[t.id].trash) ? msg('Moving it now cancels any unresolved trash ability on that card.') : undefined,
      },
    )
  },
  function* ({ g }, q): Flow {
    if (q) placeOnDeck(g, q, 'bottom')
  })

const gachaponInstallTarget = ask({ card: 'gachapon', choose: 'set-aside-card-to-install' },
  ({ g, p, setAside }: CardContext & { setAside: Piece[] }) => g.pick(
    'runner',
    msg('Install one for 2₡ less?'),
    setAside.filter(
      (t) => (program(t) || (is(t, 'resource') && is(t, 'virtual'))) && g.canInstall(t, gachapon.discount),
    ),
    true,
    p,
    {
      installDiscount: gachapon.discount, declineLabel: 'Skip install',
      hint: setAside.length > gachapon.keep ? msg('Next, shuffle 3 back into your stack. Remove any cards left over from the game.') : msg('Any cards left over go back into your stack.'),
    },
  ),
  function* ({ g, p, setAside }, q): Flow {
    if (!q) return yield* chooseGachaponCards({ g, p, setAside })
    setAside.splice(setAside.indexOf(q), 1)
    return yield* gachaponRule.resolve({ cost: 'install', g, p, setAside }, g.install(q, undefined, gachapon.discount))
  })

function* chooseGachaponCards({ g, p, setAside }: CardContext & { setAside: Piece[] }): Flow {
  return yield* gachaponKeep({ g, p, setAside })
}

const muSafecrackerRule = cardRule('mu_safecracker', function* ({ g, p, stealthCost }: { g: Game; p: Piece; stealthCost: 1 | 2 }): Flow {
    const entry = g.effect('payment', L.line('runner', 'economy', accessBonus(g, 1, L.credits(stealthCost, true)), L.card(p)))
    g.claimPayment(entry)
    const key = 'bonus:' + g.run!.server
    g.run!.flags[key] = (g.run!.flags[key] || 0) + 1
  }, { owns: child => child.pays('runner', child.source, undefined, 'stealth'),
    allows: (child, state) => child.pays('runner', state.p, state.stealthCost, 'stealth') })

const simulchipInstallTarget = ask({ card: 'simulchip', choose: 'program-from-heap' },
  ({ g, p }: CardContext) => g.pick(
    'runner',
    msg('Install from your heap for 3₡ less'),
    g.runner.discard.filter((q) => program(q) && g.canInstall(q, heapSwapDiscount)),
    false,
    p,
    { installDiscount: heapSwapDiscount },
  ),
  function* ({ g }, q): Flow {
    if (q) yield* g.install(q, undefined, heapSwapDiscount)
  })

const gachaponKeep = selectCards('gachapon',
  ({ g, p, setAside }: CardContext & { setAside: Piece[] }) => {
    const n = Math.min(gachapon.keep, setAside.length)
    const removed = setAside.length - n
    return {
      side: 'runner', pieces: setAside, count: n,
      prompt: msg('Shuffle {0} back into your stack', n),
      focus: p, verb: 'Shuffle', remainder: 'Remove from game',
      hint: !removed ? undefined : removed === 1 ? msg('The other card is removed from the game.')
        : msg('The other {0} cards are removed from the game.', removed),
    }
  },
  function* ({ g, setAside }: { g: Game; setAside: Piece[] }, kept: Piece[]): Flow {
    for (const t of kept) g.move(t, 'deck')
    g.shuffle('runner')
    for (const t of setAside) if (!kept.includes(t)) remove(g, t)
  })

type Hardware = CardContext

const selectSwitchTarget = ask({ card: 'flip_switch', choose: 'copy-to-trash-for-trace' },
  ({ g, p, t }: { g: Game; p: Piece; t: Piece | undefined }) => {
    const question = msg('Trash {1} to reduce base trace {0} to 0? The Corp can still boost it.', g.flags.trace, cardName(p))
    const prompt = t ? joinMessages([cardName(t), question]) : question
    return g.pick('runner', prompt, switches(g), true, p,
      { purpose: 'trash', verb: 'Trash', declineLabel: 'Keep all' })
  },
  function* ({ g }, tool?: Piece): Flow {
    if (tool) return yield* flipSwitchRule.resolve({ ability: 'trace', g, tool }, g.trashAsCost(tool))
  })

const confirmSwitchConfirm = ask({ card: 'flip_switch', choose: 'trash-to-reduce-trace' },
  ({ g, p, t }: { g: Game; p: Piece; t: Piece | undefined }) => {
    const question = msg('Trash {1} to reduce base trace {0} to 0? The Corp can still boost it.', g.flags.trace, cardName(p))
    const prompt = t ? joinMessages([cardName(t), question]) : question
    return g.yes('runner', { prompt, yes: msg('Trash {0}', cardName(p)), no: msg('Keep it') }, p)
  },
  function* ({ g, p }, accepted): Flow {
    if (accepted) return yield* flipSwitchRule.resolve({ ability: 'trace', g, tool: p }, g.trashAsCost(p))
  })

const removeLuckyCharmConfirm = ask({ card: 'lucky_charm', choose: 'prevent-run-end' },
  ({ g, p, t }: { g: Game; p: Piece; t: Piece | undefined }) => g.yes('runner', {
    prompt: msg('{0} would end the run. Remove {1} from the game to stop this effect only?', t ? cardName(t) : msg('The Corp'), cardName(p)),
    yes: msg('Remove · continue'), no: msg('Keep {0}', cardName(p)),
  }, p),
  function* ({ g, p, t }, accepted): Flow {
    if (!accepted) return
    preventRunEnd(g, p, t)
    remove(g, p)
  })

const removeDevilCharmConfirm = ask({ card: 'devil_charm', choose: 'reduce-ice-strength' },
  ({ g, p }: { g: Game; p: Piece; t: Piece }) => g.yes('runner', msg('Remove {0} to reduce ice strength by 6 this run?', cardName(p)), p),
  function* ({ g, p, t }, accepted): Flow {
    if (!accepted) return
    remove(g, p)
    changeRunStrength(g, p, t, -devilCharm.amount)
  })

const simulchipProgramTarget = ask({ card: 'simulchip', choose: 'program-to-trash' },
  ({ g, p }: CardContext) => g.pick('runner', msg('Trash a program with {0}', cardName(p)), g.rig.filter(program), false, p, {
    purpose: 'trash',
    hint: msg('Then install a program from your heap for 3₡ less. You can pick the one you just trashed.'),
  }),
  function* (state, q?: Piece): Flow {
    if (q) return yield* simulchipRule.resolve({ ...state, cost: 'program' }, state.g.trashAsCost(q))
    return yield* trashSimulchip(state)
  })

function* trashSimulchip({ g, p }: Hardware): Flow {
  return yield* simulchipRule.resolve({ cost: 'hardware', g, p }, trashSelf.pay(g, p))
}

const installRevealedConfirm = ask({ card: 'prognostic_q_loop', choose: 'install-revealed-card' },
  ({ g, q }: { g: Game; q: Piece }) => g.yes('runner', {
    prompt: msg('Install {0}?', cardName(q)),
    yes: msg('Install · {0}₡', installFee(g, q)),
    no: msg('Keep on top'),
  }, q),
  function* ({ g, q }, accepted): Flow {
    if (accepted) yield* g.install(q)
  })
