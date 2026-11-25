import * as corpTiming from './shared/corpTiming.ts'
import type { Definition, Effect, Piece, Game, Flow } from '../api.ts'

import { registry } from '../api.ts'

const gain = (n: number): Effect =>
  function* (g) {
    g.gain('corp', n)
  }

const count = (n: number): Effect =>
  function* (g, p) {
    p.counters.agenda = n
  }

const all = (g: Game) => [...g.installed('corp'), ...g.rig]

const programs = (g: Game) => g.rig.filter((t) => t.card.type === 'program')

const advance = (n: number, restrict = false): Effect =>
  function* (g, p) {
    const pool = restrict
      ? all(g).filter((t) => t.card.type === 'agenda' || registry[t.id].advanceable)
      : all(g)
    const q = yield* g.pick('corp', 'Place ' + n + ' advancement counters', pool, false, p)
    if (q) {
      q.counters.advancement = (q.counters.advancement || 0) + n
      g.log(
        'Corp places ' + n + ' advancement on ' + (q.rezzed || q.faceup ? q.card.title : 'a facedown card'),
      )
    }
  }

const take: Effect = function* (g, p) {
  const t = yield* g.pick('corp', 'Add a card to HQ', g.corp.discard, false, p)
  if (t) g.move(t, 'hand')
}

const once = (g: Game, p: Piece) => p.marks.used !== g.serial

const isCorp = (g: Game, p: Piece) => g.corp.scored.includes(p)

const paid =
  (
    label: string,
    fn: Effect,
    when: (g: Game, p: Piece) => boolean = () => true,
    click = false,
  ): Definition['abilities'] =>
  (g, p, side, phase) =>
    side === 'corp' &&
    (!click || (phase === 'action' && g.corp.clicks > 0)) &&
    p.counters.agenda > 0 &&
    when(g, p)
      ? [
          {
            kind: 'ability',
            label,
            exec: function* () {
              p.counters.agenda--
              p.marks.used = g.serial
              if (click) g.corp.clicks--
              g.log('Corp spends a counter on ' + p.card.title)
              yield* fn(g, p)
            },
          },
        ]
      : []

const dividends = (n: number, fn: Effect): Definition => ({
  score: function* (g, p) {
    p.counters.agenda = p.marks.excess * n
  },
  when: { turnEnd: (g, p) => g.active === 'corp' && p.counters.agenda > 0 },
  on: {
    turnEnd: function* (g, p) {
      if (yield* g.yes('corp', 'Spend an agenda counter?', p)) {
        p.counters.agenda--
        yield* fn(g, p)
      }
    },
  },
})

const both = (effect: Effect): Definition => ({ score: effect, steal: effect })

function* forfeit(g: Game, p: Piece): Flow {
  g.move(p, 'other')
  g.log('Corp forfeits ' + p.card.title)
  yield* g.emit('forfeit', p)
}

const handAbility =
  (effect: Effect): Definition['handAbilities'] =>
  (g, p, s, phase) =>
    phase === 'action' && s === 'corp' && g.corp.clicks && g.corp.credits > 0
      ? [
          {
            kind: 'expend',
            card: p.uid,
            label: 'Reveal and trash ' + p.card.title + ' · 1 cr',
            exec: function* () {
              g.corp.clicks--
              yield* g.fund(s, 1)
              g.revealCards('corp', [p])
              yield* g.trash(p, true)
              yield* effect(g, p)
            },
          },
        ]
      : []

const installRez = (g: Game, list: Piece[]) => list.filter((t) => g.canInstall(t, Infinity))

function* free(g: Game, t: Piece) {
  yield* g.install(t, undefined, Infinity)
  yield* g.rez(t, Infinity)
  if (t.zone === 'installed' && !t.rezzed) {
    g.log('Cannot rez')
    g.revealCards('corp', [t])
  }
}

function* derez(g: Game, t: Piece) {
  t.rezzed = false
  g.log('Corp derezzes ' + t.card.title)
  yield* g.emit('derez', t)
}

const bruise: Effect = function* (g, p) {
  yield* g.tag(1)
  const bid = (s: 'corp' | 'runner') =>
    g.choose(
      s,
      'Psi game · secret bid',
      Array.from({ length: 1 + Math.min(2, g.money(s)) }, (_, i) => ({ value: i, label: i + ' credits' })),
      p,
    )
  const c = yield* bid('corp'),
    r = yield* bid('runner')
  yield* g.fund('corp', c)
  yield* g.fund('runner', r)
  g.log('Psi game · Corp ' + c + ' / Runner ' + r)
  yield* g.damage(1, c === r ? 'net' : 'core', p)
}

const iceAt = (g: Game, id?: string) => g.servers.find((s) => s.id === id)?.ice || []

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

const gridTargets = (g: Game, p: Piece) =>
  g.servers.filter(
    (s) =>
      s.id !== p.server &&
      g.destinations(p).some((t) => s.id === t.id) &&
      !(p.card.subtypes.includes('region') && s.root.some((t) => t.card.subtypes.includes('region'))),
  )

const grids = (g: Game) =>
  g.installed('corp').filter((t) => t.card.type === 'upgrade' && t.rezzed && gridTargets(g, t).length)
export const extras: Record<string, Definition> = {
  artificial_cryptocrash: {
    score: function* (g) {
      g.gain('runner', -7)
    },
  },

  bellona: { score: gain(5), stealFee: () => 5 },

  blood_in_the_water: { requirement: (g) => g.runner.hand.length },

  regulatory_capture: { requirement: (g) => -Math.min(g.corp.badPub, 4) },

  ontological_dependence: { requirement: (g) => -g.runner.core },

  freedom_of_information: { requirement: (g) => -g.runner.tags },

  post_truth_dividend: {
    score: function* (g, p) {
      if (yield* g.yes('corp', 'Draw a card?', p)) yield* g.draw('corp', 1)
    },
  },

  vulnerability_audit: { canScore: (g, p) => p.installed !== g.serial },

  fujii_asset_retrieval: both(function* (g, p) {
    yield* g.damage(2, 'net', p)
  }),

  sting: both(function* (g, p) {
    yield* g.damage(
      1 + g[isCorp(g, p) ? 'runner' : 'corp'].scored.filter((t) => t.id === p.id).length,
      'net',
      p,
    )
  }),

  midnight_3_arcology: {
    score: function* (g) {
      g.flags.skipDiscard = 1
      yield* g.draw('corp', 3)
    },
  },

  melies_city_luxury_line: {
    canSteal: (g) => g.runner.clicks > 0,
    stealLabel: ' · 1 click',
    beforeSteal: function* (g) {
      g.runner.clicks--
    },
    score: function* (g) {
      g.corp.clicks++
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

  azef_protocol: {
    canScore: (g) => g.installed('corp').length > 1,
    beforeScore: function* (g, p) {
      yield* g.trash(
        (yield* g.pick(
          'corp',
          'Trash another installed card to score',
          g.installed('corp').filter((t) => t !== p),
          false,
          p,
        ))!,
      )
    },
    score: function* (g, p) {
      yield* g.damage(2, 'meat', p)
    },
  },

  salvo_testing: {
    on: {
      score: function* (g, p) {
        if (yield* g.yes('corp', 'Do 1 core damage?', p)) yield* g.damage(1, 'core', p)
      },
    },
  },

  megaprix_qualifier: {
    score: function* (g, p) {
      if ([...g.corp.scored, ...g.runner.scored].some((t) => t !== p && t.id === 'megaprix_qualifier'))
        p.counters.agenda = (p.counters.agenda || 0) + 1
    },
    mod: { points: (g, p, t) => +(t === p && p.counters.agenda > 0) },
  },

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

  oracle_thinktank: {
    stolenActive: true,
    steal: function* (g) {
      yield* g.tag(1)
    },
    abilities: (g, p, s, phase) =>
      s === 'corp' && phase === 'action' && g.corp.clicks > 0 && g.runner.tags > 0 && !isCorp(g, p)
        ? [
            {
              kind: 'ability',
              label: 'Remove a tag to recover Oracle Thinktank',
              exec: function* () {
                g.corp.clicks--
                yield* g.removeTags(1)
                g.move(p, 'deck')
                g.shuffle('corp')
              },
            },
          ]
        : [],
  },

  next_big_thing: {
    stolenActive: true,
    ...both(count(1)),
    abilities: paid(
      'Draw 4 and shuffle cards into R&D',
      function* (g, p) {
        yield* g.draw('corp', 4)
        for (;;) {
          const t = yield* g.pick('corp', 'Shuffle into R&D', g.corp.hand, true, p)
          if (!t) break
          g.move(t, 'deck')
        }
        g.shuffle('corp')
      },
      () => true,
      true,
    ),
  },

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

  slash_and_burn_agriculture: { handAbilities: handAbility(advance(2, true)) },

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

  architect_deployment_test: {
    score: function* (g, p) {
      const top = g.corp.deck.slice(0, 5)
      g.log('Top of R&D · ' + top.map((t) => t.card.title).join(' / '), 'corp')
      const t = yield* g.pick('corp', 'Install and rez for free', installRez(g, top), true, p)
      if (t) yield* free(g, t)
    },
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

  elivagar_bifurcation: {
    score: function* (g, p) {
      const t = yield* g.pick(
        'corp',
        'Derez a card',
        g.installed('corp').filter((t) => t.rezzed),
        true,
        p,
      )
      if (t) yield* derez(g, t)
    },
  },

  greenmail: { score: gain(2), on: { forfeit: gain(4) }, when: { forfeit: (g, p, t) => p === t } },

  hybrid_release: {
    score: function* (g, p) {
      const t = yield* g.pick(
        'corp',
        'Install from Archives',
        g.corp.discard.filter((q) => !q.faceup && g.canInstall(q)),
        true,
        p,
        { installDiscount: 0 },
      )
      if (t) yield* g.install(t)
    },
  },

  kimberlite_field: {
    score: function* (g, p) {
      const q = yield* g.pick(
        'corp',
        'Trash a rezzed card',
        g.installed('corp').filter((t) => t.rezzed),
        true,
        p,
      )
      if (!q) return
      yield* g.trash(q)
      const t = yield* g.pick(
        'corp',
        'Trash a Runner card',
        g.rig.filter((t) => (t.card.cost ?? Infinity) <= (q.card.cost ?? 0)),
        false,
        p,
      )
      if (t) yield* g.trash(t)
    },
  },

  kingmaking: {
    score: function* (g, p) {
      yield* g.draw('corp', yield* g.choose('corp', 'How many cards?', ['0', '1', '2', '3'], p))
      const t = yield* g.pick(
        'corp',
        'Add an agenda to your score area',
        g.corp.hand.filter((t) => t.card.type === 'agenda' && (t.card.points ?? 0) <= 1),
        true,
        p,
      )
      if (t) g.move(t, 'scored')
    },
  },

  regenesis: {
    score: function* (g, p) {
      if (g.flags.addedArchives) return
      const t = yield* g.pick(
        'corp',
        'Add an agenda to your score area',
        g.corp.discard.filter((t) => t.card.type === 'agenda' && !t.faceup),
        true,
        p,
      )
      if (t) g.move(t, 'scored')
    },
  },

  see_how_they_run: { score: bruise },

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

  let_them_dream: {
    stolenActive: true,
    mod: { points: (g, p, t) => (p === t && !isCorp(g, p) ? -1 : 0) },
    score: function* (g, p) {
      const n = yield* g.choose(
        'corp',
        'Search for an agenda',
        [
          { value: 'hq', label: 'HQ' },
          { value: 'rd', label: 'R&D' },
          { value: 'archives', label: 'Archives' },
          { value: 'decline', label: 'Decline' },
        ],
        p,
      )
      if (n === 3) return
      const t = yield* g.pick(
        'corp',
        'Reveal an agenda',
        [g.corp.hand, g.corp.deck, g.corp.discard][n].filter((t) => t.card.type === 'agenda'),
        true,
        p,
      )
      if (n === 1) g.shuffle('corp')
      if (t) {
        g.revealCards('corp', [t])
        if (
          yield* g.choose(
            'corp',
            'Where?',
            [
              { value: 'hq', label: 'HQ' },
              { value: 'bottom', label: 'Bottom of R&D' },
            ],
            t,
          )
        ) {
          g.move(t, 'deck')
          g.corp.deck.push(g.corp.deck.shift()!)
        } else g.move(t, 'hand')
      }
    },
  },

  project_ingatan: dividends(1, function* (g, p) {
    const t = yield* g.pick(
      'corp',
      'Install from Archives',
      g.corp.discard.filter((t) => g.canInstall(t, Infinity)),
      false,
      p,
      { installDiscount: Infinity },
    )
    if (t) yield* g.install(t, undefined, Infinity)
  }),

  embedded_reporting: dividends(2, function* (g, p) {
    const t = yield* g.pick(
      'corp',
      'Reveal an operation',
      g.corp.deck.filter((t) => t.card.type === 'operation'),
      true,
      p,
    )
    g.shuffle('corp')
    if (t) {
      g.revealCards('corp', [t])
      g.move(t, 'deck')
    }
  }),

  off_the_books: dividends(1, function* (g, p) {
    const t = yield* g.pick('corp', 'Search R&D', g.corp.deck, true, p)
    g.shuffle('corp')
    if (t) {
      g.revealCards('corp', [t])
      if (g.canInstall(t, Infinity) && (yield* g.yes('corp', 'Install for free?', t)))
        yield* g.install(t, undefined, Infinity)
      else g.move(t, 'hand')
    }
  }),

  sericulture_expansion: dividends(1, function* (g, p) {
    const t = yield* g.pick('corp', 'Place 2 advancement counters', all(g), false, p)
    if (t) {
      t.counters.advancement = (t.counters.advancement || 0) + 2
      t.marks.noScore = g.serial
    }
  }),

  stoke_the_embers: {
    score: function* (g, p) {
      g.gain('corp', 3)
      yield* advance(1)(g, p)
    },
    install: function* (g, p) {
      if (p.marks.notHQ && (yield* g.yes('corp', 'Reveal Stoke the Embers?', p))) {
        g.revealCards('corp', [p])
        g.gain('corp', 2)
        yield* advance(1)(g, p)
      }
    },
  },

  the_basalt_spire: {
    smartStop: (ctx) => ctx.window === 'end-window' || corpTiming.approachingCentral(ctx),

    score: count(2),
    steal: function* (g, p) {
      if (g.corp.discard.length && (yield* g.yes('corp', 'Recover a card?', p))) yield* take(g, p)
    },
    abilities: paid(
      'Trash top of R&D and recover a card',
      function* (g, p) {
        yield* g.trash(g.corp.deck[0])
        yield* take(g, p)
      },
      (g, p) => once(g, p) && g.corp.deck.length > 0,
    ),
  },

  witch_hunt: {
    ...both(function* (g, p) {
      p.marks.scored = g.serial
      yield* g.badPublicity(1)
    }),
    when: { actionEnd: (g, p) => p.marks.scored === g.serial },
    on: {
      actionEnd: function* (g) {
        yield* g.removeTags(g.runner.tags)
        yield* g.tag(3)
      },
    },
  },

  aggressive_trendsetting: {
    oncePerTrash: true,
    when: {
      trash: (g, p, t) =>
        g.active === 'runner' && once(g, p) && !!(t?.marks.fromInstalled && t.marks.runnerTrash),
    },
    on: {
      trash: function* (g, p) {
        p.marks.used = g.serial
        if (g.runner.clicks && (yield* g.yes('runner', 'Spend a click to deny the Corp an extra click?', p)))
          g.runner.clicks--
        else g.flags.nextClicks = (g.flags.nextClicks || 0) + 1
      },
    },
  },

  eminent_domain: {
    handAbilities: handAbility(function* (g, p) {
      const t = yield* g.pick(
        'corp',
        'Install and rez with 5 credits off',
        installRez(g, g.corp.hand),
        false,
        p,
      )
      if (t) yield* g.installAndRez(t, 5)
    }),
    score: function* (g, p) {
      if (yield* g.yes('corp', 'Search R&D to install and rez a card?', p)) {
        const t = yield* g.pick('corp', 'Install and rez for free', installRez(g, g.corp.deck), true, p)
        g.shuffle('corp')
        if (t) yield* free(g, t)
      }
    },
  },

  lightning_laboratory: {
    score: count(1),
    when: { runStart: (g, p) => p.counters.agenda > 0, turnEnd: (g, p) => p.marks.used === g.serial },
    on: {
      runStart: function* (g, p) {
        const server = g.run!.server
        if (!(yield* g.yes('corp', 'Spend a counter to rez up to 2 ice?', p))) return
        p.counters.agenda--
        p.marks.used = g.serial
        p.marks['ice:' + server] = g.serial
        const picked: Piece[] = []
        for (let i = 0; i < 2; i++) {
          const t = yield* g.pick(
            'corp',
            'Rez for free',
            iceAt(g, server).filter((t) => !t.rezzed && !picked.includes(t)),
            true,
            p,
          )
          if (!t) break
          picked.push(t)
        }
        yield* g.rezFreeGroup(picked)
      },
      turnEnd: function* (g, p) {
        const site = g.servers.find((s) => p.marks['ice:' + s.id] === g.serial)
        for (let i = 0; site && i < 2; i++) {
          const t = yield* g.pick(
            'corp',
            'Derez ice',
            site.ice.filter((t) => t.rezzed),
            false,
            p,
          )
          if (t) yield* derez(g, t)
        }
      },
    },
  },

  lotus_haze: {
    smartStop: corpTiming.beforeIceOrAccess,

    score: count(3),
    abilities: paid(
      'Move a rezzed upgrade',
      function* (g, p) {
        const t = yield* g.pick('corp', 'Move a rezzed upgrade', grids(g), false, p)
        if (!t) return
        const old = g.servers.find((s) => s.id === t.server)!,
          list = gridTargets(g, t)
        const to =
          list[
            yield* g.choose(
              'corp',
              'Move to which root?',
              list.map((s) => ({ value: s.id, label: s.label })),
              t,
            )
          ]
        old.root.splice(old.root.indexOf(t), 1)
        to.root.push(t)
        t.server = to.id
        g.log(t.card.title + ' moves to ' + to.label)
      },
      (g) => grids(g).length > 0,
    ),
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

  proprionegation: {
    smartStop: ({ game, window }) =>
      (window === 'initiation' && game.run?.server !== 'archives') ||
      window === 'approach-server' ||
      (window === 'encounter-ice' && !!game.run?.flags.forcedDepth),

    score: count(1),
    abilities: paid(
      'Move the run to Archives',
      function* (g) {
        const r = g.run!
        r.flags[r.flags.forcedDepth ? 'redirectAfterEncounter' : 'redirected'] = 1
        r.server = 'archives'
        r.position = iceAt(g, 'archives').length
        g.log('Run redirected to Archives')
      },
      (g) =>
        !!g.run &&
        !g.run.flags.offRun &&
        !g.run.flags.reachedServer &&
        !(
          g.run.server === 'archives' &&
          g.run.phase === 'approach-ice' &&
          g.run.position === iceAt(g, 'archives').length
        ),
    ),
  },

  sacrifice_zone_expansion: {
    faceup: true,
    when: {
      advance: (g, p, t) => t === p && p.marks.first !== g.serial,
      success: (g, p) =>
        p.zone === 'installed' && g.run?.server !== p.server && once(g, p) && p.counters.advancement > 0,
    },
    on: {
      advance: function* (g, p) {
        p.marks.first = g.serial
        g.gain('corp', 3)
      },
      success: function* (g, p) {
        if (yield* g.yes('corp', 'Remove an advancement to do 1 meat damage?', p)) {
          p.marks.used = g.serial
          p.counters.advancement--
          yield* g.damage(1, 'meat', p)
        }
      },
    },
  },

  sisyphus_protocol: {
    when: {
      passIce: (g, p, t) =>
        !!t &&
        (t.rezzed || !!g.run?.flags['bypassedRezzed:' + t.uid]) &&
        (g.subtype(t, 'code gate') || g.subtype(t, 'sentry')) &&
        once(g, p),
    },
    on: {
      passIce: function* (g, p, t) {
        p.marks.used = g.serial
        const opts = [
          { value: 'decline', label: 'Decline' },
          ...(g.money('corp') ? [{ value: 'pay', label: 'Pay 1 credit' }] : []),
          ...(g.corp.hand.length ? [{ value: 'trash', label: 'Trash from HQ' }] : []),
        ]
        const choice = opts[yield* g.choose('corp', 'Encounter ' + t!.card.title + ' again?', opts, p)]
        if (choice.value === 'decline') return
        if (choice.value === 'trash') yield* g.trash((yield* g.pick('corp', choice.label, g.corp.hand))!)
        else yield* g.fund('corp', 1)
        if (t?.rezzed) yield* g.encounterIce(t)
      },
    },
  },

  stegodon_mk_iv: {
    mod: {
      strength: (g, p, t) => (g.run?.flags.derezzedIce && t?.card.subtypes.includes('icebreaker') ? -2 : 0),
    },
    when: { runStart: (g, p) => once(g, p) },
    on: {
      runStart: function* (g, p) {
        const ice = g
          .installed('corp')
          .filter((t) => t.rezzed && t.server !== g.run!.server && t.card.type === 'ice')
        const q = yield* g.pick('corp', 'Derez to gain 1 credit', ice, true, p)
        if (q) {
          p.marks.used = g.serial
          yield* derez(g, q)
          g.gain('corp', 1)
        }
      },
    },
  },
}
