import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { ask, after, follow, resolved, result } from '../../effects.ts'
import { cardName, joinMessages, msg } from '../../messages.ts'
import { turnChoice } from '../../persistentChoices.ts'
import { selectCards, shuffleIntoRD, trashFromHand } from '../shared/selection.ts'
import { printed } from '../../pieces.ts'
import {
  C,
  R,
  actionChange,
  advanceable,
  hasTag,
  defineInstall,
  remove,
  stolen,
} from '../shared/events.ts'

const splitInstall = { from: 'hq', counters: 2, newRemotes: 2, delayed: true } as const
const hypoxiaDamage = 1
const endOfLineDamage = 4

export const operationCards: Record<string, Definition> = {
  big_deal: {
    play: function* (g, p) {
      return yield* bigDealAdvanceTarget({ g, p })
    },
  },
  mitosis: {
    ai: { advancedInstall: splitInstall },
    playWarning: g => g.corp.hand.some(t => g.canInstall(t) && g.destinations(t).some(s => s.id === 'new'))
      ? undefined : msg('Nothing to install'),
    play: function* (g, p) {
      return yield* mitosisInstall(g, p, [])
    },
  },
  backroom_machinations: {
    ai: { scoreAsAgenda: 1 },
    canPlay: hasTag,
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
      return yield* follow(g.gainFrom(p, 6), extractChooseTarget, { g, p })
    },
  },
  mutually_assured_destruction: {
    play: function* (g) {
      return yield* madTargets({ g })
    },
  },
  trust_operation: {
    canPlay: hasTag,
    play: function* (g) {
      return yield* trustTrashCardTarget({ g })
    },
  },
  distributed_tracing: {
    canPlay: stolen,
    play: function* (g) {
      yield* g.tag(1)
    },
  },
  hypoxia: {
    ai: { tagDamage: { max: hypoxiaDamage } },
    canPlay: hasTag,
    damageThreat: { requiresTag: true, applies: g => g.runner.hand.length < hypoxiaDamage },
    play: function* (g, p) {
      return yield* follow(g.damage(hypoxiaDamage, 'core', p), hypoxiaLoseClick, { g, p })
    },
  },
  simulation_reset: {
    play: function* (g, p) {
      return yield* follow(simulationTrash({ g, p }), simulationRecoverCards, { g, p })
    },
  },
  nonequivalent_exchange: {
    play: function* (g, p) {
      return yield* follow(g.gainFrom(p, 5), exchangeOfferCredits, { g, p })
    },
  },
  shipment_from_vladisibirsk: {
    canPlay: (g) => g.runner.tags >= 2,
    play: function* (g, p) {
      return yield* shipAdvancements({ g, p, remaining: 4 })
    },
  },
  end_of_the_line: {
    ai: { tagDamage: { max: endOfLineDamage, spendsTag: true } },
    canPlay: hasTag,
    damageThreat: { requiresTag: true, applies: g => g.runner.hand.length < endOfLineDamage },
    payExtra: function* (g, p) {
      yield* g.removeTags(1, p)
    },
    play: function* (g, p) {
      yield* g.damage(endOfLineDamage, 'meat', p)
    },
  },
}

const bigDealAdvanceTarget = ask({ card: 'big_deal', choose: 'card-to-advance', amount: 4 },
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

const extractChooseTarget = after({ card: 'extract', do: 'offer-trash-for-credits', amount: 3 },
  function* ({ g, p }: CardContext): Flow {
    return yield* extractTrashCardTarget({ g, p })
  })

const madTargets = selectCards('mutually_assured_destruction',
  ({ g }: { g: Game }) => ({
    side: C, pieces: g.installed(C).filter(t => t.rezzed), count: Infinity,
    prompt: msg('Choose rezzed cards to trash'),
    optional: true, purpose: 'trash', verb: 'Trash',
    hint: msg('Give the Runner 1 tag for each card trashed.'),
  }),
  function* ({ g }: { g: Game }, targets: Piece[]): Flow {
    if (!targets.length) return
    return yield* follow(g.trashMany(targets, C), madGiveTags, { g, amount: targets.length })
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
    return yield* follow(q ? g.trash(q) : resolved(), trustChooseInstall, { g })
  })

const hypoxiaLoseClick = after({ card: 'hypoxia', do: 'lose-click-next-turn-and-remove-operation', amount: 1 },
  function* ({ g, p }: CardContext): Flow {
    actionChange(g, p, -1)
    remove(g, p)
  })

const simulationRecoverCards = after({ card: 'simulation_reset', do: 'recycle-archives-up-to-trashed-count' },
  function* ({ g, p }: CardContext, list: Piece[]): Flow {
    return yield* follow(simulationRecycle({ g, p, count: list.length }), simulationDraw, { g, p, count: list.length })
  })

const exchangeOfferCredits = after({ card: 'nonequivalent_exchange', do: 'offer-credits-to-both-players', amount: 2 },
  function* ({ g, p }: CardContext): Flow {
    return yield* exchangeGainCreditsConfirm({ g, p })
  })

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
    if (q) return yield* follow(g.trash(q), extractGainCredits, { g, p })
  })

const madGiveTags = result({ card: 'mutually_assured_destruction', do: 'give-tags', amount: 'variable' })

const trustChooseInstall = after({ card: 'trust_operation', do: 'install-and-rez-from-archives' },
  function* ({ g }: { g: Game }): Flow {
    return yield* trustInstallAndRezTarget({ g })
  })

const simulationDraw = after({ card: 'simulation_reset', do: 'draw-cards', side: 'corp' },
  function* ({ g, p, count }: { g: Game; p: Piece; count: number }): Flow {
    return yield* follow(count ? g.draw(C, count) : resolved(), simulationRemoveOperation, { g, p })
  })

const exchangeGainCreditsConfirm = ask({ card: 'nonequivalent_exchange', choose: 'give-credits-to-both-players', amount: 2 },
  ({ g, p }: CardContext) => g.yes(C, msg('Give both players {0} credits?', 2), p),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      g.gain(R, 2)
      yield* g.gainFrom(p, 2)
    }
  })

const extractGainCredits = result({ card: 'extract', do: 'gain-credits-from-card', amount: 3 })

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

const simulationRemoveOperation = after({ card: 'simulation_reset', do: 'remove-from-game' },
  function* ({ g, p }: CardContext): Flow {
    remove(g, p)
  })

function* mitosisInstall(g: Game, p: Piece, targets: Piece[]): Flow {
  return yield* follow(mitosisCard({ g, targets }), mitosisAdvance, { g, p, targets })
}

const mitosisAdvance = after({ card: 'mitosis', do: 'install-in-new-remotes-and-advance', limit: 2, counters: 2 },
  function* ({ g, p, targets }: { g: Game; p: Piece; targets: Piece[] }, installed?: Piece): Flow {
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
  ({ g, p, q }: { g: Game; p: Piece; q: Piece }) => g.yes(C, msg('Score {0}?', cardName(q.card.title)), p),
  function* ({ g, p, q }, score): Flow {
    return yield* follow(score ? g.score(q) : resolved(), removeBigDeal, { g, p })
  })
const removeBigDeal = after({ card: 'big_deal', do: 'remove-from-game' },
  function* ({ g, p }: CardContext): Flow { remove(g, p) })

const mitosisCard = defineInstall('mitosis', C, ({ g, targets }: { g: Game; targets: Piece[] }) => ({
  cards: g.corp.hand, server: 'new',
  prompt: targets.length ? msg('Install a second card from HQ?') : msg('Install up to {0} cards from HQ', 2),
  hint: joinMessages([
    ...(targets.length ? [msg('Installed {0}.', cardName(targets[0].card.title))] : []),
    msg('Once you finish, each gets {0} advancement counters. You can’t score or rez them this turn.', 2),
  ], ' '),
  declineLabel: targets.length ? 'Finish with 1' : 'Install none',
}))

const simulationTrash = trashFromHand('simulation_reset', () => ({
  count: 5, optional: true, hint: msg('Then shuffle that many cards from Archives into R&D and draw that many.'),
}))

const simulationRecycle = shuffleIntoRD('simulation_reset', 'discard', ({ count }: { g: Game; p: Piece; count: number }) => ({
  count, hint: msg('Then draw {0} and remove Simulation Reset from the game.', count),
}))
