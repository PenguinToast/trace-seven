import * as runnerTiming from './shared/runnerTiming.ts'
import * as corpTiming from './shared/corpTiming.ts'
import { abilityMode } from '../api.ts'

import type { Definition, Effect, Game, Piece, Flow, Option } from '../api.ts'

import { charge, link, mark, sabotage } from './events.ts'

import { registry, duringRun, choosePrints } from '../api.ts'

import { cards } from '../../catalog.ts'

const R = 'runner',
  C = 'corp'

const central = (server: string) => ['hq', 'rd', 'archives'].includes(server)

const remote = (server: string) => !central(server)

const main = (server: string) => server === 'hq' || server === 'rd'

const server = (g: Game, p: Piece) => g.servers.find((s) => s.id === p.server)

const threat = (g: Game) => Math.max(g.corp.points, g.runner.points)

const advanceable = (t: Piece) => t.card.type === 'agenda' || registry[t.id].advanceable

const own = (g: Game, p: Piece) => g.active === p.owner

const once = (g: Game, p: Piece) => p.marks.used !== g.serial

const used = (g: Game, p: Piece) => {
  p.marks.used = g.serial
}

const attacks = (g: Game, p: Piece) => duringRun(g) && g.run!.server === p.server

const power = (p: Piece) => p.counters.power || 0

const credit = (p: Piece) => p.counters.credit || 0

const increase = (p: Piece, key = 'power', n = 1) => {
  p.counters[key] = (p.counters[key] || 0) + n
}

const ice = (p: Piece) => p.card.type === 'ice'

const equipment = (p: Piece) => ['program', 'hardware'].includes(p.card.type)

const earned: Effect = function* (g, p) {
  increase(p)
}

const loaded = (n: number, key = 'credit'): Effect =>
  function* (g, p) {
    p.counters[key] = n
  }

const trash: Effect = function* (g, p) {
  yield* g.trash(p)
}

const single = (g: Game, p: Piece, label: string, fx: Effect, clicks = 0): Option[] => [
  {
    kind: 'ability',
    label,
    card: p.uid,
    id: p.id,
    ...(clicks && p.owner === R ? { dynamic: 'resource-action' } : {}),
    exec: function* () {
      g[p.owner].clicks -= clicks
      yield* fx(g, p)
    },
  },
]

type Filter = (g: Game, p: Piece) => boolean

function ability(label: string, fx: Effect, clicks = 0, when?: Filter): NonNullable<Definition['abilities']> {
  return (g, p, side, phase) =>
    p.zone === 'installed' &&
    side === p.owner &&
    (!clicks || (phase === 'action' && g[side].clicks >= clicks)) &&
    (!when || when(g, p))
      ? single(g, p, label, fx, clicks)
      : []
}

type Abilities = NonNullable<Definition['abilities']>

const both =
  (a: Abilities, b: Abilities): Abilities =>
  (...args) => [...a(...args), ...b(...args)]

const onStart = (fx: Effect): Definition => ({ when: { turnStart: own }, on: { turnStart: fx } })

const addPowerOnce: Effect = function* (g, p) {
  if (once(g, p)) {
    used(g, p)
    increase(p)
  }
}

const fromHere = (_g: Game, p: Piece, t?: Piece) => !!t?.marks['from:' + p.server]

const startCredit: Effect = function* (g, p) {
  increase(p, 'credit')
}

const gainNine: Effect = function* (g, p) {
  yield* g.trash(p)
  g.gain(R, 9)
}

function* moveGrid(g: Game, p: Piece, id?: string): Flow {
  const old = server(g, p)
  if (!old || !old.root.includes(p)) return
  const options = g.servers.filter((s) => s !== old)
  const next = id
    ? options.find((t) => t.id === id)
    : options[
        yield* g.choose(
          C,
          'Move ' + p.card.title + '?',
          [...options.map((s) => ({ value: s.id, label: s.label })), { value: 'decline', label: 'Decline' }],
          p,
        )
      ]
  if (next) {
    old.root.splice(old.root.indexOf(p), 1)
    next.root.push(p)
    p.server = next.id
    g.log(p.card.title + ' moves to ' + next.label)
    yield* g.emit('moveGrid', p)
  }
}

const move: Effect = function* (g, p) {
  yield* moveGrid(g, p)
}

function* psi(g: Game): Flow<boolean> {
  const bids = ['0', '1', '2']
  const c = yield* g.choose(C, 'Secret Psi bid', bids.slice(0, g.money(C) + 1))
  const r = yield* g.choose(R, 'Secret Psi bid', bids.slice(0, g.money(R) + 1))
  yield* g.fund(C, c)
  yield* g.fund(R, r)
  g.log('Psi bids · Corp ' + c + ' / Runner ' + r)
  return c !== r
}

const loadSide: Effect = function* (g, p) {
  increase(p, 'credit')
  if (credit(p) >= 6) {
    g.gain(R, credit(p))
    yield* g.trash(p)
    yield* g.draw(R, 1)
  }
}

const compatible = (g: Game, p: Piece, t: Piece) =>
  t.card.type === 'resource' && t.card.unique && ['companion', 'connection'].some((x) => g.subtype(t, x))
    ? 1
    : 0

const companion = (allowed: Definition['creditFor'], excess: Effect): Definition => ({
  creditFor: allowed,
  when: { turnStart: own, turnEnd: (g, p) => own(g, p) && credit(p) >= 3 },
  on: { turnStart: startCredit, steal: startCredit, turnEnd: excess },
})

const paidTurn = (n: number): Effect =>
  function* (g, p) {
    if (g.money(R) >= n && (yield* g.yes(R, 'Pay ' + n + ' credit to keep ' + p.card.title + '?', p)))
      yield* g.fund(R, n)
    else yield* g.trash(p)
  }

const everyVirus = (fx: Effect): Definition => ({
  when: { install: (g, p, t) => !!t && t.card.type === 'program' && g.subtype(t, 'virus') && once(g, p) },
  on: {
    install: function* (g, p) {
      used(g, p)
      yield* fx(g, p)
    },
  },
})

const chooseSite: Effect = function* (g, p) {
  const options = g.servers.filter((s) => remote(s.id))
  if (options.length) {
    const s =
      options[
        yield* g.choose(
          R,
          'Run a remote',
          options.map((s) => ({ value: s.id, label: s.label })),
          p,
        )
      ]
    yield* g.makeRun(s.id, p)
  }
}

const thereIsRemote = (g: Game) => g.servers.some((s) => remote(s.id))

const marked: Effect = function* (g) {
  mark(g)
}

const breachMain = (g: Game) => !!(g.run?.flags['breaching:hq'] || g.run?.flags['breaching:rd'])

const purge: Effect = function* (g) {
  for (const q of [...g.rig, ...g.installed(C)]) delete q.counters.virus
  yield* g.emit('purge')
}

const runTax = (_g: Game, p: Piece, id: string) => (p.server === id ? power(p) : 0)

const nihilist = everyVirus(function* (g, p) {
  increase(p, 'virus', 2)
})

const installTarget = (g: Game, p: Piece, t?: Piece) => !!t && t.owner === R && equipment(t)

const hitTurn = (g: Game, p: Piece, t?: Piece) =>
  !!t &&
  t.owner === C &&
  !!t.marks.fromInstalled &&
  t.server === p.server &&
  !g.flags.installTrash &&
  !t.marks.byGame

const payout: Effect = function* (g) {
  g.gain(C, 2)
}

const alternateRAndD = (bonus: (g: Game) => number): Effect =>
  function* (g) {
    g.run!.flags.noBreach = 1
    g.run!.extra += bonus(g)
    yield* g.breach('rd')
  }

const ownRun = (g: Game, p: Piece) => g.run?.source === p

const movedCard: Effect = function* (g, p) {
  const q = yield* g.pick(
    C,
    'Place a first advancement counter?',
    server(g, p)?.ice.filter((t) => !t.counters.advancement) || [],
    true,
    p,
  )
  if (q) increase(q, 'advancement')
}

const origin = (p: Piece) =>
  p.zone === 'installed'
    ? p.server
    : p.zone === 'deck' || p.marks.setAsideRD
    ? 'rd'
    : p.zone === 'hand'
    ? 'hq'
    : p.zone === 'discard'
    ? 'archives'
    : undefined

const installRez: Effect = function* (g, p) {
  if (!(yield* g.yes(C, 'Search R&D for ice to install and rez?', p))) return
  const q = yield* g.pick(C, 'Choose ice', g.corp.deck.filter(ice), true)
  if (q) g.move(q, 'other')
  g.shuffle(C)
  if (!q) return
  yield* g.installAndRez(q, 3)
}
export const resources: Record<string, Definition> = {
  cacophony: {
    oncePerTrash: true,
    when: {
      steal: once,
      trash: (g, p, t) => !!t?.marks.runnerTrash && once(g, p),
      actionEnd: (g, p) => own(g, p) && power(p) >= 2,
    },
    on: {
      steal: addPowerOnce,
      trash: addPowerOnce,
      actionEnd: function* (g, p) {
        if (yield* g.yes(R, 'Spend 2 power counters to sabotage 3?', p)) {
          increase(p, 'power', -2)
          yield* sabotage(g, 3)
        }
      },
    },
  },

  rent_rioters: { abilities: ability('Spend 3 clicks and trash to gain 9 credits', gainNine, 3) },

  fransofia_ward: {
    mod: { rezCost: (_g, _p, t) => (t && ice(t) ? 1 : 0) },
    when: { encounter: (g) => g.corp.credits >= 15 },
    on: {
      encounter: function* (g, p) {
        if (yield* g.yes(R, 'Trash Fransofia Ward to bypass this ice?', p)) {
          yield* g.trash(p)
          g.run!.flags.bypass = 1
        }
      },
    },
  },

  open_market: {
    install: loaded(6),
    empty: trash,
    creditFor: (g, p, k, t) =>
      k === 'install' && t?.card.type === 'resource' && (g.subtype(t, 'job') || g.subtype(t, 'connection')),
    ...onStart(function* (g, p) {
      increase(p, 'credit', -1)
      g.gain(R, 1)
      if (!credit(p)) yield* g.trash(p)
    }),
  },

  knickknack_obrian: {
    when: { runStart: (g) => g.flags.runs === 1 },
    on: {
      runStart: function* (g, p) {
        const q = yield* g.pick(
          R,
          'Trash a card for its printed cost and draw 1?',
          g.rig.filter((t) => t !== p),
          true,
          p,
        )
        if (q) {
          yield* g.trash(q)
          g.gain(R, q.card.cost || 0)
          yield* g.draw(R, 1)
        }
      },
    },
  },

  side_hustle: { install: loadSide, on: { runStart: loadSide } },

  mercia_b4ll4rd: {
    when: { actionEnd: own },
    on: {
      actionEnd: function* (g, p) {
        const q = yield* g.pick(
          C,
          'Install ice with a 1-credit discount and move Mercia?',
          g.corp.hand.filter(ice),
          true,
          p,
          { installDiscount: 1 },
        )
        if (q) {
          yield* g.install(q, undefined, 1)
          if (q.zone === 'installed') yield* moveGrid(g, p, q.server)
        }
      },
    },
  },

  mitra_aman: {
    when: { approachIce: attacks },
    on: {
      approachIce: function* (g, p, old) {
        if (!old || !(yield* g.yes(C, 'Trash Mitra Aman for 3 credits and a possible swap?', p))) return
        yield* g.trash(p)
        g.gain(C, 3)
        const q = yield* g.pick(
          C,
          'Swap an ice with ' + old.card.title + '?',
          [...g.corp.hand, ...g.corp.discard].filter(ice),
          true,
        )
        if (!q) return
        const dest = server(g, old)!
        const pos = dest.ice.indexOf(old),
          zone = q.zone === 'hand' ? 'hand' : 'discard'
        for (const t of g.hosted(old)) yield* g.trash(t)
        g.move(old, zone)
        g.move(q, 'hand')
        g.corp.hand.splice(g.corp.hand.indexOf(q), 1)
        q.server = dest.id
        q.zone = 'installed'
        q.installed = g.serial
        dest.ice.splice(pos, 0, q)
        g.run!.ice = q
        g.log('Corp swaps the approached ice')
      },
    },
  },

  mahkota_langit_grid: {
    recurring: 2,
    creditFor: (_g, p, k, t) =>
      k === 'rez' && !!t && t.server === p.server && (ice(t) || t.card.type === 'asset'),
    mod: {
      trashCost: (_g, p, t) =>
        t?.zone === 'installed' && t.server === p.server && t.card.type === 'asset' ? 2 : 0,
    },
  },

  hackerspace: {
    hostDiscount: compatible,
    mod: {
      handSize: (g, p) =>
        ['companion', 'connection'].every((x) => g.hosted(p).some((t) => g.subtype(t, x))) ? 2 : 0,
    },
  },

  nurse_hanh: {
    when: { archivesFlipped: (g) => g.flags.archivesFlipped >= 2 },
    on: {
      archivesFlipped: function* (g) {
        yield* g.draw(R, 2)
      },
    },
  },

  stick_and_poke: {
    when: { encounter: (g) => g.flags.encounters === 1 },
    on: {
      encounter: function* (g) {
        g.run!.subs.unshift({
          label: 'Do 1 net damage. The Runner draws 1 card.',
          broken: false,
          fired: false,
          effect: function* (g, p) {
            yield* g.damage(1, 'net', p)
            yield* g.draw(R, 1)
          },
        })
      },
    },
  },

  underdome_irregulars: {
    when: { actionEnd: own },
    on: {
      actionEnd: function* (g, p) {
        if (!g.flags.iceRezzed) {
          yield* g.trash(p)
          return
        }
        if (
          yield* g.choose(
            R,
            p.card.title,
            [
              { value: 'draw', label: 'Draw 2 cards' },
              { value: 'remove-tag', label: 'Remove 1 tag' },
            ],
            p,
          )
        )
          yield* g.removeTags(1)
        else yield* g.draw(R, 2)
      },
    },
  },

  word_on_the_street: {
    when: {
      beforeScore: (g, p, t) => p.zone === 'installed' && t?.installed === g.serial,
      score: (g, p, t) => p.zone === 'installed' && t?.installed !== g.serial,
    },
    on: {
      beforeScore: function* (g, p) {
        g.move(p, 'scored', C)
        p.marks.noForfeit = 1
      },
      score: function* (g, p) {
        yield* g.trash(p)
        g.gain(R, 4)
        yield* g.draw(R, 1)
      },
    },
    mod: { points: (_g, p, t) => (p === t ? -1 : 0) },
  },

  perfect_recall: {
    smartStop: ({ window }) => window === 'approach-server',

    rez: earned,
    when: { score: fromHere, steal: fromHere },
    on: { score: earned, steal: earned },
    abilities: ability(
      'Spend 1 power to protect copies of a revealed HQ card',
      function* (g, p) {
        const q = yield* g.pick(C, 'Choose a card to protect', g.corp.hand)
        if (q) {
          increase(p, 'power', -1)
          g.revealCards(C, [q])
          g.run!.flags['block:' + q.id] = 1
        }
      },
      0,
      (g, p) => !!g.run && power(p) > 0 && g.corp.hand.length > 0,
    ),
  },

  the_red_room: {
    smartStop: corpTiming.endRunWindow,

    location: central,
    on: { score: addPowerOnce, steal: addPowerOnce },
    abilities: ability(
      'Spend 1 power to end this run',
      function* (g, p) {
        increase(p, 'power', -1)
        g.endRun()
      },
      0,
      (g, p) => !!g.run && !attacks(g, p) && power(p) > 0,
    ),
  },

  hype_machine: {
    smartStop: corpTiming.advanceRoot,

    cost: (g) => (g.flags.score || g.flags.steal ? -6 : 0),
    abilities: ability(
      'Trash to add 1 advancement counter',
      function* (g, p) {
        const q = yield* g.pick(
          C,
          'Place 1 advancement counter',
          server(g, p)?.root.filter(advanceable) || [],
        )
        if (q) {
          yield* g.trash(p)
          increase(q, 'advancement')
        }
      },
      0,
      (g, p) => !!server(g, p)?.root.some(advanceable),
    ),
  },

  flagship: {
    location: main,
    mod: {
      noSuccess: (g, p) => Number(attacks(g, p)),
      oneOtherAccess: (g, p) => Number(attacks(g, p) && !g.run!.flags.offRun),
    },
  },

  shackleton_grid: {
    when: { spendOutside: (g, p) => attacks(g, p) && once(g, p) },
    on: {
      spendOutside: function* (g, p) {
        if (yield* g.yes(C, 'Do 4 meat damage?', p)) {
          used(g, p)
          yield* g.damage(4, 'meat', p)
        }
      },
    },
  },

  climactic_showdown: {
    ...onStart(function* (g, p) {
      g.move(p, 'other')
      const servers = g.servers.filter((s) => s.ice.length)
      if (!servers.length) return
      const s =
        servers[
          yield* g.choose(
            R,
            'Challenge a server',
            servers.map((t) => ({ value: t.id, label: t.label })),
          )
        ]
      const q = yield* g.pick(C, 'Trash ice to deny two extra central accesses?', s.ice, true, p)
      if (q) {
        yield* g.trash(q)
        return
      }
      g.flags.nextMainAccess = (g.flags.nextMainAccess || 0) + 2
    }),
  },

  fencer_fueno: companion((g) => duringRun(g) && !!g.run?.successful, paidTurn(1)),

  trickster_taka: companion(
    (g, p, k, t) => duringRun(g) && (k === 'ability' || k === 'stealth') && t?.card.type === 'program',
    function* (g, p) {
      if (yield* g.yes(R, 'Take a tag to keep Trickster Taka?', p)) yield* g.tag(1)
      else yield* g.trash(p)
    },
  ),

  paladin_poemu: companion(
    (g, p, k, t) => !!t && k === 'install' && !g.subtype(t, 'connection'),
    function* (g, p) {
      const q = yield* g.pick(R, 'Trash one installed card', g.rig, false, p)
      if (q) yield* g.trash(q)
    },
  ),

  mystic_maemi: companion(
    (g, p, k, t) => k === 'play' && t?.card.type === 'event',
    function* (g, p) {
      if (g.runner.hand.length && (yield* g.yes(R, 'Trash a random grip card to keep Mystic Maemi?', p)))
        yield* g.trash(g.runner.hand[g.random(g.runner.hand.length)])
      else yield* g.trash(p)
    },
  ),

  the_nihilist: {
    when: { ...nihilist.when, turnStart: own },
    on: {
      ...nihilist.on,
      turnStart: function* (g, p) {
        if (
          g.rig.reduce((sum, t) => sum + (t.counters.virus || 0), 0) < 2 ||
          !(yield* g.yes(R, 'Spend 2 virus counters?', p))
        )
          return
        for (let i = 0; i < 2; i++) {
          const q = yield* g.pick(
            R,
            'Spend a virus counter',
            g.rig.filter((t) => t.counters.virus > 0),
          )
          if (q) increase(q, 'virus', -1)
        }
        if (
          g.corp.deck.length &&
          (yield* g.yes(C, 'Trash the top card of R&D to stop the Runner drawing 2?', p))
        )
          yield* g.trash(g.corp.deck[0])
        else yield* g.draw(R, 2)
      },
    },
  },

  baklan_bochkin: {
    smartStop: runnerTiming.canAffectIce,

    when: { encounter: (g) => g.run!.flags.encounters === 1 },
    on: { encounter: earned },
    abilities: ability(
      'Trash for a tag and derez if strong enough',
      function* (g, p) {
        const t = g.run!.ice!
        const total = power(p)
        const x =
          total -
          (yield* g.choose(
            R,
            'Spend how many power counters?',
            Array.from({ length: total + 1 }, (_, i) => String(total - i)),
            p,
          ))
        yield* g.trash(p)
        if (g.strength(t) <= x) {
          t.rezzed = false
          yield* g.emit('derez', t)
        }
        yield* g.tag(1)
      },
      0,
      (g, p) => g.run?.phase === 'encounter-ice' && !!g.run.ice,
    ),
  },

  the_class_act: {
    when: {
      turnEnd: (g, p) => p.installed === g.serial,
      beforeDraw: (g, p, t) => t?.owner === R && g.flags['draw:runner'] === 1,
    },
    on: {
      turnEnd: function* (g) {
        yield* g.draw(R, 4)
      },
      beforeDraw: function* (g, p) {
        used(g, p)
        const options = g.runner.deck.slice(0, g.flags.drawing + 1)
        if (options.length) g.log('Top of stack · ' + options.map((q) => q.card.title).join(', '), R)
        const q = yield* g.pick(R, 'Put one card on the bottom of the stack', options, false, p)
        if (q) {
          g.move(q, 'deck')
          g.runner.deck.push(g.runner.deck.shift()!)
        }
      },
    },
  },

  the_artist: {
    abilities: both(
      abilityMode(
        'gain',
        ability(
          'Spend 1 click to gain 2 credits',
          function* (g, p) {
            used(g, p)
            g.gain(R, 2)
          },
          1,
          once,
        ),
      ),
      abilityMode(
        'install',
        ability(
          'Spend 1 click to install equipment at a discount',
          function* (g, p) {
            p.marks.equipped = g.serial
            const q = yield* g.pick(
              R,
              'Install from grip',
              g.runner.hand.filter((t) => equipment(t) && g.canInstall(t, 1)),
              false,
              p,
              { installDiscount: 1 },
            )
            if (q) yield* g.install(q, undefined, 1)
          },
          1,
          (g, p) =>
            p.marks.equipped !== g.serial && g.runner.hand.some((t) => equipment(t) && g.canInstall(t, 1)),
        ),
      ),
    ),
  },

  whistleblower: {
    on: {
      success: function* (g, p) {
        if (!(yield* g.yes(R, 'Trash to name an agenda?', p))) return
        const list = Object.values(cards).filter((q) => q.type === 'agenda')
        const q = list[yield* choosePrints(R, 'Steal which agenda for free?', list, p)]
        yield* g.trash(p)
        g.run!.flags['whistle:' + q.id] = 1
        g.log('Runner names ' + q.title)
      },
    },
  },

  cold_site_server: {
    runCost: runTax,
    runClicks: runTax,
    ...onStart(loaded(0, 'power')),
    abilities: ability('Spend 1 click to add a power counter', earned, 1),
  },

  letheia_nisei: {
    when: { approachServer: (g, p) => attacks(g, p) && g.run!.flags['approach:' + p.server] === 1 },
    on: {
      approachServer: function* (g, p) {
        if (!(yield* psi(g)) || !(yield* g.yes(C, 'Trash to move the Runner outside this server?', p))) return
        const n = server(g, p)!.ice.length
        yield* g.trash(p)
        if (yield* g.yes(R, 'Jack out?')) g.run!.ended = true
        else g.run!.position = n
      },
    },
  },

  increased_drop_rates: {
    access: function* (g, p) {
      if (yield* g.yes(R, 'Take 1 tag to keep the Corp from removing 1 bad publicity?', p))
        yield* g.tag(1, true)
      else yield* g.badPublicity(-1)
    },
  },

  reduced_service: {
    runCost: (g, p, id) => 2 * runTax(g, p, id),
    rez: function* (g, p) {
      const n = yield* g.choose(
        C,
        'Pay for power counters',
        ['0', '1', '2', '3', '4'].slice(0, g.money(C) + 1),
        p,
      )
      yield* g.fund(C, n)
      increase(p, 'power', n)
    },
    when: { success: (g, p) => central(g.run!.server) && power(p) > 0 },
    on: {
      success: function* (g, p) {
        increase(p, 'power', -1)
      },
    },
  },

  penumbral_toolkit: {
    cost: (g) => (g.flags['success:hq'] ? -2 : 0),
    install: loaded(4),
    empty: trash,
    creditFor: duringRun,
  },

  the_back: {
    when: { usedHardware: (g, p) => duringRun(g) && once(g, p) },
    on: { usedHardware: addPowerOnce },
    abilities: ability(
      'Spend 1 click and remove to recover cards',
      function* (g, p) {
        const n = 2 * power(p)
        g.move(p, 'other')
        for (let i = 0; i < n; i++) {
          const q = yield* g.pick(
            R,
            'Shuffle back a card with a trash ability?',
            g.runner.discard.filter((t) => t.card.text.includes('[trash]')),
            true,
          )
          if (!q) break
          g.move(q, 'deck')
        }
        g.shuffle(R)
      },
      1,
    ),
  },

  paules_cafe: {
    smartStop: runnerTiming.hostedInstall,

    abilities: both(
      abilityMode(
        'host',
        ability(
          'Spend 1 click to host equipment',
          function* (g, p) {
            const q = yield* g.pick(R, 'Host from the grip', g.runner.hand.filter(equipment))
            if (q) g.host(p, q)
          },
          1,
          (g) => g.runner.hand.some(equipment),
        ),
      ),
      abilityMode(
        'install',
        ability(
          'Pay 1 credit to install a hosted card',
          function* (g, p) {
            const discount =
              once(g, p) && own(g, p)
                ? g.rig.filter((t) => t.card.unique && g.subtype(t, 'connection')).length
                : 0
            yield* g.fund(R, 1)
            const q = yield* g.pick(
              R,
              'Install a hosted card',
              g.hosted(p).filter((t) => g.canInstall(t, discount)),
              false,
              p,
              { installDiscount: discount },
            )
            if (q) {
              used(g, p)
              yield* g.install(q, undefined, discount)
            }
          },
          0,
          (g, p) => g.money(R) >= 1 && g.hosted(p).length > 0,
        ),
      ),
    ),
  },

  daily_casts: {
    install: loaded(8),
    ...onStart(function* (g, p) {
      const n = Math.min(credit(p), 2)
      g.gain(R, n)
      increase(p, 'credit', -n)
      if (!credit(p)) yield* g.trash(p)
    }),
  },

  dreamnet: {
    when: { success: (g) => g.flags.success === 1 },
    on: {
      success: function* (g) {
        yield* g.draw(R, 1)
        const t = g.runner.identity
        if (
          link(g) >= 2 ||
          g.subtype(t, 'digital') ||
          (t.id === 'hoshiko_shiro_untold_protagonist' && t.marks.face)
        )
          g.gain(R, 1)
      },
    },
  },

  tranquility_home_grid: {
    location: remote,
    when: {
      install: (g, p, t) => !!t && server(g, p)!.root.includes(t) && g.flags['rootInstall:' + p.server] === 1,
    },
    on: {
      install: function* (g, p) {
        used(g, p)
        if (
          yield* g.choose(
            C,
            p.card.title,
            [
              { value: 'gain', label: 'Gain 2 credits' },
              { value: 'draw', label: 'Draw 1 card' },
            ],
            p,
          )
        )
          yield* g.draw(C, 1)
        else g.gain(C, 2)
      },
    },
  },

  ganked: {
    access: function* (g, p) {
      const id =
        p.zone === 'installed'
          ? p.server
          : p.zone === 'deck' || p.marks.setAsideRD
          ? 'rd'
          : p.zone === 'hand'
          ? 'hq'
          : p.zone === 'discard'
          ? 'archives'
          : undefined
      if (p.zone === 'discard') return
      const q = yield* g.pick(
        C,
        'Trash Ganked! to force an encounter?',
        g.servers.find((s) => s.id === id)?.ice.filter((t) => t.rezzed) || [],
        true,
        p,
      )
      if (q) {
        yield* g.trash(p, true)
        yield* g.encounterIce(q)
      }
    },
  },

  cybertrooper_talut: {
    mod: { link: () => 1, strength: (g, p, t) => (t && g.flags[p.uid + t.uid] ? 2 : 0) },
    on: {
      install: function* (g, p, t) {
        if (t && g.subtype(t, 'icebreaker') && !g.subtype(t, 'ai')) g.flags[p.uid + t.uid] = 1
      },
    },
  },

  la_costa_grid: {
    location: remote,
    ...onStart(function* (g, p) {
      const q = yield* g.pick(C, 'Advance a card in this root', server(g, p)?.root || [])
      if (q) increase(q, 'advancement')
    }),
  },

  cayambe_grid: {
    when: { turnStart: own, approachServer: attacks },
    on: {
      turnStart: function* (g, p) {
        const q = yield* g.pick(C, 'Advance protecting ice', server(g, p)?.ice || [])
        if (q) increase(q, 'advancement')
      },
      approachServer: function* (g, p) {
        const n = 2 * (server(g, p)?.ice.filter((q) => q.counters.advancement > 0).length || 0)
        if (g.money(R) >= n && (yield* g.yes(R, 'Pay ' + n + ' credits to continue?', p))) yield* g.fund(R, n)
        else g.endRun()
      },
    },
  },

  avgustina_ivanovskaya: everyVirus(function* (g) {
    yield* sabotage(g, 1)
  }),

  light_the_fire: {
    abilities: ability(
      'Trash and suffer 1 core damage to run a remote',
      function* (g, p) {
        yield* g.trash(p)
        yield* g.damage(1, 'core', p, true)
        const sites = g.servers.filter((s) => remote(s.id))
        const s =
          sites[
            yield* g.choose(
              R,
              'Run a remote',
              sites.map((s) => ({ value: s.id, label: s.label })),
            )
          ]
        yield* g.makeRun(s.id, p, { flags: { blankRoot: 1, useSource: 1 } })
      },
      1,
      (g) => thereIsRemote(g),
    ),
    when: { success: ownRun },
    on: {
      success: function* (g) {
        const list = g.servers.find((s) => s.id === g.run!.server)?.root.slice() ?? []
        yield* g.trashMany(list, R)
      },
    },
  },

  the_twinning: {
    when: {
      spendInstalled: (g) => g.flags.spendInstalled === 1,
      breach: (g, p) => breachMain(g) && power(p) > 0,
    },
    on: {
      spendInstalled: addPowerOnce,
      breach: function* (g, p) {
        const n = yield* g.choose(
          R,
          'Spend power for extra accesses',
          ['0', '1', '2'].slice(0, power(p) + 1),
          p,
        )
        increase(p, 'power', -n)
        g.run!.extra += n
      },
    },
  },

  backstitching: {
    when: { turnStart: own, encounter: (g) => !!g.flags['mark:' + g.run!.server] },
    on: {
      turnStart: marked,
      encounter: function* (g, p) {
        if (yield* g.yes(R, 'Trash Backstitching to bypass?', p)) {
          yield* g.trash(p)
          g.run!.flags.bypass = 1
        }
      },
    },
  },

  no_free_lunch: {
    smartStop: (ctx) => runnerTiming.tagRemoval(ctx) || runnerTiming.emergencyCredits(ctx),
    onSmartPass: runnerTiming.passTagRemoval,

    abilities: both(
      abilityMode(
        'gain',
        ability('Trash to gain 3 credits', function* (g, p) {
          yield* g.trash(p)
          g.gain(R, 3)
        }),
      ),
      abilityMode(
        'remove-tag',
        ability(
          'Trash to remove 1 tag',
          function* (g, p) {
            yield* g.trash(p)
            yield* g.removeTags(1)
          },
          0,
          (g) => g.runner.tags > 0,
        ),
      ),
    ),
  },

  daeg_first_net_cat: { on: { score: charge, steal: charge } },

  environmental_testing: {
    when: { install: installTarget },
    on: {
      install: function* (g, p) {
        increase(p)
        if (power(p) >= 4) yield* gainNine(g, p)
      },
    },
  },

  stoneship_chart_room: {
    smartStop: ({ game: g, window }) => {
      const ice = g.run?.ice
      // Waiting until after discard lets the Runner keep the extra cards.
      if (window === 'end-window') return g.active === 'runner' && g.runner.deck.length > 0
      if (window === 'response') return g.runner.deck.length > 0
      if (
        window === 'approach-ice' &&
        ice?.rezzed &&
        g.subtype(ice, 'barrier') &&
        g.rig.some((p) => p.id === 'curupira' && p.counters.power === 2)
      )
        return true
      return (
        (window === 'approach-ice' && runnerTiming.encounterEffect(g, ice) && g.runner.deck.length > 0) ||
        (window === 'approach-server' &&
          (g.runner.deck.length > 0 || g.rig.some((p) => p.counters.power > 0)))
      )
    },

    abilities: both(
      abilityMode(
        'draw',
        ability('Trash to draw 2 cards', function* (g, p) {
          yield* g.trash(p)
          yield* g.draw(R, 2)
        }),
      ),
      abilityMode(
        'charge',
        ability(
          'Trash to charge an installed card',
          function* (g, p) {
            yield* g.trash(p)
            yield* charge(g, p)
          },
          0,
          (g) => g.rig.some((q) => power(q) > 0),
        ),
      ),
    ),
  },

  mavirus: {
    smartStop: (ctx) => {
      if (!corpTiming.beforeIceOrAccess(ctx)) return false
      const g = ctx.game
      const infected = (p: Piece) => p.counters.virus > 0
      const affected = (p: Piece) =>
        infected(p) || (!!registry[p.id].on?.purge && registry[p.id].when?.purge?.(g, p) !== false)
      return (
        g.rig.some(affected) ||
        g.corp.scored.some(affected) ||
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

  tsakhia_bankhar_gantulga: {
    when: { turnStart: own },
    mod: { bankhar: (g, p, t) => +(!!t && !!g.flags[p.uid + t.server]) },
    on: {
      turnStart: function* (g, p) {
        const s =
          g.servers[
            yield* g.choose(
              R,
              'Protect against ice on which server?',
              [
                ...g.servers.map((t) => ({ value: t.id, label: t.label })),
                { value: 'decline', label: 'Decline' },
              ],
              p,
            )
          ]
        if (s) {
          g.flags[p.uid + s.id] = 1
          g.log('Bankhar · ' + s.label)
        }
      },
    },
  },

  asmund_pudlat: {
    install: function* (g, p) {
      for (let i = 0; i < 2; i++) {
        const options = g.runner.deck.filter(
          (t) => (g.subtype(t, 'virus') || g.subtype(t, 'weapon')) && !g.hosted(p).some((o) => o.id === t.id),
        )
        const q = yield* g.pick(R, 'Host a virus or weapon?', options, true)
        if (!q) break
        g.host(p, q)
      }
      g.shuffle(R)
    },
    ...onStart(function* (g, p) {
      const q = yield* g.pick(R, 'Take a hosted card?', g.hosted(p), true)
      if (q) g.move(q, 'hand')
      if (!g.hosted(p).length) yield* g.trash(p)
    }),
  },

  info_bounty: {
    when: { turnStart: own, runEnd: (g, p) => once(g, p) && !!g.flags['mark:' + g.run!.server] },
    on: {
      turnStart: marked,
      runEnd: function* (g, p) {
        used(g, p)
        if (g.run!.flags['breach:' + g.run!.server]) g.gain(R, 2)
      },
    },
  },

  dr_nuka_vrolyck: {
    install: loaded(2, 'power'),
    abilities: ability(
      'Spend 1 click and 1 power to draw 3 cards',
      function* (g, p) {
        increase(p, 'power', -1)
        if (!power(p)) yield* g.trash(p)
        yield* g.draw(R, 3)
      },
      1,
      (_g, p) => power(p) > 0,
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
                list.map((s, i) => ({ value: 'sub/' + q.uid + '/' + i, label: s.label })),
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
              list.map((s, i) => ({ value: 'sub/' + t.uid + '/' + i, label: s.label })),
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

  eru_ayase_pessoa: {
    abilities: ability(
      'Spend 1 click and take a tag to run Archives',
      function* (g, p) {
        used(g, p)
        yield* g.tag(1, true)
        yield* g.makeRun('archives', p)
      },
      1,
      once,
    ),
    when: {
      replaceBreach: (g, p) => ownRun(g, p) && g.run?.server === 'archives',
      breach: (g) => threat(g) >= 3 && g.run?.server === 'archives' && !!g.run.flags['breaching:rd'],
    },
    on: {
      replaceBreach: alternateRAndD(() => 0),
      breach: function* (g) {
        g.run!.extra++
      },
    },
  },

  hannah_wheels_pilintra: {
    abilities: both(
      abilityMode(
        'run',
        ability(
          'Spend and regain 1 click to run a remote',
          function* (g, p) {
            used(g, p)
            g.runner.clicks++
            yield* chooseSite(g, p)
          },
          1,
          (g, p) => once(g, p) && thereIsRemote(g),
        ),
      ),
      abilityMode(
        'extra-clicks',
        ability(
          'Spend 1 click and trash to gain 2 clicks and remove 1 tag',
          function* (g, p) {
            yield* g.trash(p)
            g.runner.clicks += 2
            yield* g.removeTags(1)
          },
          1,
        ),
      ),
    ),
    when: { runEnd: ownRun },
    on: {
      runEnd: function* (g) {
        if (!g.run!.successful && !g.run!.flags.noSuccess && !g.run!.flags.vanished) yield* g.tag(1)
      },
    },
  },

  lago_paranoa_shelter: {
    when: { install: (g, p, t) => t?.owner === C && !ice(t) && once(g, p) },
    on: {
      install: function* (g, p) {
        used(g, p)
        if (g.runner.deck.length && (yield* g.yes(R, 'Trash the top of your stack to draw a card?', p))) {
          yield* g.trash(g.runner.deck[0])
          yield* g.draw(R, 1)
        }
      },
    },
  },

  debbie_downtown_moreira: {
    install: function* (g, p) {
      if (threat(g) >= 4) increase(p, 'credit', 2)
    },
    when: { played: (g, p, t) => t?.card.type === 'event' && g.subtype(t, 'run') },
    on: { played: startCredit },
    creditFor: (g, p) => duringRun(g) && ownRun(g, p),
    abilities: ability(
      'Spend 1 click to run with hosted credits',
      function* (g, p) {
        const s =
          g.servers[
            yield* g.choose(
              R,
              'Run a server',
              g.servers.map((s) => ({ value: s.id, label: s.label })),
              p,
            )
          ]
        yield* g.makeRun(s.id, p)
      },
      1,
    ),
  },

  beatriz_friere_gonzalez: {
    abilities: ability(
      'Spend 2 clicks to run HQ and breach R&D',
      function* (g, p) {
        yield* g.makeRun('hq', p)
      },
      2,
    ),
    when: { replaceBreach: (g, p) => ownRun(g, p) && g.run?.server === 'hq' },
    on: { replaceBreach: alternateRAndD(() => 1) },
  },

  urban_art_vernissage: {
    creditFor: (_g, _p, k) => k === 'install',
    ...onStart(function* (g, p) {
      const q = yield* g.pick(
        R,
        'Return a non-virus trojan to the grip?',
        g.rig.filter((t) => g.subtype(t, 'trojan') && !g.subtype(t, 'virus')),
        true,
        p,
      )
      if (q) {
        yield* g.uninstall(q, 'hand')
        increase(p, 'credit', 2)
      }
    }),
  },

  vovo_ozetti: {
    mod: { rezCost: (g, p, t) => (t && t.server === p.server && (ice(t) || threat(g) >= 4) ? -2 : 0) },
    when: { turnEnd: own },
    on: { turnEnd: move },
  },

  adrian_seis: {
    when: { turnEnd: own, success: attacks },
    on: {
      turnEnd: move,
      success: function* (g, p) {
        if (yield* psi(g)) {
          g.run!.flags.onlyAccess = 1
          g.run!.flags['only:' + p.uid] = 1
        } else g.run!.flags['skip:' + p.uid] = 1
      },
    },
  },

  daniela_jorge_inacio: {
    mod: {
      trashGrip: (_g, p, t) => (p === t ? 2 : 0),
      stealGrip: (_g, p, t) => (t && origin(t) === p.server ? 2 : 0),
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
              label: 'Expend for 1 meat damage',
              exec: function* () {
                g.corp.clicks--
                yield* g.fund(C, 1)
                yield* g.trash(p, true)
                yield* g.damage(1, 'meat', p)
              },
            },
          ]
        : [],
    access: function* (g, p) {
      if (p.rezzed && g.money(C) >= 2 && (yield* g.yes(C, 'Pay 2 credits to do 2 meat damage?', p))) {
        yield* g.fund(C, 2)
        yield* g.damage(2, 'meat', p)
      }
    },
  },

  tucana: {
    location: remote,
    when: { score: fromHere, steal: fromHere },
    on: { score: installRez, steal: installRez },
  },

  arruaceiras_crew: {
    smartStop: runnerTiming.canAffectIce,

    abilities: both(
      abilityMode(
        'weaken',
        ability(
          'Take 1 tag to give the ice −2 strength',
          function* (g, p) {
            used(g, p)
            yield* g.tag(1, true)
            const r = g.run!,
              id = r.ice!.uid
            r.boosts[id] = (r.boosts[id] || 0) - 2
          },
          0,
          (g, p) => g.run?.phase === 'encounter-ice' && once(g, p),
        ),
      ),
      abilityMode(
        'trash',
        ability(
          'Pay 2 credits and trash to trash the ice',
          function* (g, p) {
            const t = g.run!.ice!
            yield* g.fund(R, 2)
            yield* g.trash(p)
            yield* g.trash(t, true)
          },
          0,
          (g) => g.run?.phase === 'encounter-ice' && g.strength(g.run.ice!) <= 0 && g.money(R) >= 2,
        ),
      ),
    ),
  },

  friend_of_a_friend: {
    abilities: both(
      abilityMode(
        'remove-tag',
        ability(
          'Spend 1 click and trash to gain 5 credits and remove 1 tag',
          function* (g, p) {
            yield* g.trash(p)
            g.gain(R, 5)
            yield* g.removeTags(1)
          },
          1,
        ),
      ),
      abilityMode(
        'take-tag',
        ability(
          'Spend 1 click and trash to gain 9 credits and take 1 tag',
          function* (g, p) {
            yield* gainNine(g, p)
            yield* g.tag(1)
          },
          1,
          (g) => !g.runner.tags,
        ),
      ),
    ),
  },

  manuel_lattes_de_moura: {
    when: { breach: (g) => g.runner.tags > 0 && breachMain(g) },
    on: {
      breach: function* (g) {
        g.run!.extra++
      },
    },
    mod: {
      trashResource: (g, p, t) => (p === t && threat(g) >= 3 ? 1 : 0),
    },
  },

  amelia_earhart: {
    when: {
      runEnd: (g) => main(g.run!.server) && g.run!.accessed >= 3,
      turnStart: (g, p) => own(g, p) && power(p) >= 3,
    },
    on: {
      runEnd: earned,
      turnStart: function* (g, p) {
        if (yield* g.yes(R, 'Trash Amelia Earhart to drain 10 credits?', p)) {
          yield* g.trash(p)
          g.gain(C, -10)
        }
      },
    },
  },

  juli_moreira_lee: {
    install: loaded(4, 'power'),
    when: { action: (g, p) => own(g, p) && !!g.flags.resourceAction && once(g, p) },
    on: {
      action: function* (g, p) {
        used(g, p)
        increase(p, 'power', -1)
        g.runner.clicks++
        if (!power(p)) yield* g.trash(p)
      },
    },
  },

  pretty_mary_da_silva: {
    when: {
      accessCount: (g) => !!g.run?.flags['breaching:rd'] && g.run.extra + g.mod('access', undefined, R) >= 1,
    },
    on: {
      accessCount: function* (g, p) {
        if (yield* g.yes(R, 'Access an additional R&D card?', p)) g.run!.extra++
      },
    },
  },

  valentina_ferreira_carvalho: {
    when: { removeTag: (g) => g.active === R },
    on: {
      removeTag: function* (g) {
        g.gain(R, 1)
      },
    },
    install: function* (g, p) {
      if (threat(g) >= 3 && own(g, p)) {
        const n = yield* g.choose(
          R,
          p.card.title,
          [
            { value: 'gain', label: 'Gain 2 credits' },
            { value: 'remove-tag', label: 'Remove 1 tag' },
            { value: 'decline', label: 'Decline' },
          ],
          p,
        )
        if (n === 0) g.gain(R, 2)
        if (n === 1) yield* g.removeTags(1)
      }
    },
  },

  brasilia_government_grid: {
    when: { rez: (g, p, t) => !!t && ice(t) && attacks(g, p) && once(g, p) },
    on: {
      rez: function* (g, p, t) {
        const q = yield* g.pick(
          C,
          'Derez another piece of ice for +3 strength?',
          g.installed(C).filter((i) => ice(i) && i.rezzed && i !== t),
          true,
          p,
        )
        if (q && t) {
          used(g, p)
          q.rezzed = false
          yield* g.emit('derez', q)
          g.run!.flags['strength:' + t.uid] = 3
        }
      },
    },
  },

  the_holo_man: {
    ...onStart(move),
    abilities: ability(
      'Spend 1 click and 4 credits for advancement counters',
      function* (g, p) {
        const s = server(g, p)!
        const q = yield* g.pick(C, 'Place advancement counters', [...s.ice, ...s.root])
        if (q) {
          used(g, p)
          yield* g.fund(C, 4)
          increase(q, 'advancement', g.flags.installedHQ ? 2 : 3)
        }
      },
      1,
      (g, p) => once(g, p) && g.money(C) >= 4,
    ),
  },

  isaac_liberdade: {
    mod: { strength: (_g, p, t) => (t && ice(t) && t.server === p.server && t.counters.advancement ? 2 : 0) },
    when: { turnEnd: own, moveGrid: (_g, p, t) => p === t },
    on: { turnEnd: move, moveGrid: movedCard },
  },
}
