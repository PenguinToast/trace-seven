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

export const operationCards: Record<string, Definition> = {
  big_deal: {
    play: function* (g, p) {
      const q = yield* g.pick(
        C,
        'Place 4 advancement counters',
        [...g.installed(C), ...g.rig],
        false,
        undefined,
        { purpose: 'advance' },
      )
      if (q) {
        g.placeAdvancement(q, 4, p)
        if (g.canScore(q) && (yield* g.yes(C, 'Score ' + q.card.title + '?', p))) yield* g.score(q)
      }
      remove(g, p)
    },
  },
  mitosis: {
    playWarning: g => g.corp.hand.some(t => g.canInstall(t) && g.destinations(t).some(s => s.id === 'new'))
      ? undefined : 'Nothing to install',
    play: function* (g, p) {
      const targets: Piece[] = []
      for (let i = 0; i < 2; i++) {
        const q = yield* install(g, C, g.corp.hand, 0, true, 'new', undefined, {
          prompt: i ? 'Install a second card from HQ?' : 'Install up to 2 cards from HQ',
          hint: (i ? 'Installed ' + targets[0].card.title + '. ' : '') +
            'Once you finish, each gets 2 advancement counters. You can’t score or rez them this turn.',
          declineLabel: i ? 'Finish with 1' : 'Install none',
        })
        if (!q) break
        targets.push(q)
      }
      for (const q of targets) {
        if (q.zone !== 'installed') continue
        g.placeAdvancement(q, 2, p)
        q.marks.noScoreRez = g.serial
        turnChoice(g, p, { card: q, effect: 'The Corp can’t score or rez this card this turn.' })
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
        'Trash a card for 3 more credits?',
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
      const targets = yield* selectCards(g, C, 'Choose rezzed cards to trash', list, list.length, {
        optional: true, purpose: 'trash', verb: 'Trash',
        hint: 'Give the Runner 1 tag for each card trashed.',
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
        'Trash a resource',
        g.rig.filter((t) => printed(t)?.type === 'resource'),
        false,
        undefined,
        { purpose: 'trash', hint: 'Then install and rez a card from Archives for free.' },
      )
      if (q) yield* g.trash(q)
      const card = yield* g.pick(
        C,
        'Install and rez from Archives for free',
        g.corp.discard.filter((t) => g.canInstall(t, Infinity)),
        false,
        undefined,
        { installDiscount: Infinity, hint: 'Choose a server next. If the card can’t be rezzed, reveal it.' },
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
    canPlay: hasTag,
    damageThreat: { requiresTag: true, applies: g => g.runner.hand.length < 1 },
    play: function* (g, p) {
      yield* g.damage(1, 'core', p)
      actionChange(g, p, -1)
      remove(g, p)
    },
  },
  simulation_reset: {
    play: function* (g, p) {
      const list = yield* trashFromHand(g, p, 5, {
        optional: true, hint: 'Then shuffle that many cards from Archives into R&D and draw that many.',
      })
      yield* shuffleIntoRD(g, p, 'discard', list.length, {
        hint: 'Then draw ' + list.length + ' and remove Simulation Reset from the game.',
      })
      if (list.length) yield* g.draw(C, list.length)
      remove(g, p)
    },
  },
  nonequivalent_exchange: {
    play: function* (g, p) {
      yield* g.gainFrom(p, 5)
      if (yield* g.yes(C, 'Give both players 2 credits?', p)) {
        g.gain(R, 2)
        yield* g.gainFrom(p, 2)
      }
    },
  },
  shipment_from_vladisibirsk: {
    canPlay: (g) => g.runner.tags >= 2,
    play: function* (g, p) {
      for (let i = 1; i <= 4; i++) yield* advance(1, {
        prompt: 'Place advancement counter ' + i + ' of 4',
        hint: 'You can split the counters or keep choosing the same card.',
      })(g, p)
    },
  },
  end_of_the_line: {
    canPlay: hasTag,
    damageThreat: { requiresTag: true, applies: g => g.runner.hand.length < 4 },
    payExtra: function* (g, p) {
      yield* g.removeTags(1, p)
    },
    play: function* (g, p) {
      yield* g.damage(4, 'meat', p)
    },
  },
}
