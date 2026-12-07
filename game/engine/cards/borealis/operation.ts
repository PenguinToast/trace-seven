import { cardName, joinMessages, msg } from '../../messages.ts'
import { turnChoice } from '../../persistentChoices.ts'
import { selectCards, shuffleIntoRD, trashFromHand } from '../shared/selection.ts'
import { printed } from '../../pieces.ts'
import type { Definition, Piece } from '../../api.ts'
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
      const q = yield* g.pick(
        C,
        msg('Place {0} advancement counters', 4),
        [...g.installed(C), ...g.rig],
        false,
        undefined,
        { purpose: 'advance' },
      )
      if (q) {
        g.placeAdvancement(q, 4, p)
        if (g.canScore(q) && (yield* g.yes(C, msg('Score {0}?', cardName(q.card.title)), p))) yield* g.score(q)
      }
      remove(g, p)
    },
  },
  mitosis: {
    ai: { advancedInstall: splitInstall },
    playWarning: g => g.corp.hand.some(t => g.canInstall(t) && g.destinations(t).some(s => s.id === 'new'))
      ? undefined : msg('Nothing to install'),
    play: function* (g, p) {
      const targets: Piece[] = []
      for (let i = 0; i < splitInstall.newRemotes; i++) {
        const q = yield* install(g, C, g.corp.hand, 0, true, 'new', undefined, {
          prompt: i ? msg('Install a second card from HQ?') : msg('Install up to {0} cards from HQ', 2),
          hint: joinMessages([
            ...(i ? [msg('Installed {0}.', cardName(targets[0].card.title))] : []),
            msg('Once you finish, each gets {0} advancement counters. You can’t score or rez them this turn.', 2),
          ], ' '),
          declineLabel: i ? 'Finish with 1' : 'Install none',
        })
        if (!q) break
        targets.push(q)
      }
      for (const q of targets) {
        if (q.zone !== 'installed') continue
        g.placeAdvancement(q, splitInstall.counters, p)
        q.marks.noScoreRez = g.serial
        turnChoice(g, p, { card: q, effect: msg('The Corp can’t score or rez this card this turn.') })
      }
    },
  },
  backroom_machinations: {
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
      yield* g.gainFrom(p, 6)
      const q = yield* g.pick(
        C,
        msg('Trash a card for 3 more credits?'),
        g.installed(C),
        true,
        undefined,
        { purpose: 'trash' },
      )
      if (q) {
        yield* g.trash(q)
        yield* g.gainFrom(p, 3)
      }
    },
  },
  mutually_assured_destruction: {
    play: function* (g) {
      const list = g.installed(C).filter((t) => t.rezzed)
      const targets = yield* selectCards(g, C, msg('Choose rezzed cards to trash'), list, list.length, {
        optional: true, purpose: 'trash', verb: 'Trash',
        hint: msg('Give the Runner 1 tag for each card trashed.'),
      })
      yield* g.trashMany(targets, C)
      if (targets.length) yield* g.tag(targets.length)
    },
  },
  trust_operation: {
    canPlay: hasTag,
    play: function* (g) {
      const q = yield* g.pick(
        C,
        msg('Trash a resource'),
        g.rig.filter((t) => printed(t)?.type === 'resource'),
        false,
        undefined,
        { purpose: 'trash', hint: msg('Then install and rez a card from Archives for free.') },
      )
      if (q) yield* g.trash(q)
      const card = yield* g.pick(
        C,
        msg('Install and rez from Archives for free'),
        g.corp.discard.filter((t) => g.canInstall(t, Infinity)),
        false,
        undefined,
        { installDiscount: Infinity, hint: msg('Choose a server next. If the card can’t be rezzed, reveal it.') },
      )
      if (card) yield* g.installAndRez(card, Infinity)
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
      yield* g.damage(hypoxiaDamage, 'core', p)
      actionChange(g, p, -1)
      remove(g, p)
    },
  },
  simulation_reset: {
    play: function* (g, p) {
      const list = yield* trashFromHand(g, p, 5, {
        optional: true, hint: msg('Then shuffle that many cards from Archives into R&D and draw that many.'),
      })
      yield* shuffleIntoRD(g, p, 'discard', list.length, {
        hint: msg('Then draw {0} and remove Simulation Reset from the game.', list.length),
      })
      if (list.length) yield* g.draw(C, list.length)
      remove(g, p)
    },
  },
  nonequivalent_exchange: {
    play: function* (g, p) {
      yield* g.gainFrom(p, 5)
      if (yield* g.yes(C, msg('Give both players {0} credits?', 2), p)) {
        g.gain(R, 2)
        yield* g.gainFrom(p, 2)
      }
    },
  },
  shipment_from_vladisibirsk: {
    canPlay: (g) => g.runner.tags >= 2,
    play: function* (g, p) {
      for (let i = 1; i <= 4; i++) yield* advance(1, {
        prompt: msg('Place advancement counter {0} of 4', i),
        hint: msg('You can split the counters or keep choosing the same card.'),
      })(g, p)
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
