import { cardTypeOptions, chooseCardType } from '../shared/typeChoices.ts'
import { nameablePrints } from '../../cardPool.ts'
import { choiceLabels } from '../modeLabels.ts'
import { clickAmount, describe } from '../../actionTerms.ts'
import { ask, domainQuestion, reply, cardRule } from '../../effects.ts'
import { cardAlias, joinMessages, labeled, msg, serverName } from '../../messages.ts'
import * as L from '../../logMessages.ts'
import { trashFromHand } from '../shared/selection.ts'
import { cards } from '../../../catalog.ts'
import { prevented, printed } from '../../pieces.ts'
import { sourcedReason } from '../../requirements.ts'
import { preventScoring } from '../../agenda.ts'
import { paidAdvancements } from '../shared/amountSuggestions.ts'
import { choosePrint, orderAs } from '../../api.ts'
import type { CardContext, Decision, Definition, Flow, Game, Piece } from '../../api.ts'
import {
  C,
  R,
  agenda,
  central,
  defended,
  drawMode,
  incomeMode,
  ice,
  defineInstall,
  installRemote,
  defineModes,
  remove,
  psi,
  resolveTrace,
  reveal,
  defineSearch,
  site,
  needLastSteal,
  needLastSuccess,
  types,
} from '../shared/events.ts'

const archiveInstall = { from: 'archives', counters: 2, trashFromHQ: true } as const
const lockdown = (g: Game) => {
  const active = g.activeCards(C).find(c => c.card.subtypes.includes('lockdown'))
  if (active) return sourcedReason(g, msg('A lockdown is already active.'), active)
}
const completeImageRestriction = (g: Game) => needLastSuccess(g)
  ?? (g.runner.points >= 3 ? undefined : msg('The Runner needs at least 3 agenda points.'))

const fullyOperationalModes = defineModes('fully_operational', 'play', (g, p) => ({
  'gain-2-credits': incomeMode(C, 2),
  'draw-2-cards': drawMode(g, C, 2),
}), {
  first: () => msg('Choose once, then once per remote with ice and a card in its root'),
  repeatAfterFirst: (g, p) => {
    const repeats = defended(g)
    g.logPlayNote(p, msg(repeats === 1 ? '{0} repeat' : '{0} repeats', repeats))
    return repeats
  },
})

const clearanceClicks = 1
const redLevelClearanceModes = defineModes('red_level_clearance', 'play', (g, p) => ({
  'gain-2-credits': incomeMode(C, 2),
  'draw-2-cards': drawMode(g, C, 2),
  'gain-1-click': {
    ...describe(msg('Gain {0}', L.clicks(clearanceClicks)), { effect: msg('Gain {0}', clickAmount(clearanceClicks)) }),
    effect: function* (g) {
      g.changeClicks('corp', clearanceClicks, p)
    },
  },
  'install-a-non-agenda': {
    during: child => child.install || child.choice === 'install-card',
    ...labeled(choiceLabels.red_level_clearance['install-a-non-agenda']),
    warning: () => g.corp.hand.some(t => !agenda(t) && g.canInstall(t)) ? undefined : msg('Nothing to install'),
    effect: function* (g) {
      yield* redLevelInstall({ g })
    },
  },
}))

export const operationCards: Record<string, Definition> = {
  fully_operational: {
    modes: fullyOperationalModes,
    ai: { protectedRemotePayoff: 'economy' },
    play: function* (g, p) {
      yield* fullyOperationalModes(g, p, 1)
    },
  },
  red_level_clearance: {
    modes: redLevelClearanceModes,
    play: function* (g, p) {
      yield* redLevelClearanceModes(g, p, 2)
    },
  },
  complete_image: {
    playRestriction: completeImageRestriction,
    damageThreat: { applies: g => !completeImageRestriction(g) },
    play: function* (g, p) {
      return yield* nameRunnerCard(g, p)
    },
  },
  focus_group: {
    playRestriction: needLastSuccess,
    play: function* (g, p) {
      return yield* focusGroupChooseAmountChoice({ g, p })
    },
  },
  game_over: {
    playRestriction: needLastSteal,
    play: function* (g, p) {
      return yield* gameOverChooseTargetsChoice({ g, p })
    },
  },
  secure_and_protect: {
    play: function* (g) {
      return yield* secureChooseCentralTarget({ g })
    },
  },
  next_activation_command: {
    playRestriction: lockdown,
    lockdown: {
      scope: 'protected', trigger: msg('All ice'),
      warning: msg('+2 strength · Only icebreakers can break subroutines'),
    },
    mod: { strength: (_g, _p, t) => (t && ice(t) ? 2 : 0), nonBreaker: () => 1 },
  },
  scapenet: {
    playRestriction: needLastSuccess,
    traces: { play: { consequenceMessage: msg('Remove 1 installed chip or virtual card from the game'), success: scapenetChooseTarget } },
    play: resolveTrace({ print: 'scapenet' }, 7),
  },
  hyoubu_precog_manifold: {
    lockdown: {
      scope: 'chosen', trigger: msg('Success on {0}', msg('the chosen server')),
      warning: msg('Psi game · Different bids end the run'),
    },
    ai: { psi: 'endRun' },
    psi: { match: msg('Run continues'), differ: msg('End the run before access'), resolve: manifoldEndRun },
    choice: (g, p) => {
      const site = g.servers.find(s => p.marks[s.id])
      if (site) return { server: site.id, effect: msg('On success here, play a psi game. Different bids end the run.') }
    },
    playRestriction: lockdown,
    play: function* (g, p) {
      return yield* manifoldMarkServerChoice({ g, p })
    },
    when: { success: (g, p) => !!p.marks[g.run!.server] },
    on: {
      success: psi('hyoubu_precog_manifold'),
    },
  },
  kakurenbo: {
    ai: { advancedInstall: archiveInstall },
    play: function* (g, p) {
      return yield* kakurenboRule.resolve({ action: 'trash', g, p }, kakurenboTrash({ g, p }))
    },
  },
  sync_rerouting: {
    lockdown: {
      scope: 'all', trigger: msg('Run begins'),
      warning: msg('Pay 4₡ or take 1 tag'),
    },
    ai: { optional: { kind: 'avoidTag', credits: 4 } },
    playRestriction: lockdown,
    on: {
      runStart: function* (g, p) {
        if (g.money(R) < 4) return yield* g.tag(1)
        return yield* reroutingPaymentConfirm({ g, p })
      },
    },
  },
  argus_crackdown: {
    playRestriction: lockdown,
    lockdown: {
      scope: 'protected', trigger: msg('Server with ice'),
      warning: msg('On success, take 2 meat damage'),
    },
    on: {
      success: orderAs(g => site(g)?.ice.length ? undefined : 'noTargets', function* (g, p) {
        if (site(g)?.ice.length) yield* g.damage(2, 'meat', p)
      }),
    },
  },
  napd_cordon: {
    playRestriction: lockdown,
    lockdown: {
      scope: 'none', trigger: msg('Steal cost'),
      warning: msg('Extra 4₡ + 2₡ per advancement counter'),
    },
    mod: { stealCost: (_g, _p, t) => 4 + 2 * (t?.counters.advancement ?? 0) },
  },
  digital_rights_management: {
    playRestriction: g => {
      if (g.serial <= 1) return msg('The Runner has not taken a turn yet.')
      if (g.flags.lastHQ) return msg('Play only if the Runner did not make a successful run on HQ during their last turn.')
    },
    play: function* (g, p) {
      preventScoring(g, p)
      return yield* digitalRightsManagementRule.resolve({ g }, searchAgenda({ g }))
    },
  },
}

const focusGroupChooseAmountChoice = ask({ card: 'focus_group', choose: 'runner-card-type' },
  ({ g }: CardContext) => (g.cardPoolVersion ?? 4) >= 6
    ? g.choose(C, chooseCardType, cardTypeOptions)
    : g.choose(C, msg('Choose a Runner card type'), types.map(value => ({ value, ...labeled(msg(value)) }))),
  function* ({ g, p }, answer): Flow {
    const { value: type, labelMessage } = cardTypeOptions[answer]
    if ((g.cardPoolVersion ?? 4) >= 6) g.log(L.corp(labelMessage))
    reveal(g, g.runner.hand)
    const max = Math.min(g.corp.credits, g.runner.hand.filter(q => q.card.type === type).length)
    if (max) return yield* focusGroupAmount({ g, p, max })
  })

// CR 1.8.2 includes identity among Runner card types. Neither a starting
// identity nor one hosted on DJ Fenris is installed in the rig.
const gameOverTypes = [...types, 'identity'] as const
const gameOverTargets = (g: Game, type: string) => g.rig.filter(q => printed(q)?.type === type && !g.subtype(q, 'icebreaker'))
const gameOverChooseTargetsChoice = ask({ card: 'game_over', choose: 'card-type-to-trash' },
  ({ g }: CardContext) => {
    const options = (g.cardPoolVersion ?? 4) >= 6 ? gameOverTypes : types
    return g.choose(C,
      msg('{0} · Trash which type? Icebreakers are safe. The Runner can pay 3₡ per card to save it.', cardAlias('Game Over')),
      options.map(type => {
        const effect = msg(type), count = gameOverTargets(g, type).length
        return { value: type, mode: type, ...describe(joinMessages([effect, msg('{0}', count)]), {
          effect, detail: msg(count === 1 ? '{0} card' : '{0} cards', count),
        }) }
      }),
    )
  },
  function* ({ g, p }, index): Flow {
    const type = gameOverTypes[index]
    return yield* saveGameOverCards({ g, p, type, targets: gameOverTargets(g, type), spared: [] })
  })

type GameOver = { g: Game; p: Piece; type: string; targets: Piece[]; spared: Piece[] }

function* saveGameOverCards(state: GameOver): Flow {
  const { g } = state
  if (g.money(R) < 3) return yield* trashGameOverCards(state)
  return yield* gameOverSaveTarget(state)
}

const gameOverSaveTarget = ask({ card: 'game_over', choose: 'card-to-save' },
  ({ g, type, targets, spared }: GameOver) => {
    const group = type === 'hardware' ? msg('hardware') : type === 'resource' ? msg('resources')
      : type === 'event' ? msg('events') : msg('programs')
    return g.pick(
      R,
      msg('{1} · Save any {0} for 3₡ each?', group, cardAlias('Game Over')),
      targets.filter((t) => !spared.includes(t)),
      true,
      undefined,
      {
        verb: 'Pay 3₡',
        hint: msg('Pay as you choose. Any you don’t save are trashed. Icebreakers are safe.'),
        progress: { picked: spared.map(t => t.uid), limit: targets.length },
        declineLabel: msg('Trash {0} remaining', targets.length - spared.length),
      },
    )
  },
  function* (state, q?: Piece): Flow {
    if (!q) return yield* trashGameOverCards(state)
    return yield* gameOverRule.resolve({ cost: 'payment', ...state, q }, state.g.fund(R, 3, { receipt: 'included' }))
  })

type GameOverProgress =
  | GameOver & { q: Piece; cost: 'payment' }
  | { g: Game; cost: 'trash' }
const gameOverRule = cardRule('game_over', function* (state: GameOverProgress): Flow {
  switch (state.cost) {
    case 'payment': {
      const { q, cost: _, ...payment } = state
      payment.spared.push(q)
      const entry = prevented(payment.g, payment.p, L.text('Runner saved {card} for {credits}', { card: L.card(q), credits: L.credits(3) }), R)
      payment.g.claimPayment(entry)
      return yield* saveGameOverCards(payment)
    }
    case 'trash': {
      const { g } = state
      yield* g.badPublicity(1)
      return
    }
  }
}, child =>
  child.paying ? { cost: 'payment' } :
  child.trash ? { cost: 'trash' } :
  false)

function* trashGameOverCards({ g, targets, spared }: GameOver): Flow {
  return yield* gameOverRule.resolve({ cost: 'trash', g }, g.trashMany(
    targets.filter((t) => !spared.includes(t) && t.zone === 'installed'),
    C,
  ))
}

const secureChooseCentralTarget = ask({ card: 'secure_and_protect', choose: 'ice-from-rd' },
  ({ g }: { g: Game }) => g.pick(C, msg('Search R&D for ice'), g.corp.deck.filter(ice), true, undefined, {
    verb: 'Reveal', hint: msg('Then choose a central server and install this ice for {0}₡ less.', 3),
  }),
  function* ({ g }, q): Flow {
    if (q) g.move(q, 'other')
    g.shuffle(C)
    if (q) {
      g.revealCards(C, [q])
      return yield* secureInstallServer({ g, q })
    }
  })

function* scapenetChooseTarget(g: Game): Flow {
  return yield* scapenetRemoveCardTarget({ g })
}

const manifoldMarkServerChoice = ask({ card: 'hyoubu_precog_manifold', choose: 'server-to-mark' },
  ({ g }: CardContext) => g.choose(
    C,
    msg('Choose a server'),
    g.servers.map((s) => ({ value: s.id, ...labeled(serverName(s.label)) })),
    undefined,
    'targetServer',
  ),
  function* ({ g, p }, answer): Flow {
    const s = g.servers[answer]
    p.marks[s.id] = 1
    g.log(L.corp(L.text('Corp selects {server}', { server: L.server(s) })))
  })

function* manifoldEndRun({ g }: { g: Game }, answer: boolean): Flow {
  if (answer) g.endRun()
}

type KakurenboProgress =
  | CardContext & { action: 'trash' }
  | CardContext & { action: 'install'; installed: Piece | null }
const kakurenboRule = cardRule('kakurenbo', function* (state: KakurenboProgress): Flow {
  switch (state.action) {
    case 'trash': {
      const { g, p } = state
      for (const t of g.corp.discard.slice()) {
        t.faceup = false
        g.move(t, 'discard')
      }
      return yield* kakurenboRule.resolve({ action: 'install', installed: null, g, p }, installRemote(g, 'discard'))
    }
    case 'install': {
      const { g, p } = state
      const q = state.installed ?? undefined
      if (q) g.placeAdvancement(q, archiveInstall.counters, p)
      remove(g, p)
      return
    }
  }
}, { owns: child =>
  child.choice === 'trash-from-hand' || child.trash ? { action: 'trash' } :
  child.choosing('install-in-remote', 'remote-destination') || child.install ? { action: 'install' } :
  false }, undefined, (state, event) => {
  if (state.action === 'install' && event.kind === 'installed') state.installed = event.card
})

const digitalRightsManagementRule = cardRule('digital_rights_management', function* ({ g }: { g: Game }): Flow {
    yield* installRemote(g)
  }, { owns: child => child.choice === 'search-deck' })

const focusGroupAmount = ask({ card: 'focus_group', choose: 'advancement-count' },
  ({ g, max }: { g: Game; p: Piece; max: number }) =>
    g.choose(C, msg('Pay for how many advancements?'), paidAdvancements(g, max)),
  function* ({ g, p }, amount): Flow {
    if (!amount) return
    return yield* focusGroupPayTarget({ g, p, amount })
  })

const secureInstallServer = ask({ card: 'secure_and_protect', choose: 'central-to-protect' },
  ({ g, q }: { g: Game; q: Piece }) => {
    const sites = central.map((id) => g.servers.find((s) => s.id === id)!)
    return g.installDestination(q, msg('Protect a central'), sites, 3)
  },
  function* ({ g, q }, answer): Flow {
    yield* g.installRevealed(q, answer, 3)
  })

const scapenetRemoveCardTarget = ask({ card: 'scapenet', choose: 'chip-or-virtual-card-to-remove' },
  ({ g }: { g: Game }) => g.pick(
    C,
    msg('Remove a chip or virtual card'),
    g.rig.filter((t) => g.subtype(t, 'chip') || g.subtype(t, 'virtual')),
  ),
  function* ({ g }, q): Flow {
    if (q) yield* g.uninstall(q, 'removed')
  })

const focusGroupPayTarget = ask({ card: 'focus_group', choose: 'card-to-advance' },
  ({ g, amount }: { g: Game; p: Piece; amount: number }) => g.pick(
    C,
    msg('Place {0} advancement counters', amount),
    [...g.installed(C), ...g.rig],
    false,
    undefined,
    { purpose: 'advance' },
  ),
  function* ({ g, p, amount }, q): Flow {
    if (q) return yield* focusGroupRule.resolve({ g, p, target: q, amount }, g.fund(C, amount))
  })

const focusGroupRule = cardRule('focus_group', function* ({ g, p, target, amount }: { g: Game; p: Piece; target: Piece; amount: number }): Flow {
  g.placeAdvancement(target, amount, p)
}, (child, state) => child.pays('corp', undefined, state.amount))

function* nameRunnerCard(g: Game, p: Piece): Flow {
  return yield* runnerLibrary({ g, p })
}

const completeImageName = reply(function* ({ g, p }: CardContext, { decision, index }: { decision: Decision; index: number }): Flow {
  const namedCard = decision.options[index].id!
  g.log(L.corp(L.text('Corp names {card}', { card: L.card(cards[namedCard]) })))
  return yield* completeImageRule.resolve({ damage: [], g, p, namedCard }, g.damage(1, 'net', p))
})

// Rebuild the public catalogue at the question. Neither a deck list nor
// hundreds of print references belong to a pending naming effect.
const runnerLibrary = domainQuestion({ card: 'complete_image', choose: 'runner-card-to-name' }, ({ g, p }: CardContext) =>
  choosePrint.open({
    side: C, prompt: msg('Name a card'), focus: p,
    prints: nameablePrints(g),
  }), completeImageName, true)

const completeImageRule = cardRule('complete_image', function* (state: { g: Game; p: Piece; namedCard: string; damage: Piece[] }): Flow {
  const { g, p, namedCard } = state
  const damaged = state.damage
  if (damaged.some(q => q.id === namedCard)) return yield* nameRunnerCard(g, p)
}, { owns: child => child.damage }, undefined, (state, event) => {
  if (event.kind === 'damage') state.damage = event.cards
})

const reroutingPaymentConfirm = ask({ card: 'sync_rerouting', choose: 'pay-to-avoid-tag' },
  ({ g, p }: CardContext) => g.yes(R, msg('Pay 4 credits to avoid 1 tag?'), p, 'optional'),
  function* ({ g }, pay): Flow {
    if (pay) yield* g.fund(R, 4, { reason: 'avoidTag' })
    else yield* g.tag(1)
  })

const searchAgenda = defineSearch('digital_rights_management', C, () => ({ matches: agenda }))

const redLevelInstall = defineInstall('red_level_clearance', C, ({ g }) => ({
  cards: g.corp.hand.filter(t => !agenda(t)), optional: false,
}))

const kakurenboTrash = trashFromHand('kakurenbo', () => ({
  count: Infinity, optional: true,
  hint: msg('All of Archives turns facedown. Then you may install a card from there with 2 advancement counters.'),
}))
