import { cardName, labeled, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { runChoice } from '../../persistentChoices.ts'
import { orderAs, type Definition, type Effect, type Game, type Piece } from '../../api.ts'
import { encounterRez } from '../shared/corpTiming.ts'
import { psi } from '../shared/events.ts'
import { accessOrigin } from '../../pieces.ts'
import {
  C,
  ability,
  attacks,
  fromHere,
  ice,
  moveGrid,
  onStart,
  once,
  own,
  remote,
  server,
  threat,
  used,
} from '../shared/resources.ts'

const boostsAdvancedIce = (source: Piece, target: Piece) => ice(target) && target.server === source.server

const move: Effect = orderAs(g => g.observes('moveGrid') ? undefined : 'moveGrid', function* (g, p) {
  yield* moveGrid(g, p)
})

const otherRezzedIce = (g: Game, target?: Piece) =>
  g.installed(C).filter(i => ice(i) && i.rezzed && i !== target)

const movedCard: Effect = function* (g, p) {
  const q = yield* g.pick(
    C,
    msg('Place a first advancement counter?'),
    server(g, p)?.ice.filter((t) => !t.counters.advancement) || [],
    true,
    p,
    { purpose: 'advance' },
  )
  if (q) g.placeAdvancement(q, 1, p)
}

const installRez: Effect = function* (g, p) {
  if (!(yield* g.yes(C, msg('Search R&D for ice to install and rez?'), p))) return
  const q = yield* g.pick(C, msg('Choose ice'), g.corp.deck.filter(ice), true)
  if (q) g.move(q, 'other')
  g.shuffle(C)
  if (!q) return
  yield* g.installAndRez(q, 3)
}

export const upgradeCards: Record<string, Definition> = {
  vovo_ozetti: {
    smartRez: ({ game, window }) => window === 'end-window' && game.active === C,
    mod: { rezCost: (g, p, t) => (t && t.server === p.server && (ice(t) || threat(g) >= 4) ? -2 : 0) },
    when: { turnEnd: own },
    on: { turnEnd: move },
  },
  adrian_seis: {
    smartRez: ({ game, window }) => window === 'end-window' && game.active === C,
    when: { turnEnd: own, success: attacks },
    on: {
      turnEnd: move,
      success: function* (g, p) {
        if (yield* psi(g, p, { match: msg('Skip Adrian Seis'), differ: msg('Access only Adrian Seis') })) {
          g.run!.flags.onlyAccess = 1
          g.run!.flags['only:' + p.uid] = 1
        } else g.run!.flags['skip:' + p.uid] = 1
      },
    },
  },
  daniela_jorge_inacio: {
    persistent: { mod: ['stealGrip'] },
    mod: {
      trashGrip: (_g, p, t) => (p === t ? 2 : 0),
      stealGrip: (_g, p, t) => (t && accessOrigin(t) === p.server ? 2 : 0),
    },
  },
  angelique_garza_correa: {
    handAbilities: (g, p, s) =>
      s === C && threat(g) >= 3 && g.corp.clicks > 0 && g.money(C) >= 1
        ? [
            {
              kind: 'expend',
              card: p.uid,
              id: p.id,
              ...labeled(msg('Expend for 1 meat damage')),
              exec: function* () {
                yield* g.fund(C, 1, { clicks: 1, reason: 'expend' })
                g.revealCards(C, [p])
                yield* g.trash(p, true)
                yield* g.damage(1, 'meat', p)
              },
            },
          ]
        : [],
    when: { access: (_g, p) => p.rezzed },
    access: function* (g, p) {
      if (g.money(C) >= 2 && (yield* g.yes(C, {
        prompt: msg('Pay 2₡ to do 2 meat damage?'), yes: msg('Pay {0}₡', 2), no: msg('Skip damage'),
      }, p))) {
        yield* g.fund(C, 2)
        yield* g.damage(2, 'meat', p)
      }
    },
  },
  tucana: {
    persistent: { on: ['steal', 'score'] },
    location: remote,
    when: { score: fromHere, steal: fromHere },
    on: { score: installRez, steal: installRez },
  },
  brasilia_government_grid: {
    turnLimits: [turnLimit('Ice boost')],
    when: { rez: (g, p, t) => !!t && ice(t) && attacks(g, p) && once(g, p) },
    on: {
      rez: orderAs((g, _p, t) => otherRezzedIce(g, t).length ? undefined : 'unavailable', function* (g, p, t) {
        const q = yield* g.pick(
          C,
          msg('Derez another ice to give {0} +3 strength for this run?', cardName(t!.card.title)),
          otherRezzedIce(g, t),
          true,
          p,
          { verb: 'Derez', declineLabel: 'Skip boost' },
        )
        if (q && t) {
          used(g, p)
          q.rezzed = false
          yield* g.emit('derez', q)
          const key = 'strength:' + t.uid
          g.run!.flags[key] = (g.run!.flags[key] ?? 0) + 3
          runChoice(g, p, { card: t, effect: msg('This ice gets +3 strength for the rest of the run.') })
        }
      }),
    },
  },
  the_holo_man: {
    turnLimits: [turnLimit('Place advancement counters')],
    ...onStart(move),
    abilities: ability(
      'Spend 1 click and 4 credits for advancement counters',
      function* (g, p) {
        const s = server(g, p)!
        const q = yield* g.pick(
          C,
          msg('Place advancement counters'),
          [...s.ice, ...s.root],
          false,
          undefined,
          { purpose: 'advance' },
        )
        if (q) {
          used(g, p)
          yield* g.fund(C, 4)
          g.placeAdvancement(q, g.flags.installedHQ ? 2 : 3, p)
        }
      },
      1,
      (g, p) => once(g, p) && g.money(C) >= 4,
    ),
  },
  isaac_liberdade: {
    ...encounterRez('root', (_g, ice) => !!ice.counters.advancement,
      ({ game, window }) => window === 'end-window' && game.active === C),
    boostsAdvancedIce,
    mod: { strength: (_g, p, t) => (t && boostsAdvancedIce(p, t) && t.counters.advancement ? 2 : 0) },
    when: { turnEnd: own, moveGrid: (_g, p, t) => p === t },
    on: { turnEnd: move, moveGrid: movedCard },
  },
}
