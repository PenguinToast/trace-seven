import { ask, after, follow } from '../../effects.ts'
import { describeSub } from '../../encounterSubs.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece, SmartContext, Subroutine } from '../../api.ts'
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
      if (offerPurge(g)) return yield* mavirusPurgeConfirm({ g, p })
      return yield* mavirusDamage({ g, p })
    }),
    abilities: ability('Trash to purge virus counters', function* (g, p) {
      return yield* follow(g.trash(p), mavirusTrashToPurge, { g, p })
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
        return yield* vladisibirskMoveCountersTarget({ g, p })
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
      if (g.money(C) < 2) return
      return yield* hendrikPaymentConfirm({ g, p })
    },
  },
  nanisivik_grid: {
    when: { approachServer: attacks },
    on: {
      // The order prompt must not disclose what the facedown cards are.
      approachServer: orderAs(g => g.corp.discard.some(t => !t.faceup) ? undefined : 'unavailable', function* (g, p) {
        return yield* nanisivikRevealIceTarget({ g, p })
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
        if (g.run!.subs.length) return yield* zatoSelectSubroutineChoice({ g, p, t })
      },
    },
  },
}

const mavirusTrashToPurge = after({ card: 'mavirus', do: 'purge-virus-counters' },
  function* ({ g, p }: CardContext): Flow {
    yield* purge(g, p)
  })

const vladisibirskMoveCountersTarget = ask({ card: 'vladisibirsk_city_grid', choose: 'card-to-receive-advancements', amount: 2 },
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Move counters to another card'),
    server(g, p)!.root.filter((t) => t !== p && advanceable(t)),
    false,
    undefined,
    { purpose: 'advance' },
  ),
  function* ({ g, p }, q): Flow {
    if (q) {
      used(g, p)
      increase(p, 'advancement', -2)
      g.placeAdvancement(q, 2, p)
    }
  })

const hendrikOfferPrevention = after({ card: 'mr_hendrik', do: 'deal-preventable-damage', damageType: 'core', amount: 1 },
  function* ({ g, p }: CardContext): Flow {
    if (g.runner.clicks > 0) return yield* hendrikPreventConfirm({ g, p })
    yield* g.damage(1, 'core', p)
  })

const nanisivikRevealIceTarget = ask({ card: 'nanisivik_grid', choose: 'archives-ice-to-reveal' },
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Turn ice faceup in Archives?'),
    g.corp.discard.filter((t) => ice(t) && !t.faceup),
    true,
    p,
    { verb: 'Turn faceup', hint: msg('Choose one of its subroutines to resolve next. The ice stays in Archives.') },
  ),
  function* ({ g }, q): Flow {
    if (!q) return
    g.revealCards(C, [q])
    q.faceup = true
    q.server = 'archives'
    if (g.subs(q).length) return yield* nanisivikFireSubroutineChoice({ g, q })
  })

const zatoSelectSubroutineChoice = ask({ card: 'zato_city_grid', choose: 'subroutine-to-fire' },
  ({ g, p, t }: { g: Game; p: Piece; t: Piece }) => g.choose(
    C, msg('Choose a subroutine. You may then trash {0} to resolve it now.', cardName(t.card.title)),
    subChoices(t, g.run!.subs), p, 'fireSub',
  ),
  function* ({ g, p, t }, i): Flow {
    const sub = g.run!.subs[i]
    g.run!.flags.preventEncounter = 0
    g.log(L.corp(L.text('{card} targets {effect}', { card: L.card('ZATO City Grid'), effect: describeSub(sub).labelMessage })))
    g.run!.encounterInstruction = { index: i, sub }
    return yield* follow(g.emit('beforeEncounter', t), zatoOfferTrash, { g, p, t })
  })

const nanisivikFireSubroutineChoice = ask({ card: 'nanisivik_grid', choose: 'subroutine-to-fire' },
  ({ g, q }: { g: Game; q: Piece }) => g.choose(C, msg('Choose a subroutine to resolve now'), subChoices(q, g.subs(q)), q, 'fireSub'),
  function* ({ g, q }, i): Flow {
    yield* g.fireSub(q, g.subs(q)[i])
  })

const zatoOfferTrash = after({ card: 'zato_city_grid', do: 'offer-trash-if-encounter-allowed' },
  function* ({ g, p, t }: { g: Game; p: Piece; t: Piece }): Flow {
    const { index, sub } = g.run!.encounterInstruction!
    delete g.run!.encounterInstruction
    if (g.run!.flags.preventEncounter) return
    return yield* zatoTrashIceConfirm({ g, p, t, subroutineNumber: index + 1, sub })
  })

const zatoTrashIceConfirm = ask({ card: 'zato_city_grid', choose: 'trash-ice-to-fire-subroutine' },
  ({ g, p, t, subroutineNumber }: { g: Game; p: Piece; t: Piece; subroutineNumber: number; sub: Subroutine }) => g.yes(C, {
    prompt: msg('Trash {0} to resolve #{1} now?', cardName(t.card.title), subroutineNumber),
    yes: msg('Trash · fire #{0}', subroutineNumber), no: msg('Keep ice'),
  }, p),
  function* ({ g, t, sub }, answer): Flow {
    if (answer) return yield* follow(g.trash(t), zatoFireSubroutine, { g, t, sub })
  })

const zatoFireSubroutine = after({ card: 'zato_city_grid', do: 'fire-subroutine' },
  function* ({ g, t, sub }: { g: Game; t: Piece; sub: Subroutine }): Flow {
    yield* g.fireSub(t, sub)
  })

type Upgrade = CardContext
const mavirusPurgeConfirm = ask({ card: 'mavirus', choose: 'purge-virus-counters' },
  ({ g, p }: CardContext) => g.yes(C, {
    prompt: p.rezzed ? msg('Purge virus counters? Mavirus does 1 net damage either way.') : msg('Purge virus counters?'),
    yes: msg('Purge'), no: msg('Decline'),
  }, p, 'purge'),
  function* (state, accepted): Flow {
    if (accepted) return yield* follow(purge(state.g, state.p), mavirusPurged, state)
    return yield* mavirusDamage(state)
  })

const mavirusPurged = after({ card: 'mavirus', do: 'deal-damage-if-rezzed', damageType: 'net', amount: 1 }, mavirusDamage)
function* mavirusDamage({ g, p }: Upgrade): Flow {
  if (p.rezzed) yield* g.damage(1, 'net', p)
}

const hendrikPaymentConfirm = ask({ card: 'mr_hendrik', choose: 'pay-to-deal-core-damage', cost: 2 },
  ({ g, p }: CardContext) => g.yes(C, {
    prompt: msg('Pay 2₡ to do 1 core damage? {0}', g.runner.clicks
      ? msg('The Runner can lose all remaining clicks to prevent it.')
      : msg('The Runner has no clicks left.')),
    yes: msg('Pay {0}₡', 2), no: msg('Skip damage'),
  }, p),
  function* ({ g, p }, pay): Flow {
    if (pay) return yield* follow(g.fund(C, 2), hendrikOfferPrevention, { g, p })
  })

const hendrikPreventConfirm = ask({ card: 'mr_hendrik', choose: 'lose-clicks-to-prevent-core-damage' },
  ({ g, p }: CardContext) => g.yes(R, {
    prompt: msg('Lose all remaining clicks to prevent 1 core damage?'),
    yes: g.runner.clicks === 1 ? msg('Lose {0} click', 1) : msg('Lose {0} clicks', g.runner.clicks),
    no: g.runner.hand.length ? msg('Take 1 core damage') : msg('Take 1 · flatline'),
  }, p),
  function* ({ g, p }, prevent): Flow {
    if (prevent) {
      g.changeClicks('runner', -g.runner.clicks, p)
      prevented(g, p, L.text('Prevented {damage}', { damage: L.damage(1, 'core') }), R)
    } else yield* g.damage(1, 'core', p)
  })
