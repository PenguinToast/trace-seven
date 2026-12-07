import { after, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { labeled, msg, serverName } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { orderAs } from '../../api.ts'
import type { Definition, Flow, Game, Piece, Site } from '../../api.ts'
import * as corpTiming from '../shared/corpTiming.ts'
import { agendaGainOrder, both, count, isCorp, once, paid } from '../shared/extras.ts'
import { moveGrid } from '../shared/resources.ts'

const gridTargets = (g: Game, p: Piece) =>
  g.servers.filter(
    (s) =>
      s.id !== p.server &&
      g.destinations(p).some((t) => s.id === t.id) &&
      !(p.card.subtypes.includes('region') && s.root.some((t) => t.card.subtypes.includes('region'))),
  )

const grids = (g: Game) =>
  g.installed('corp').filter((t) => t.card.type === 'upgrade' && t.rezzed && gridTargets(g, t).length)

const installed = (_g: Game, p: Piece) => p.zone === 'installed'

const pendingTags = (g: Game, p: Piece) => p.marks.scored === g.serial

export const agendaCards: Record<string, Definition> = {
  melies_city_luxury_line: {
    canSteal: (g) => g.runner.clicks > 0,
    stealLabel: 'spend 1 click',
    beforeSteal: function* (g, p) {
      g.spendClicks('runner', 1, p)
    },
    score: orderAs('fixed', function* (g) {
      g.changeClicks('corp', 1)
    }),
  },
  lotus_haze: {
    smartStop: corpTiming.beforeIceOrAccess,

    score: count(3),
    abilities: paid(
      'Spend 1 agenda counter to move a rezzed upgrade',
      msg('Move'),
      function* (g, p) {
        return yield* follow(g.pick('corp', msg('Choose an upgrade to move'), grids(g), false, p, {
          verb: 'Move',
          hint: msg('Choose its new server next. The upgrade stays rezzed.'),
        }), lotusHazeAbilitiesAfterPick, { g })
      },
      (g) => grids(g).length > 0,
    ),
  },
  witch_hunt: {
    scoreEffect: pendingTags,
    ...both(function* (g, p) {
      p.marks.scored = g.serial
      yield* g.badPublicity(1)
    }),
    when: { actionEnd: pendingTags },
    on: {
      actionEnd: function* (g, p) {
        return yield* follow(g.removeTags(g.runner.tags, p), witchHuntOnActionEndAfterRemoveTags, { g, p })
      },
    },
  },
  sacrifice_zone_expansion: {
    turnLimits: [
      turnLimit('Advancement bonus', (g, p) => p.marks.first === g.serial, installed),
      turnLimit('Meat damage', undefined, installed),
    ],
    faceup: true,
    when: {
      advance: (g, p, t) => t === p && p.marks.first !== g.serial,
      success: (g, p) =>
        p.zone === 'installed' && g.run?.server !== p.server && once(g, p) && p.counters.advancement > 0,
    },
    on: {
      advance: orderAs(agendaGainOrder, function* (g, p) {
        p.marks.first = g.serial
        yield* g.gainFrom(p, 3)
      }),
      success: function* (g, p) {
        return yield* follow(g.yes('corp', msg('Remove an advancement to do 1 meat damage?'), p), sacrificeZoneExpansionOnSuccessAfterYes, { g, p })
      },
    },
  },
  let_them_dream: {
    ai: { stolenPoints: { adjustment: -1 } },
    stolenActive: true,
    scoreEffect: 'runner',
    mod: { points: (g, p, t) => (p === t && !isCorp(g, p) ? -1 : 0) },
    score: function* (g, p) {
      return yield* follow(g.choose(
        'corp',
        msg('Which central server will you search for an agenda?'),
        [
          { value: 'hq', ...labeled(msg('HQ')) },
          { value: 'rd', ...labeled(msg('R&D')) },
          { value: 'archives', ...labeled(msg('Archives')) },
          { value: 'decline', ...labeled(msg('Skip search')) },
        ],
        p,
        'targetServer',
      ), letThemDreamScoreAfterChoose, { g, p })
    },
  },
}

const lotusHazeAbilitiesAfterPick = after('lotus_haze', 'abilities-after-pick',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    if (!t) return
    const list = gridTargets(g, t)
    return yield* follow(g.choose(
          'corp',
          msg('Move to which root?'),
          list.map((s) => ({ value: s.id, ...labeled(serverName(s.label)) })),
          t,
          'moveUpgrade',
        ), lotusHazeAbilitiesAfterChoose, { g, list, t })
  })

const witchHuntOnActionEndAfterRemoveTags = after('witch_hunt', 'on-action-end-after-remove-tags',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    return yield* follow(g.tag(3), witchHuntOnActionEndAfterTag, { p })
  })

const sacrificeZoneExpansionOnSuccessAfterYes = after('sacrifice_zone_expansion', 'on-success-after-yes',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      p.marks.used = g.serial
      p.counters.advancement--
      g.log(L.corp(L.text('Corp spends {counter}', { counter: L.counter(1, 'advancement') }), L.card(p.card.title)))
      yield* g.damage(1, 'meat', p)
    }
  })

const letThemDreamScoreAfterChoose = after('let_them_dream', 'score-after-choose',
  function* ({ g, p }: { g: Game; p: Piece }, n: number): Flow {
    if (n === 3) return
    return yield* follow(g.pick(
      'corp',
      msg('Reveal an agenda'),
      [g.corp.hand, g.corp.deck, g.corp.discard][n].filter((t) => t.card.type === 'agenda'),
      true,
      p,
      {
        verb: 'Reveal',
        hint: msg('Then choose HQ or the bottom of R&D.'),
        declineLabel: n === 1 ? 'Shuffle only' : 'Reveal none',
      },
    ), letThemDreamScoreAfterPick, { g, n })
  })

const lotusHazeAbilitiesAfterChoose = after('lotus_haze', 'abilities-after-choose',
  function* ({ g, list, t }: { g: Game; list: Site[]; t: Piece }, answer: number): Flow {
    return yield* moveGrid(g, t, list[answer].id)
  })

const witchHuntOnActionEndAfterTag = after('witch_hunt', 'on-action-end-after-tag',
  function* ({ p }: { p: Piece }): Flow {
    delete p.marks.scored
  })

const letThemDreamScoreAfterPick = after('let_them_dream', 'score-after-pick',
  function* ({ g, n }: { g: Game; n: number }, t: Piece | undefined): Flow {
    if (n === 1) g.shuffle('corp')
    if (t) {
      g.revealCards('corp', [t])
      return yield* follow(g.choose(
          'corp',
          msg('Where should the revealed agenda go?'),
          [
            { value: 'hq', ...labeled(msg(n === 0 ? 'Keep in HQ' : 'Add to HQ')) },
            { value: 'bottom', ...labeled(msg('Bottom of R&D')) },
          ],
          t,
        ), placeRevealedAgenda, { g, t })
    }
  })

const placeRevealedAgenda = after('let_them_dream', 'place-revealed-agenda',
  function* ({ g, t }: { g: Game; t: Piece }, answer: number): Flow {
    if (answer) {
      g.move(t, 'deck')
      g.corp.deck.push(g.corp.deck.shift()!)
    } else g.move(t, 'hand')
  })
