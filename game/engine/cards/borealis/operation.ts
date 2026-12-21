import { needRemovableTag, tagCount } from '../../requirements.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { ask, resolved, cardRule } from '../../effects.ts'
import { cardName, joinMessages, msg } from '../../messages.ts'
import { turnChoice } from '../../persistentChoices.ts'
import { selectCards, shuffleIntoRD, trashFromHand } from '../shared/selection.ts'
import { def, printed } from '../../pieces.ts'
import {
  C,
  R,
  actionChange,
  advanceable,
  needTag,
  defineInstall,
  remove,
  needLastSteal,
} from '../shared/events.ts'

const splitInstall = { from: 'hq', counters: 2, newRemotes: 2, delayed: true } as const
const hypoxiaDamage = 1
const endOfLineDamage = 4

const sharedIncome = { kind: 'sharedIncome', amount: 2 } as const

export const operationCards: Record<string, Definition> = {
  big_deal: {
    play: function* (g, p) {
      return yield* bigDealAdvanceTarget({ g, p })
    },
  },
  mitosis: {
    interrupted: (p, child) => child.card === p.id && child.selection.p === p,
    ai: { advancedInstall: splitInstall },
    playWarning: g => g.corp.hand.some(t => g.canInstall(t) && g.installServers(t).some(s => s.id === 'new'))
      ? undefined : msg('Nothing to install'),
    play: function* (g, p) {
      return yield* mitosisInstall(g, p, [])
    },
  },
  backroom_machinations: {
    ai: { scoreAsAgenda: 1 },
    payExtraRestriction: needRemovableTag,
    payExtra: function* (g, p) {
      yield* g.removeTags(1, p)
    },
    play: function* (g, p) {
      g.addToScore(p)
    },
    mod: { points: (_g, p, t) => (t === p ? 1 : 0) },
  },
  extract: {
    play: function* (g, p) {
      return yield* extractRule.resolve({ action: 'income', g, p }, g.gainFrom(p, 6))
    },
  },
  mutually_assured_destruction: {
    play: function* (g) {
      return yield* madTargets({ g })
    },
  },
  trust_operation: {
    interrupted: (_, child) => !child.install,
    ai: { tagTarget: 'resource' },
    playRestriction: needTag,
    play: function* (g) {
      return yield* trustTrashCardTarget({ g })
    },
  },
  distributed_tracing: {
    ai: { giveTags: { base: 1 } },
    playRestriction: needLastSteal,
    play: function* (g) {
      yield* g.tag(1)
    },
  },
  hypoxia: {
    ai: { tagDamage: { max: hypoxiaDamage, type: 'core' } },
    playRestriction: needTag,
    damageThreat: { requiresTag: true, applies: g => g.runner.hand.length < hypoxiaDamage },
    play: function* (g, p) {
      return yield* hypoxiaRule.resolve({ g, p }, g.damage(hypoxiaDamage, 'core', p))
    },
  },
  simulation_reset: {
    play: function* (g, p) {
      return yield* simulationResetRule.resolve({ action: 'trash', trashed: [], g, p }, simulationTrash({ g, p }))
    },
  },
  nonequivalent_exchange: {
    ai: { optional: sharedIncome },
    play: function* (g, p) {
      return yield* nonequivalentExchangeRule.resolve({ g, p }, g.gainFrom(p, 5))
    },
  },
  shipment_from_vladisibirsk: {
    ai: { tagTarget: 'advanceAgenda', placeCounters: { amount: 4 } },
    playRestriction: g => tagCount(g) >= 2 ? undefined : msg('Play only if the Runner has at least 2 tags.'),
    play: function* (g, p) {
      return yield* shipAdvancements({ g, p, remaining: 4 })
    },
  },
  end_of_the_line: {
    ai: { tagDamage: { max: endOfLineDamage, spendsTag: true, type: 'meat' } },
    payExtraRestriction: needRemovableTag,
    damageThreat: { requiresTag: true, applies: g => g.runner.hand.length < endOfLineDamage },
    payExtra: function* (g, p) {
      yield* g.removeTags(1, p)
    },
    play: function* (g, p) {
      yield* g.damage(endOfLineDamage, 'meat', p)
    },
  },
}

const bigDealAdvanceTarget = ask({ card: 'big_deal', choose: 'card-to-advance' },
  ({ g }: CardContext) => g.pick(
    C,
    msg('Place {0} advancement counters', 4),
    [...g.installed(C), ...g.rig],
    false,
    undefined,
    { purpose: 'advance' },
  ),
  function* ({ g, p }, q): Flow {
    if (q) {
      g.placeAdvancement(q, 4, p)
      if (g.canScore(q))
        return yield* bigDealScoreConfirm({ g, p, q })
    }
    remove(g, p)
  })

type ExtractProgress =
  | { g: Game; action: 'income'; bonus: true }
  | CardContext & { action: 'income' }
  | { g: Game; p: Piece; action: 'trash' }
const extractRule = cardRule('extract', function* (state: ExtractProgress): Flow {
  switch (state.action) {
    case 'income': {
      if ('bonus' in state) return
      const { g, p } = state
      return yield* extractTrashCardTarget({ g, p })
    }
    case 'trash': {
      const { g, p } = state
      return yield* extractRule.resolve({ g, action: 'income', bonus: true }, g.gainFrom(p, 3))
    }
  }
}, { owns: child =>
  child.event === 'agendaOpCredit' ? { action: 'income' } :
  child.trash ? { action: 'trash' } :
  false })

const madTargets = selectCards('mutually_assured_destruction',
  ({ g }: { g: Game }) => ({
    side: C, pieces: g.installed(C).filter(t => t.rezzed && !def(t).noUninstall), count: Infinity,
    prompt: msg('Choose rezzed cards to trash'),
    optional: true, purpose: 'trash', verb: 'Trash',
    hint: msg('Give the Runner 1 tag for each card trashed.'),
  }),
  function* ({ g }: { g: Game }, targets: Piece[]): Flow {
    if (!targets.length) return
    return yield* mutuallyAssuredDestructionRule.resolve({ g, amount: targets.length }, g.trashMany(targets, C))
  })

const trustTrashCardTarget = ask({ card: 'trust_operation', choose: 'resource-to-trash' },
  ({ g }: { g: Game }) => g.pick(
    C,
    msg('Trash a resource'),
    g.rig.filter((t) => printed(t)?.type === 'resource'),
    false,
    undefined,
    { purpose: 'trash', hint: msg('Then install and rez a card from Archives for free.') },
  ),
  function* ({ g }, q): Flow {
    return yield* trustOperationRule.resolve({ g }, q ? g.trash(q) : resolved())
  })

const hypoxiaRule = cardRule('hypoxia', function* ({ g, p }: CardContext): Flow {
    actionChange(g, p, -1)
    remove(g, p)
  }, { owns: child => child.damage })

type SimulationResetProgress =
  | CardContext & { action: 'trash'; trashed: Piece[] }
  | { g: Game; p: Piece; count: number; action: 'recycle' }
  | CardContext & { action: 'draw' }
const simulationResetRule = cardRule('simulation_reset', function* (state: SimulationResetProgress): Flow {
  switch (state.action) {
    case 'trash': {
      const { g, p } = state
      const list = state.trashed
      return yield* simulationResetRule.resolve({ action: 'recycle', g, p, count: list.length }, simulationRecycle({ g, p, count: list.length }))
    }
    case 'recycle': {
      const { g, p, count } = state
      return yield* simulationResetRule.resolve({ action: 'draw', g, p }, count ? g.draw(C, count) : resolved())
    }
    case 'draw': {
      const { g, p } = state
      remove(g, p)
      return
    }
  }
}, { owns: child =>
  child.choice === 'trash-from-hand' || child.trash ? { action: 'trash' } :
  child.choice === 'recycle' ? { action: 'recycle' } :
  child.draw ? { action: 'draw' } :
  false }, undefined, (state, event) => {
  if (state.action === 'trash' && event.kind === 'trashed') state.trashed = event.cards
})

const nonequivalentExchangeRule = cardRule('nonequivalent_exchange', function* ({ g, p }: CardContext): Flow {
    return yield* exchangeGainCreditsConfirm({ g, p })
  }, { owns: child => child.event === 'agendaOpCredit' })

const extractTrashCardTarget = ask({ card: 'extract', choose: 'card-to-trash-for-credits' },
  ({ g }: CardContext) => g.pick(
    C,
    msg('Trash a card for 3 more credits?'),
    g.installed(C),
    true,
    undefined,
    { purpose: 'trash' },
  ),
  function* ({ g, p }, q): Flow {
    if (q) return yield* extractRule.resolve({ action: 'trash', g, p }, g.trash(q))
  })

const mutuallyAssuredDestructionRule = cardRule('mutually_assured_destruction', function* ({ g, amount }: { g: Game; amount: number }): Flow {
  yield* g.tag(amount)
}, child => child.trash)

const trustOperationRule = cardRule('trust_operation', function* ({ g }: { g: Game }): Flow {
    return yield* trustInstallAndRezTarget({ g })
  }, child => child.trash)

const exchangeGainCreditsConfirm = ask({ card: 'nonequivalent_exchange', choose: 'give-credits-to-both-players' },
  ({ g, p }: CardContext) => g.yes(C, msg('Give both players {0} credits?', sharedIncome.amount), p, 'optional'),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      g.gain(R, sharedIncome.amount)
      yield* g.gainFrom(p, sharedIncome.amount)
    }
  })

const trustInstallAndRezTarget = ask({ card: 'trust_operation', choose: 'archives-card-to-install-and-rez' },
  ({ g }: { g: Game }) => g.pick(
    C,
    msg('Install and rez from Archives for free'),
    g.corp.discard.filter((t) => g.canInstall(t, Infinity)),
    false,
    undefined,
    { installDiscount: Infinity, hint: msg('Choose a server next. If the card can’t be rezzed, reveal it.') },
  ),
  function* ({ g }, card): Flow {
    if (card) yield* g.installAndRez(card, Infinity)
  })

function* mitosisInstall(g: Game, p: Piece, targets: Piece[]): Flow {
  return yield* mitosisRule.resolve({ installed: null, g, p, targets }, mitosisCard({ g, targets }))
}

const mitosisRule = cardRule('mitosis', function* (state: { g: Game; p: Piece; targets: Piece[]; installed: Piece | null }): Flow {
  const { g, p, targets } = state
  const installed = state.installed ?? undefined
  if (installed) {
    targets.push(installed)
    if (targets.length < splitInstall.newRemotes) return yield* mitosisInstall(g, p, targets)
  }
  for (const q of targets) {
    if (q.zone !== 'installed') continue
    g.placeAdvancement(q, splitInstall.counters, p)
    q.marks.noScoreRez = g.serial
    turnChoice(g, p, { card: q, rule: 'scoreRezLock' })
  }
}, (child, state) =>
  state.p.id === 'mitosis' && state.targets?.length <= 1 && !state.targets.includes(state.installed!) &&
  (child.placed ? !!state.installed :
    state.installed === null && (child.installing || child.choice === 'install-card' &&
      child.position.choice.card === 'mitosis' && state.targets === child.selection.targets)), undefined, (state, event) => {
  if (event.kind === 'installed') state.installed = event.card
})

type Shipment = { g: Game; p: Piece; remaining: number }
const shipmentTarget = ask({ card: 'shipment_from_vladisibirsk', choose: 'card-to-advance' }, ({ g, p, remaining }: Shipment) =>
  g.pick(C, msg('Place advancement counter {0} of 4', 5 - remaining), g.installed(C).filter(advanceable), false, p, {
    purpose: 'advance', hint: msg('You can split the counters or keep choosing the same card.'),
  }),
  function* (data, q?: Piece): Flow {
    if (q) data.g.placeAdvancement(q, 1, data.p)
    data.remaining--
    return yield* shipAdvancements(data)
  })

function* shipAdvancements(data: Shipment): Flow {
  if (data.remaining) return yield* shipmentTarget(data)
}

const bigDealScoreConfirm = ask({ card: 'big_deal', choose: 'score-agenda' },
  ({ g, p, q }: { g: Game; p: Piece; q: Piece }) => g.yes(C, msg('Score {0}?', cardName(q)), p),
  function* ({ g, p, q }, score): Flow {
    return yield* bigDealRule.resolve({ g, p }, score ? g.score(q) : resolved())
  })
const bigDealRule = cardRule('big_deal', function* ({ g, p }: CardContext): Flow { remove(g, p) }, child => child.agenda)

const mitosisCard = defineInstall('mitosis', C, ({ g, targets }: { g: Game; targets: Piece[] }) => ({
  cards: g.corp.hand, server: 'new',
  prompt: targets.length ? msg('Install a second card from HQ?') : msg('Install up to {0} cards from HQ', 2),
  hint: joinMessages([
    ...(targets.length ? [msg('Installed {0}.', cardName(targets[0]))] : []),
    msg('Once you finish, each gets {0} advancement counters. You can’t score or rez them this turn.', 2),
  ], ' '),
  declineLabel: msg(targets.length ? 'Finish with 1' : 'Install none'),
}))

const simulationTrash = trashFromHand('simulation_reset', () => ({
  count: 5, optional: true, hint: msg('Then shuffle that many cards from Archives into R&D and draw that many.'),
}))

const simulationRecycle = shuffleIntoRD('simulation_reset', 'discard', ({ p, count }: { g: Game; p: Piece; count: number }) => ({
  count, hint: msg('Then draw {0} and remove {1} from the game.', count, cardName(p)),
}))
