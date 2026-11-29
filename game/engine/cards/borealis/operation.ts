import type { Definition, Piece } from '../../api.ts'
import {
  C,
  R,
  actionChange,
  advance,
  hasTag,
  install,
  remove,
  select,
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
        const q = yield* install(g, C, g.corp.hand, 0, true, 'new')
        if (!q) break
        targets.push(q)
      }
      for (const q of targets) {
        if (q.zone !== 'installed') continue
        g.placeAdvancement(q, 2, p)
        q.marks.noScoreRez = g.serial
      }
    },
  },
  backroom_machinations: {
    canPlay: hasTag,
    payExtra: function* (g, p) {
      yield* g.removeTags(1, p)
    },
    play: function* (g, p) {
      g.move(p, 'scored')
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
      const targets = yield* select(g, C, 'Trash rezzed cards for tags', list, list.length, true, false, 'trash')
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
        g.rig.filter((t) => t.card.type === 'resource'),
        false,
        undefined,
        { purpose: 'trash' },
      )
      if (q) yield* g.trash(q)
      const card = yield* g.pick(
        C,
        'Choose a card to install',
        g.corp.discard.filter((t) => g.canInstall(t, Infinity)),
        false,
        undefined,
        { installDiscount: Infinity },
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
    play: function* (g, p) {
      yield* g.damage(1, 'core', p)
      actionChange(g, -1)
      remove(g, p)
    },
  },
  simulation_reset: {
    play: function* (g, p) {
      const list = yield* select(g, C, 'Trash up to 5 cards in HQ', g.corp.hand, 5, true, false, 'trash')
      yield* g.trashMany(list, C)
      const saved = yield* select(
        g,
        C,
        'Shuffle cards from Archives into R&D',
        g.corp.discard,
        list.length,
        false,
        false,
        'recycle',
      )
      for (const c of saved) g.move(c, 'deck')
      g.shuffle(C)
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
      for (let i = 0; i < 4; i++) yield* advance(1)(g, p)
    },
  },
  end_of_the_line: {
    canPlay: hasTag,
    payExtra: function* (g, p) {
      yield* g.removeTags(1, p)
    },
    play: function* (g, p) {
      yield* g.damage(4, 'meat', p)
    },
  },
}
