import { describeSub } from '../../encounterSubs.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import type { Definition, Effect, Game, Piece, SmartContext, Subroutine } from '../../api.ts'
import { orderAs } from '../../api.ts'
import { def, prevented } from '../../pieces.ts'
import { beforeVirusCashOut, beforeVirusTrigger, hasPurgeEffect, purge } from '../../purge.ts'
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

const offerPurge = (g: Game) => g.manualTiming(C) || hasPurgeEffect(g)

function purgeWindow(ctx: SmartContext) {
  const { game: g, window } = ctx
  if (corpTiming.beforeIceOrAccess(ctx)) return hasPurgeEffect(g)
  if (window === 'response') return beforeVirusCashOut(g)
  return window === 'start-window' && beforeVirusTrigger(g)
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

const subChoices = (source: Piece, list: Subroutine[]) =>
  list.map((s, i) => ({
    value: 'sub/' + source.uid + '/' + i, mode: i, ...labeled(joinMessages([msg('#{0}', i + 1), msg(s.label)])), subEffect: s.effect.subEffect,
  }))

export const upgradeCards: Record<string, Definition> = {
  mavirus: {
    rezBluff: { purge: true },
    smartRez: purgeWindow,
    revealFromRD: true,
    smartStop: purgeWindow,

    // Accessing this before a different card creates a virus can avoid a purge.
    // Suppress the empty purge question, but keep that access order available.
    access: orderAs((g, p) => !p.rezzed && !offerPurge(g) ? 'dormant' : undefined, function* (g, p) {
      if (offerPurge(g) && (yield* g.yes(C, {
        prompt: p.rezzed ? msg('Purge virus counters? Mavirus does 1 net damage either way.') : msg('Purge virus counters?'),
        yes: msg('Purge'), no: msg('Decline'),
      }, p, 'purge'))) yield* purge(g, p)
      if (p.rezzed) yield* g.damage(1, 'net', p)
    }),
    abilities: ability('Trash to purge virus counters', function* (g, p) {
      yield* g.trash(p)
      yield* purge(g, p)
    }),
  },
  vladisibirsk_city_grid: {
    turnLimits: [turnLimit('Move advancement counters')],
    rezBluff: {
      afterDiscard: g => g.servers.some(s => !s.root.some(p => p.rezzed && g.subtype(p, 'region')) &&
        s.root.some(p => !p.rezzed && !p.faceup && p.counters.advancement >= 2 &&
          s.root.some(q => q !== p && ((!q.rezzed && !q.faceup) || q.card.type === 'agenda' || def(q).advanceable)))),
    },
    smartBluff: (g, p, window) => window === 'end-window' && g.active === R && once(g, p) &&
      p.counters.advancement >= 2 && !!server(g, p)?.root.some(q => !q.rezzed && !q.faceup),
    smartRez: ({ game: g, source: p, window }) =>
      window === 'end-window' && g.active === R && once(g, p) && p.counters.advancement >= 2 &&
      !!server(g, p)?.root.some(q => q !== p && ((!q.rezzed && !q.faceup) || advanceable(q))),
    smartStop: (ctx) =>
      (ctx.window === 'end-window' && ctx.game.active === 'runner') || corpTiming.advanceRoot(ctx),

    advanceable: true,
    abilities: ability(
      'Move 2 advancement counters',
      function* (g, p) {
        const q = yield* g.pick(
          C,
          msg('Move counters to another card'),
          server(g, p)!.root.filter((t) => t !== p && advanceable(t)),
          false,
          undefined,
          { purpose: 'advance' },
        )
        if (q) {
          used(g, p)
          increase(p, 'advancement', -2)
          g.placeAdvancement(q, 2, p)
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
    when: { access: (_g, p) => p.zone === 'installed' },
    access: function* (g, p) {
      if (
        g.money(C) < 2 ||
        !(yield* g.yes(C, {
          prompt: msg('Pay 2₡ to do 1 core damage? {0}', g.runner.clicks
            ? msg('The Runner can lose all remaining clicks to prevent it.')
            : msg('The Runner has no clicks left.')),
          yes: msg('Pay {0}₡', 2), no: msg('Skip damage'),
        }, p))
      )
        return
      yield* g.fund(C, 2)
      if (g.runner.clicks > 0 && (yield* g.yes(R, {
        prompt: msg('Lose all remaining clicks to prevent 1 core damage?'),
        yes: g.runner.clicks === 1 ? msg('Lose {0} click', 1) : msg('Lose {0} clicks', g.runner.clicks),
        no: g.runner.hand.length ? msg('Take 1 core damage') : msg('Take 1 · flatline'),
      }, p))) {
        g.changeClicks('runner', -g.runner.clicks, p)
        prevented(g, p, L.text('Prevented {damage}', { damage: L.damage(1, 'core') }), R)
      } else yield* g.damage(1, 'core', p)
    },
  },
  nanisivik_grid: {
    when: { approachServer: attacks },
    on: {
      // The order prompt must not disclose what the facedown cards are.
      approachServer: orderAs(g => g.corp.discard.some(t => !t.faceup) ? undefined : 'unavailable', function* (g, p) {
        const q = yield* g.pick(
          C,
          msg('Turn ice faceup in Archives?'),
          g.corp.discard.filter((t) => ice(t) && !t.faceup),
          true,
          p,
          { verb: 'Turn faceup', hint: msg('Choose one of its subroutines to resolve next. The ice stays in Archives.') },
        )
        if (!q) return
        g.revealCards(C, [q])
        q.faceup = true
        q.server = 'archives'
        const list = g.subs(q)
        if (!list.length) return
        const i = yield* g.choose(C, msg('Choose a subroutine to resolve now'), subChoices(q, list), q, 'fireSub')
        yield* g.fireSub(q, list[i])
      }),
    },
  },
  yakov_erikovich_avdakov: { when: { trash: hitTurn }, on: { trash: payout } },
  zato_city_grid: {
    rezBluff: { beforeApproach: true },
    smartRez: ({ game, source, window }) =>
      window === 'approach-ice' && attacks(game, source) && !!game.run!.ice?.rezzed,
    location: remote,
    when: { encounter: (g, p, t) => t?.server === p.server },
    on: {
      encounter: function* (g, p, t) {
        if (!t) return
        const list = g.run!.subs
        if (!list.length) return
        const i = yield* g.choose(
          C, msg('Choose a subroutine. You may then trash {0} to resolve it now.', cardName(t.card.title)),
          subChoices(t, list), p, 'fireSub',
        )
        const sub = list[i]
        g.run!.flags.preventEncounter = 0
        g.log(L.corp(L.text('{card} targets {effect}', { card: L.card('ZATO City Grid'), effect: describeSub(sub).labelMessage })))
        g.run!.encounterInstruction = joinMessages([msg('ZATO City Grid lets the Corp trash this ice to fire #{0}', i + 1), msg(sub.label)])
        yield* g.emit('beforeEncounter', t)
        delete g.run!.encounterInstruction
        if (g.run!.flags.preventEncounter) return
        if (yield* g.yes(C, {
          prompt: msg('Trash {0} to resolve #{1} now?', cardName(t.card.title), i + 1),
          yes: msg('Trash · fire #{0}', i + 1), no: msg('Keep ice'),
        }, p)) {
          yield* g.trash(t)
          yield* g.fireSub(t, sub)
        }
      },
    },
  },
}
