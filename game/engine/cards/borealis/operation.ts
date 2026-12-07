import type { Definition, Flow, Game, Piece } from '../../api.ts'
import { after, follow, resolved } from '../../effects.ts'
import { cardName, joinMessages, msg } from '../../messages.ts'
import { turnChoice } from '../../persistentChoices.ts'
import { selectCards, shuffleIntoRD, trashFromHand } from '../shared/selection.ts'
import { printed } from '../../pieces.ts'
import {
  C,
  R,
  actionChange,
  advance,
  hasTag,
  install,
  remove,
  stolen,
} from '../shared/events.ts'

const splitInstall = { from: 'hq', counters: 2, newRemotes: 2, delayed: true } as const
const hypoxiaDamage = 1
const endOfLineDamage = 4

export const operationCards: Record<string, Definition> = {
  big_deal: {
    play: function* (g, p) {
      return yield* follow(g.pick(
        C,
        msg('Place {0} advancement counters', 4),
        [...g.installed(C), ...g.rig],
        false,
        undefined,
        { purpose: 'advance' },
      ), bigDealAdvance, { g, p })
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
      const list = g.installed(C).filter((t) => t.rezzed)
      return yield* follow(selectCards(g, C, msg('Choose rezzed cards to trash'), list, list.length, {
        optional: true, purpose: 'trash', verb: 'Trash',
        hint: msg('Give the Runner 1 tag for each card trashed.'),
      }), madTrashCards, { g })
    },
  },
  trust_operation: {
    canPlay: hasTag,
    play: function* (g) {
      return yield* follow(g.pick(
        C,
        msg('Trash a resource'),
        g.rig.filter((t) => printed(t)?.type === 'resource'),
        false,
        undefined,
        { purpose: 'trash', hint: msg('Then install and rez a card from Archives for free.') },
      ), trustTrashCard, { g })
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
      return yield* follow(trashFromHand(g, p, 5, {
        optional: true, hint: msg('Then shuffle that many cards from Archives into R&D and draw that many.'),
      }), simulationRecoverCards, { g, p })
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

const bigDealAdvance = after('big_deal', 'advance',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) {
      g.placeAdvancement(q, 4, p)
      if (g.canScore(q))
        return yield* follow(g.yes(C, msg('Score {0}?', cardName(q.card.title)), p), bigDealScore, { g, p, q })
    }
    remove(g, p)
  })

const extractChooseTarget = after('extract', 'choose-target',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    return yield* follow(g.pick(
      C,
      msg('Trash a card for 3 more credits?'),
      g.installed(C),
      true,
      undefined,
      { purpose: 'trash' },
    ), extractTrashCard, { g, p })
  })

const madTrashCards = after('mutually_assured_destruction', 'trash-cards',
  function* ({ g }: { g: Game }, targets: Piece[]): Flow {
    return yield* follow(g.trashMany(targets, C), madGiveTags, { g, targets })
  })

const trustTrashCard = after('trust_operation', 'trash-card',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    return yield* follow(q ? g.trash(q) : resolved(), trustChooseInstall, { g })
  })

const hypoxiaLoseClick = after('hypoxia', 'lose-click',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    actionChange(g, p, -1)
    remove(g, p)
  })

const simulationRecoverCards = after('simulation_reset', 'recover-cards',
  function* ({ g, p }: { g: Game; p: Piece }, list: Piece[]): Flow {
    return yield* follow(shuffleIntoRD(g, p, 'discard', list.length, {
      hint: msg('Then draw {0} and remove Simulation Reset from the game.', list.length),
    }), simulationDraw, { g, p, list })
  })

const exchangeOfferCredits = after('nonequivalent_exchange', 'offer-credits',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    return yield* follow(g.yes(C, msg('Give both players {0} credits?', 2), p), exchangeGainCredits, { g, p })
  })

const extractTrashCard = after('extract', 'trash-card',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) return yield* follow(g.trash(q), extractGainCredits, { g, p })
  })

const madGiveTags = after('mutually_assured_destruction', 'give-tags',
  function* ({ g, targets }: { g: Game; targets: Piece[] }): Flow {
    if (targets.length) yield* g.tag(targets.length)
  })

const trustChooseInstall = after('trust_operation', 'choose-install',
  function* ({ g }: { g: Game }): Flow {
    return yield* follow(g.pick(
      C,
      msg('Install and rez from Archives for free'),
      g.corp.discard.filter((t) => g.canInstall(t, Infinity)),
      false,
      undefined,
      { installDiscount: Infinity, hint: msg('Choose a server next. If the card can’t be rezzed, reveal it.') },
    ), trustInstallAndRez, { g })
  })

const simulationDraw = after('simulation_reset', 'draw',
  function* ({ g, p, list }: { g: Game; p: Piece; list: Piece[] }): Flow {
    return yield* follow(list.length ? g.draw(C, list.length) : resolved(), simulationRemoveOperation, { g, p })
  })

const exchangeGainCredits = after('nonequivalent_exchange', 'gain-credits',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      g.gain(R, 2)
      yield* g.gainFrom(p, 2)
    }
  })

const extractGainCredits = after('extract', 'gain-credits',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    yield* g.gainFrom(p, 3)
  })

const trustInstallAndRez = after('trust_operation', 'install-and-rez',
  function* ({ g }: { g: Game }, card: Piece | undefined): Flow {
    if (card) yield* g.installAndRez(card, Infinity)
  })

const simulationRemoveOperation = after('simulation_reset', 'remove-operation',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    remove(g, p)
  })

function* mitosisInstall(g: Game, p: Piece, targets: Piece[]): Flow {
  return yield* follow(install(g, C, g.corp.hand, 0, true, 'new', undefined, {
    prompt: targets.length ? msg('Install a second card from HQ?') : msg('Install up to {0} cards from HQ', 2),
    hint: joinMessages([
      ...(targets.length ? [msg('Installed {0}.', cardName(targets[0].card.title))] : []),
      msg('Once you finish, each gets {0} advancement counters. You can’t score or rez them this turn.', 2),
    ], ' '),
    declineLabel: targets.length ? 'Finish with 1' : 'Install none',
  }), mitosisAdvance, { g, p, targets })
}

const mitosisAdvance = after('mitosis', 'advance-installed',
  function* ({ g, p, targets }: { g: Game; p: Piece; targets: Piece[] }, installed?: Piece): Flow {
    if (installed) {
      targets.push(installed)
      if (targets.length < splitInstall.newRemotes) return yield* mitosisInstall(g, p, targets)
    }
    for (const q of targets) {
      if (q.zone !== 'installed') continue
      g.placeAdvancement(q, splitInstall.counters, p)
      q.marks.noScoreRez = g.serial
      turnChoice(g, p, { card: q, effect: msg('The Corp can’t score or rez this card this turn.') })
    }
  })

function* shipAdvancements({ g, p, remaining }: { g: Game; p: Piece; remaining: number }): Flow {
  if (!remaining) return
  return yield* follow(advance(1, {
    prompt: msg('Place advancement counter {0} of 4', 5 - remaining),
    hint: msg('You can split the counters or keep choosing the same card.'),
  })(g, p), shipmentCounter, { g, p, remaining: remaining - 1 })
}
const shipmentCounter = after('shipment_from_vladisibirsk', 'place-counter', shipAdvancements)

const bigDealScore = after('big_deal', 'score-agenda',
  function* ({ g, p, q }: { g: Game; p: Piece; q: Piece }, score: boolean): Flow {
    return yield* follow(score ? g.score(q) : resolved(), removeBigDeal, { g, p })
  })
const removeBigDeal = after('big_deal', 'remove-from-game',
  function* ({ g, p }: { g: Game; p: Piece }): Flow { remove(g, p) })
