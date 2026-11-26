import type { Definition, Effect, Game, Piece } from '../../api.ts'
import { orderAs, registry } from '../../api.ts'
import * as corpTiming from '../shared/corpTiming.ts'
import {
  C,
  R,
  ability,
  advanceable,
  attacks,
  fromHere,
  ice,
  increase,
  once,
  remote,
  server,
  used,
} from '../shared/resources.ts'

const purge: Effect = function* (g) {
  for (const q of [...g.rig, ...g.installed(C)]) delete q.counters.virus
  yield* g.emit('purge')
}

const hitTurn = (g: Game, p: Piece, t?: Piece) =>
  !!t &&
  t.owner === C &&
  !!t.marks.fromInstalled &&
  t.server === p.server &&
  !g.flags.installTrash &&
  !t.marks.byGame

const payout: Effect = orderAs('fixed', function* (g) {
  g.gain(C, 2)
})

export const upgradeCards: Record<string, Definition> = {
  mavirus: {
    revealFromRD: true,
    smartStop: (ctx) => {
      if (!corpTiming.beforeIceOrAccess(ctx)) return false
      const g = ctx.game
      const infected = (p: Piece) => p.counters.virus > 0
      const affected = (p: Piece) =>
        infected(p) || (!!registry[p.id].on?.purge && registry[p.id].when?.purge?.(g, p) !== false)
      return (
        g.rig.some(affected) ||
        (!g.flags.purges && g.corp.scored.some(affected)) ||
        g.servers.some((s) => s.ice.some(infected) || s.root.some(infected))
      )
    },

    access: function* (g, p) {
      if (yield* g.yes(C, 'Purge virus counters?', p)) yield* purge(g, p)
      if (p.rezzed) yield* g.damage(1, 'net', p)
    },
    abilities: ability('Trash to purge virus counters', function* (g, p) {
      yield* g.trash(p)
      yield* purge(g, p)
    }),
  },
  vladisibirsk_city_grid: {
    smartStop: (ctx) =>
      (ctx.window === 'end-window' && ctx.game.active === 'runner') || corpTiming.advanceRoot(ctx),

    advanceable: true,
    abilities: ability(
      'Move 2 advancement counters',
      function* (g, p) {
        const q = yield* g.pick(
          C,
          'Move counters to another card',
          server(g, p)!.root.filter((t) => t !== p && advanceable(t)),
          false,
          undefined,
          { purpose: 'advance' },
        )
        if (q) {
          used(g, p)
          increase(p, 'advancement', -2)
          increase(q, 'advancement', 2)
        }
      },
      0,
      (g, p) =>
        once(g, p) &&
        p.counters.advancement >= 2 &&
        !!server(g, p)?.root.some((q) => q !== p && advanceable(q)),
    ),
  },
  djupstad_grid: {
    when: { score: fromHere },
    on: {
      score: function* (g, p) {
        yield* g.damage(1, 'core', p)
      },
    },
  },
  mr_hendrik: {
    access: function* (g, p) {
      if (
        p.zone !== 'installed' ||
        g.money(C) < 2 ||
        !(yield* g.yes(C, 'Pay 2 credits to do 1 core damage?', p))
      )
        return
      yield* g.fund(C, 2)
      if (g.runner.clicks > 0 && (yield* g.yes(R, 'Lose all clicks to prevent 1 core damage?', p)))
        g.runner.clicks = 0
      else yield* g.damage(1, 'core', p)
    },
  },
  nanisivik_grid: {
    when: { approachServer: attacks },
    on: {
      approachServer: function* (g, p) {
        const q = yield* g.pick(
          C,
          'Reveal ice to resolve one subroutine?',
          g.corp.discard.filter((t) => ice(t) && !t.faceup),
          true,
          p,
        )
        if (!q) return
        g.revealCards(C, [q])
        q.faceup = true
        q.server = 'archives'
        const list = g.subs(q)
        if (list.length)
          yield* g.fireSub(
            q,
            list[
              yield* g.choose(
                C,
                'Resolve a subroutine',
                list.map((s, i) => ({ value: 'sub/' + q.uid + '/' + i, label: s.label, subEffect: s.effect.subEffect })),
                q,
              )
            ],
          )
      },
    },
  },
  yakov_erikovich_avdakov: { when: { trash: hitTurn }, on: { trash: payout } },
  zato_city_grid: {
    location: remote,
    when: { encounter: (g, p, t) => t?.server === p.server },
    on: {
      encounter: function* (g, p, t) {
        if (!t) return
        const list = g.run!.subs
        if (!list.length) return
        const sub =
          list[
            yield* g.choose(
              C,
              'Choose a subroutine for Zato City Grid',
              list.map((s, i) => ({ value: 'sub/' + t.uid + '/' + i, label: s.label, subEffect: s.effect.subEffect })),
              p,
            )
          ]
        g.run!.flags.preventEncounter = 0
        g.log('ZATO City Grid targets ' + sub.label)
        yield* g.emit('beforeEncounter', t)
        if (g.run!.flags.preventEncounter) return
        if (yield* g.yes(C, 'Trash ' + t.card.title + ' to resolve ' + sub.label + '?', p)) {
          yield* g.trash(t)
          yield* g.fireSub(t, sub)
        }
      },
    },
  },
}
