import type { Definition, Flow, Game, Piece } from '../../api.ts'
import { registry } from '../../api.ts'
import * as corpTiming from '../shared/corpTiming.ts'
import { advance, all, both, count, free, gain, installRez, isCorp, once, paid } from '../shared/extras.ts'

const programs = (g: Game) => g.rig.filter((t) => t.card.type === 'program')

function* forfeit(g: Game, p: Piece): Flow {
  g.move(p, 'other')
  g.log('Corp forfeits ' + p.card.title)
  yield* g.emit('forfeit', p)
}

const replacements = (g: Game, p: Piece) =>
  g.corp.hand.filter((t) => {
    if (t.card.type === 'operation' || (p.card.type === 'ice') !== (t.card.type === 'ice')) return false
    if (!g.destinations(t).some((s) => s.id === p.server)) return false
    const others = g.servers.find((s) => s.id === p.server)!.root.filter((u) => u !== p)
    if (t.card.type === 'asset' || t.card.type === 'agenda')
      return !others.some((c) => c.card.type === 'asset' || c.card.type === 'agenda')
    return !t.card.subtypes.includes('region') || !others.some((c) => c.card.subtypes.includes('region'))
  })

const swappable = (g: Game) =>
  g.installed('corp').filter((t) => t.server === g.run?.server && replacements(g, t).length)

export const agendaCards: Record<string, Definition> = {
  architect_deployment_test: {
    score: function* (g, p) {
      const top = g.corp.deck.slice(0, 5)
      g.log('Top of R&D · ' + top.map((t) => t.card.title).join(' / '), 'corp')
      const t = yield* g.pick('corp', 'Install and rez for free', installRez(g, top), true, p)
      if (t) yield* free(g, t)
    },
  },
  project_yagi_uda: {
    smartStop: ({ window }) => window === 'approach-ice' || window === 'approach-server',

    score: function* (g, p) {
      p.counters.agenda = Math.max(0, p.marks.advanced - 3)
    },
    abilities: paid(
      'Swap with a card from HQ',
      function* (g, p) {
        const a = (yield* g.pick('corp', 'Swap out', swappable(g), false, p))!
        const b = (yield* g.pick('corp', 'Swap in', replacements(g, a), false, p))!
        const site = g.servers.find((s) => s.id === a.server)!
        const row = a.card.type === 'ice' ? site.ice : site.root
        const ix = row.indexOf(a)
        for (const h of g.hosted(a)) yield* g.trash(h)
        g.move(a, 'hand')
        g.corp.hand.splice(g.corp.hand.indexOf(b), 1)
        b.zone = 'installed'
        b.server = site.id
        b.installed = g.serial
        b.faceup = !!registry[b.id].faceup
        row.splice(ix, 0, b)
        if (g.run?.ice === a && g.run.phase === 'approach-ice') g.run.ice = b
        g.log('Corp swaps a card in ' + site.label)
        if (yield* g.yes('runner', 'Jack out after the swap?', p)) g.run!.ended = true
      },
      (g) => !!g.run && swappable(g).length > 0,
    ),
  },
  sting: both(function* (g, p) {
    yield* g.damage(
      1 + g[isCorp(g, p) ? 'runner' : 'corp'].scored.filter((t) => t.id === p.id).length,
      'net',
      p,
    )
  }),
  remastered_edition: {
    smartStop: (ctx) => {
      const { game: g, window } = ctx
      if (corpTiming.beforeDraw(ctx)) return corpTiming.earlyAdvance(g)
      if (window === 'approach-ice' && g.run?.ice?.rezzed) return !!registry[g.run.ice.id].advanceable
      return (
        window === 'approach-server' && g.servers.some((s) => s.id === g.run?.server && s.root.length > 0)
      )
    },

    score: count(1),
    abilities: paid('Place 1 advancement counter', advance(1), (g) => !!all(g).length),
  },
  divested_trust: {
    on: {
      steal: function* (g, p, t) {
        if (
          t &&
          isCorp(g, p) &&
          g.runner.scored.includes(t) &&
          (yield* g.yes('corp', 'Forfeit Divested Trust to recover ' + t.card.title + '?', p))
        ) {
          yield* forfeit(g, p)
          g.gain('corp', 5)
          g.move(t, 'hand')
        }
      },
    },
  },
  sds_drone_deployment: {
    canSteal: (g) => programs(g).length > 0,
    stealLabel: ' · trash 1 program',
    beforeSteal: function* (g, p) {
      yield* g.trash((yield* g.pick('runner', 'Trash a program', programs(g), false, p))!)
    },
    score: function* (g, p) {
      const t = yield* g.pick('corp', 'Trash a program', programs(g), false, p)
      if (t) yield* g.trash(t)
    },
  },
  vulnerability_audit: { canScore: (g, p) => p.installed !== g.serial },
  project_vacheron: {
    stolenActive: true,
    addedToScore(g, p, s, origin) {
      if (s === 'runner' && origin !== 'discard') p.counters.agenda = (p.counters.agenda || 0) + 4
    },
    mod: {
      points: (g, p, t) => (t === p && !isCorp(g, p) && p.counters.agenda > 0 ? -(p.card.points || 0) : 0),
    },
    when: { turnStart: (g, p) => g.active === 'runner' && !isCorp(g, p) && p.counters.agenda > 0 },
    on: {
      turnStart: function* (g, p) {
        p.counters.agenda--
      },
    },
  },
  flower_sermon: {
    smartStop: ({ game: g, window }) =>
      g.corp.deck.length >= 2 &&
      (window === 'end-window' ||
        (window === 'approach-server' && (g.run?.server === 'rd' || g.run?.server === 'hq'))),

    score: count(5),
    abilities: paid(
      'Reveal, draw 2 and return 1',
      function* (g, p) {
        if (g.corp.deck.length) g.revealCards('corp', [g.corp.deck[0]])
        yield* g.draw('corp', 2)
        const t = yield* g.pick('corp', 'Put on top of R&D', g.corp.hand, false, p)
        if (t) g.move(t, 'deck')
      },
      once,
    ),
  },
  bellona: { score: gain(5), stealFee: () => 5 },
  transport_monopoly: {
    smartStop: ({ game, window }) =>
      window === 'approach-server' && !game.run?.flags.noSuccess && !game.mod('noSuccess'),

    score: count(2),
    abilities: paid(
      'Prevent successful run',
      function* (g) {
        g.run!.flags.noSuccess = 1
      },
      (g, p) => !!g.run && once(g, p),
    ),
  },
  cyberdex_sandbox: {
    when: { purge: (g, p) => once(g, p) },
    on: {
      purge: function* (g, p) {
        p.marks.used = g.serial
        g.gain('corp', 4)
      },
    },
    score: function* (g, p) {
      if (yield* g.yes('corp', 'Purge virus counters?', p)) {
        for (const t of all(g)) delete t.counters.virus
        yield* g.emit('purge')
      }
    },
  },
  false_lead: {
    smartStop: ({ game: g, window }) => {
      if (g.active !== 'runner' || g.runner.clicks < 2) return false
      if (window === 'start-window' || (window === 'response' && g.runner.clicks === 2)) return true
      // Act before the Runner can spend clicks to break a bioroid.
      return window === 'approach-ice' && !!g.run?.ice?.rezzed && g.subtype(g.run.ice, 'bioroid')
    },

    abilities: (g, p, s) =>
      s === 'corp'
        ? [
            {
              kind: 'ability',
              label: 'Forfeit False Lead',
              exec: function* () {
                yield* forfeit(g, p)
                if (g.runner.clicks >= 2) g.runner.clicks -= 2
              },
            },
          ]
        : [],
  },
  megaprix_qualifier: {
    score: function* (g, p) {
      if ([...g.corp.scored, ...g.runner.scored].some((t) => t !== p && t.id === 'megaprix_qualifier'))
        p.counters.agenda = (p.counters.agenda || 0) + 1
    },
    mod: { points: (g, p, t) => +(t === p && p.counters.agenda > 0) },
  },
}
