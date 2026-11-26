import type { Definition } from '../../api.ts'
import { C, R, actionChange, advance, defended, hasTag, ice, install, select } from '../shared/events.ts'

export const operationCards: Record<string, Definition> = {
  caveat_emptor: {
    play: function* (g, p) {
      const more = yield* g.choose(
        C,
        p.card.title,
        [
          { value: 'lose-click', label: 'Gain 6 · Runner loses a click next turn' },
          { value: 'gain-click', label: 'Gain 10 · Runner gains a click next turn' },
        ],
        p,
      )
      yield* g.gainFrom(p, more ? 10 : 6)
      actionChange(g, more ? 1 : -1)
    },
  },
  realloc: {
    play: function* (g, p) {
      const targets = yield* select(
        g,
        C,
        'Refund and derez 2 ice',
        g.installed(C).filter((c) => ice(c) && c.rezzed),
        2,
        false,
      )
      for (const q of targets) {
        yield* g.gainFrom(p, q.card.cost ?? 0)
        q.rezzed = false
        yield* g.emit('derez', q)
      }
    },
  },
  retirement_plan: {
    play: function* (g) {
      yield* install(
        g,
        C,
        g.corp.discard.filter((c) => c.card.type !== 'upgrade'),
        0,
        false,
      )
    },
  },
  cultivate: {
    play: function* (g) {
      const list = g.corp.deck.slice(0, 5)
      if (!list.length) return
      g.log('Top of R&D · ' + list.map((q) => q.card.title).join(', '), C)
      const discarded = yield* g.pick(C, 'Trash a card from R&D', list, false, undefined, { purpose: 'trash' })
      if (discarded) yield* g.trash(discarded)
      const q = yield* g.pick(
        C,
        'Add a card to HQ',
        list.filter((t) => t.zone === 'deck'),
      )
      if (q) g.move(q, 'hand')
      const order = yield* select(
        g,
        C,
        'Arrange R&D · choose the top card first',
        list.filter((t) => t.zone === 'deck'),
        3,
        false,
      )
      for (const t of order.reverse()) g.move(t, 'deck')
    },
  },
  unleash: {
    canPlay: hasTag,
    payExtra: function* (g, p) {
      yield* g.removeTags(1, p)
    },
    play: function* (g) {
      const q = yield* g.pick(
        C,
        'Rez a piece of ice for free',
        g.installed(C).filter((t) => ice(t) && !t.rezzed),
      )
      if (!q) return
      yield* g.rez(q, Infinity)
      const subs = g.subs(q)
      if (q.rezzed && subs.length) {
        const i = yield* g.choose(
          C,
          'Resolve one subroutine?',
          [
            ...subs.map((s, i) => ({ value: i, label: s.label, subEffect: s.effect.subEffect })),
            { value: 'decline', label: 'Decline', mode: 'decline' },
          ],
          q,
        )
        if (subs[i]) yield* g.fireSub(q, subs[i])
      }
    },
  },
  flood_the_market: {
    play: function* (g, p) {
      yield* advance(defended(g))(g, p)
    },
  },
  scapegoat: {
    play: function* (g, p) {
      if (
        !(yield* g.choose(
          R,
          p.card.title,
          [
            { value: 'publicity', label: 'Remove 2 bad publicity' },
            { value: 'shuffle', label: 'Corp chooses one of your installed cards to shuffle away' },
          ],
          p,
        ))
      )
        yield* g.badPublicity(-2)
      else {
        const q = yield* g.pick(C, 'Shuffle a Runner card into the stack', g.rig)
        if (q) {
          yield* g.uninstall(q, 'deck')
          g.shuffle(R)
        }
      }
    },
  },
  myoshu: {
    canPlay: (g) => !!g.flags.scoredOlder,
    play: function* (g, p) {
      g.move(p, 'scored')
    },
    mod: { points: (_g, p, t) => (t === p ? 2 : 0) },
  },
  reanimation_protocol: {
    play: function* (g) {
      const q = yield* g.pick(
        C,
        'Install and rez ice from Archives',
        g.corp.discard.filter(ice),
        false,
        undefined,
        { purpose: 'install' },
      )
      if (!q) return
      yield* g.installAndRez(q, 10)
      if (q.rezzed && !q.card.subtypes.includes('liability')) yield* g.badPublicity(1)
    },
  },
  vulture_fund: {
    play: function* (g, p) {
      g.gain(C, 14)
      yield* g.badPublicity(1)
      yield* g.emit('agendaOpCredit', p)
    },
  },
}
