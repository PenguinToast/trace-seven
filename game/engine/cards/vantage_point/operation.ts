import * as L from '../../logMessages.ts'
import { english, labeled, msg, type Message } from '../../messages.ts'
import { selectCards } from '../shared/selection.ts'
import type { Definition } from '../../api.ts'
import { C, R, actionChange, advance, arrangeRD, defended, hasTag, ice, install } from '../shared/events.ts'

export const operationCards: Record<string, Definition> = {
  caveat_emptor: {
    play: function* (g, p) {
      const more = yield* g.choose(
        C,
        msg('Adjust the Runner’s next turn'),
        [
          { value: 'lose-click', ...labeled(msg('Gain 6₡ · Runner gets 1 fewer click')) },
          { value: 'gain-click', ...labeled(msg('Gain 10₡ · Runner gets 1 extra click')) },
        ],
        p,
      )
      yield* g.gainFrom(p, more ? 10 : 6)
      actionChange(g, p, more ? 1 : -1)
    },
  },
  realloc: {
    play: function* (g, p) {
      const targets = yield* selectCards(
        g,
        C,
        msg('Choose 2 pieces of ice to derez'),
        g.installed(C).filter((c) => ice(c) && c.rezzed),
        2,
        {
          verb: 'Derez', purpose: 'derez',
          gain: c => c.card.cost ?? 0,
          hint: msg('Gain the printed rez cost of each in credits.'),
        },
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
      g.log(L.event(L.text('Top of {server}', { server: L.msg('R&D') }), L.list(list.map((q) => q.card.title))), C)
      const step = (zoneMessage: Message, taskMessage: Message, id?: string) => ({
        zone: english(zoneMessage), zoneMessage, task: english(taskMessage), taskMessage, id,
      })
      const steps = (trashed?: string, added?: string) => [
        step(msg('Archives'), msg('Trash {0}', 1), trashed),
        step(msg('HQ'), msg('Add 1'), added),
        step(msg('R&D'), msg('Order {0}', list.length - 2)),
      ].slice(0, list.length)
      const discarded = yield* g.pick(C, msg('Trash a card from R&D'), list, false, undefined, {
        purpose: 'trash', fromTop: list, steps: steps(),
      })
      if (discarded) yield* g.trash(discarded)
      const rest = list.filter(t => t.zone === 'deck')
      const q = yield* g.pick(C, msg('Add a card to HQ'), rest, false, undefined, {
        fromTop: rest, verb: 'To HQ', steps: steps(discarded?.id),
      })
      if (q) g.move(q, 'hand')
      const order = yield* arrangeRD(g, C, list.filter(t => t.zone === 'deck'), undefined, 'pickLast',
        { steps: steps(discarded?.id, q?.id) })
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
        msg('Rez a piece of ice for free'),
        g.installed(C).filter((t) => ice(t) && !t.rezzed),
      )
      if (!q) return
      yield* g.rez(q, Infinity)
      const subs = g.subs(q)
      if (q.rezzed && subs.length) {
        const i = yield* g.choose(
          C,
          msg('Resolve one subroutine?'),
          [
            ...subs.map((s, i) => ({ value: i, mode: i, ...labeled(msg(s.label)), subEffect: s.effect.subEffect })),
            { value: 'decline', ...labeled(msg('Decline')), mode: 'decline' },
          ],
          q, 'fireSub',
        )
        if (subs[i]) yield* g.fireSub(q, subs[i])
      }
    },
  },
  flood_the_market: {
    ai: { protectedRemotePayoff: 'advancement' },
    play: function* (g, p) {
      yield* advance(defended(g))(g, p)
    },
  },
  scapegoat: {
    play: function* (g, p) {
      if (
        !(yield* g.choose(
          R,
          msg('Choose what the Corp gets to do'),
          [
            { value: 'publicity', ...labeled(msg('Remove {0} bad publicity', Math.min(g.corp.badPub, 2))) },
            { value: 'shuffle', ...labeled(msg(g.rig.length ? 'Corp picks 1 installed card to shuffle into your stack' : 'Shuffle into stack · nothing installed')) },
          ],
          p,
        ))
      )
        yield* g.badPublicity(-2)
      else {
        const q = yield* g.pick(C, msg('Shuffle a Runner card into the stack'), g.rig, false, undefined, { verb: 'Shuffle in' })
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
      g.addToScore(p)
    },
    mod: { points: (_g, p, t) => (t === p ? 2 : 0) },
  },
  reanimation_protocol: {
    play: function* (g) {
      const q = yield* g.pick(
        C,
        msg('Install and rez ice from Archives'),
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
