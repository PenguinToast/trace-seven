import * as runnerTiming from './shared/runnerTiming.ts'
import { abilityMode } from '../api.ts'

import type { Definition, Effect, Game, Piece } from '../api.ts'

import { registry, duringRun, choosePrints, canBreak } from '../api.ts'

const is = (p: Piece | undefined, t: string) => p?.card.type === t || !!p?.card.subtypes.includes(t)

const own = (g: Game) => g.active === 'runner'

const at = (id: string) => (g: Game) => g.run?.server === id

const central = (g: Game) => ['rd', 'hq', 'archives'].includes(g.run?.server ?? '')

const successes = (g: Game) =>
  ['rd', 'hq', 'archives'].reduce((n, id) => n + (g.flags['success:' + id] ?? 0), 0)

const first = (g: Game) => g.flags.success === 1

const firstHQ = (g: Game) => at('hq')(g) && g.flags['success:hq'] === 1

const mu = () => 1

const earn = (n: number): Effect =>
  function* (g) {
    g.gain('runner', n)
  }

const set = (n: number, type = 'power'): Effect =>
  function* (g, p) {
    p.counters[type] = n
  }

const increment: Effect = function* (g, p) {
  p.counters.power = (p.counters.power || 0) + 1
}

const hurt = (type: 'core' | 'meat', n = 1): Effect =>
  function* (g, p) {
    yield* g.damage(n, type, p)
  }

const oneCard: Effect = function* (g) {
  yield* g.draw('runner', 1)
}

const mayDraw: Effect = function* (g, p) {
  if (yield* g.yes('runner', 'Draw 1 card?', p)) yield* g.draw('runner', 1)
}

const remove = (g: Game, p: Piece) => {
  g.move(p, 'other')
  g.log('Removed ' + p.card.title + ' from the game')
}

const extra = (max: number): Effect =>
  function* (g, p) {
    const n = Math.min(max, p.counters.power || 0)
    const choice = yield* g.choose(
      'runner',
      'Spend power counters for extra accesses?',
      Array.from({ length: n + 1 }, (_, i) => ({ value: i, label: i ? 'Spend ' + i : 'None' })),
      p,
    )
    p.counters.power -= choice
    g.run!.extra += choice
  }

const hostedIce = (g: Game, p: Piece, t?: Piece) => p.host === t

const click =
  (label: string, fx: Effect, ok = (g: Game, p: Piece) => true): NonNullable<Definition['abilities']> =>
  (g, p, s, phase) =>
    s === 'runner' && phase === 'action' && g.runner.clicks > 0 && ok(g, p)
      ? [
          {
            kind: 'ability',
            label,
            exec: function* () {
              g.runner.clicks--
              yield* fx(g, p)
            },
          },
        ]
      : []

const paid =
  (label: string, fx: Effect, ok = (g: Game, p: Piece) => true): NonNullable<Definition['abilities']> =>
  (g, p, s) =>
    s === 'runner' && ok(g, p) ? [{ kind: 'ability', label, exec: () => fx(g, p) }] : []

const both =
  (...choices: NonNullable<Definition['abilities']>[]): Definition['abilities'] =>
  (g, p, s, phase) =>
    choices.flatMap((fn) => fn(g, p, s, phase))

const turn = (fx: Effect): Definition => ({ when: { turnStart: own }, on: { turnStart: fx } })

const hostBreaker: Effect = function* (g, p) {
  const q = yield* g.pick(
    'runner',
    'Host GameDragon Pro on an icebreaker',
    g.rig.filter((t) => is(t, 'icebreaker') && !is(t, 'ai')),
    true,
    p,
  )
  if (q) p.host = q
}

const derez: Effect = function* (g, p) {
  p.rezzed = false
  g.log(p.card.title + ' derezzed')
  yield* g.emit('derez', p)
}

const opposite = (g: Game, p: Piece, t?: Piece) => Number(p.host === t)

const turnHand: Effect = function* (g, p) {
  if (g.hosted(p).length >= 4) return
  const q = yield* g.pick('runner', 'Host a facedown card to draw 1', g.runner.hand, true, p)
  if (q) {
    g.host(p, q, false)
    yield* g.draw('runner', 1)
  }
}

const money = (g: Game, p: Piece, stealth = false) => g.money('runner', stealth ? 'stealth' : 'ability', p)

const pay = (g: Game, p: Piece, n: number, stealth = false) =>
  g.fund('runner', n, stealth ? 'stealth' : 'ability', p)

const runCredit = duringRun

const credit: Effect = function* (g, p) {
  p.counters.credit = (p.counters.credit || 0) + 1
}

const sabotage = (n: number): Effect =>
  function* (g) {
    yield* doSabotage(g, n)
  }

const expend: Effect = function* (g, p) {
  if (--p.counters.power === 0) yield* g.trash(p)
}

const holdCharge: Effect = function* (g, p) {
  const t = yield* g.pick(
    'runner',
    'Charge an installed card',
    g.rig.filter((q) => q.counters.power > 0),
    true,
    p,
  )
  if (t) yield* increment(g, t)
}

const ice = (g: Game) => g.servers.flatMap((s) => s.ice)

// Swapping with subtype-restricted hosted ice requires public evidence
// that the incoming ice is legal there. A past expose is insufficient.
const swapTargets = (g: Game, p: Piece) => {
  const hosted = g.corp.other.filter(
    (q) =>
      q.host &&
      q.zone === 'installed' &&
      is(q, 'ice') &&
      registry[q.host.id].iceSlot &&
      p.rezzed &&
      g.subtype(p, registry[q.host.id].iceSlot!),
  )
  return [...ice(g).filter((q) => q !== p), ...hosted]
}

const swap = (g: Game, p: Piece, q: Piece) => {
  if (q.host) {
    const list = g.servers.find((s) => s.id === p.server)!.ice
    list[list.indexOf(p)] = q
    g.corp.other[g.corp.other.indexOf(q)] = p
    p.host = q.host
    q.host = undefined
    q.server = p.server
    p.server = undefined
    g.log('Runner swaps a piece of ice with hosted ice')
    return
  }
  const a = g.servers.find((s) => s.id === p.server)!,
    b = g.servers.find((s) => s.id === q.server)!
  const i = a.ice.indexOf(p),
    j = b.ice.indexOf(q)
  a.ice[i] = q
  b.ice[j] = p
  q.server = a.id
  p.server = b.id
  g.log('Runner swaps ice between ' + a.label + ' and ' + b.label)
}

const firstEvent = (g: Game, p: Piece, t?: Piece) => is(t, 'event') && g.flags['played:event'] === 1

import { mark, sabotage as doSabotage } from './events.ts'

const marked = (g: Game) => !!g.flags['mark:' + g.run?.server]

const firstTrash = (g: Game, p: Piece, t?: Piece) => t?.marks.runnerTrash === 1

const hermes: Effect = function* (g, p) {
  const q = yield* g.pick(
    'runner',
    'Add an unrezzed card to HQ',
    g.installed('corp').filter((t) => !t.rezzed && !t.faceup),
    false,
    p,
  )
  if (q) {
    for (const h of g.hosted(q)) yield* g.trash(h)
    g.move(q, 'hand')
  }
}

const stackInstall = (discount: number, allowed: (t: Piece) => boolean): Effect =>
  function* (g, p) {
    const q = yield* g.pick(
      'runner',
      'Choose a card from the stack',
      g.runner.deck.filter((t) => allowed(t) && g.canInstall(t, discount)),
      true,
      p,
      { installDiscount: discount },
    )
    g.shuffle('runner')
    if (q) yield* g.install(q, undefined, discount)
  }

const program = (q: Piece) => is(q, 'program')

const all = (g: Game) => ['hq', 'rd', 'archives'].every((s) => !!g.flags['success:' + s])

const alone = (g: Game, p: Piece) => p.marks.used !== g.serial

const keiko: Effect = function* (g, p) {
  g.gain('runner', 1)
  p.marks.used = g.serial
}

const faced = (g: Game, q: Piece) => {
  g.move(q, 'other')
  q.zone = 'aside'
  g.log('Set aside ' + q.card.title)
}

const hush: Effect = function* (g, p) {
  if (p.host) p.host.marks.suppressHost = (p.host.marks.suppressHost ?? 0) + 1
}

const iceKinds = [
  'barrier',
  'code gate',
  'sentry',
  'bioroid',
  'ap',
  'destroyer',
  'observer',
  'harmonic',
  'mythic',
  'trap',
  'tracer',
]
export const rig: Record<string, Definition> = {
  azimat: { recurring: 2, creditFor: (g, p, purpose) => purpose === 'trash' },

  bling: {
    mod: { mu, hostedAsHand: () => 1 },
    when: {
      install: (g, p, t) => t?.owner === 'runner' && !t.marks.installFee && g.runner.deck.length > 0,
      turnEnd: own,
    },
    on: {
      install: function* (g, p) {
        if (g.runner.deck.length && (yield* g.yes('runner', 'Host the top stack card on Bling?', p)))
          g.host(p, g.runner.deck[0])
      },
      turnEnd: function* (g, p) {
        for (const q of g.hosted(p)) yield* g.trash(q)
      },
    },
  },

  chromatophores: {
    hostIce: true,
    mod: { 'subtype:barrier': opposite, 'subtype:code gate': opposite, 'subtype:sentry': opposite },
  },

  detente: {
    mod: { mu },
    when: { success: (g) => firstHQ(g) && g.corp.hand.length > 0 },
    on: {
      success: function* (g, p) {
        const h = g.corp.hand
        if (h.length && (yield* g.yes('runner', 'Host a random HQ card faceup on Détente?', p)))
          g.host(p, h[g.random(h.length)])
      },
    },
    abilities: (g, p, s, phase) =>
      phase === 'action' && g[s].clicks && g.hosted(p).length >= 2
        ? [
            {
              kind: 'ability',
              label: 'Spend 1 click to return 2 Détente cards to HQ',
              exec: function* () {
                g[s].clicks--
                for (let n = 0; n < 2; n++) {
                  const q = yield* g.pick(s, 'Return a card to HQ', g.hosted(p), false, p)
                  if (q) g.move(q, 'hand')
                }
                if (yield* g.yes('runner', 'Access a card from HQ at random?', p))
                  yield* g.access(g.corp.hand[g.random(g.corp.hand.length)])
              },
            },
          ]
        : [],
  },

  devadatta_drone: {
    install: set(2),
    when: { breach: (g, p) => !!g.run?.flags['breaching:rd'] && p.counters.power > 0 },
    on: { breach: extra(1) },
  },

  gamedragon_pro: {
    install: hostBreaker,
    mod: {
      strength: (g, p, t) => Number(!!t && t === p.host),
      retainBoost: (g, p, t) => Number(!!t && t === p.host),
    },
    when: { turnStart: own, encounterEnd: (g, p) => !!p.host && !!g.run?.boosts[p.host.uid] },
    on: {
      turnStart: hostBreaker,
      encounterEnd: function* (g, p) {
        if (!p.host) return
        const uid = p.host.uid,
          key = 'retained:' + uid,
          r = g.run!
        r.flags[key] = (r.flags[key] ?? 0) + (r.boosts[uid] ?? 0)
        delete r.boosts[uid]
      },
    },
  },

  gourmand: {
    accessAbilities: (g, p, t) =>
      is(t, 'agenda')
        ? []
        : [
            {
              kind: 'choice',
              label: 'Trash Gourmand to trash this card and draw 1',
              exec: function* () {
                yield* g.trash(p)
                yield* g.trash(t, true)
                yield* g.draw('runner', 1)
              },
            },
          ],
  },

  madani: {
    smartStop: runnerTiming.hostedInstall,

    abilities: both(
      abilityMode(
        'host',
        click(
          'Host programs from the grip',
          function* (g, p) {
            for (;;) {
              const q = yield* g.pick(
                'runner',
                'Host a program',
                g.runner.hand.filter((t) => is(t, 'program')),
                true,
                p,
              )
              if (!q) break
              g.host(p, q)
            }
          },
          (g) => g.runner.hand.some((t) => is(t, 'program')),
        ),
      ),
      abilityMode(
        'install',
        paid(
          'Install a hosted program',
          function* (g, p) {
            p.marks.used = g.serial
            const q = yield* g.pick(
              'runner',
              'Install a hosted program',
              g.hosted(p).filter((t) => g.canInstall(t)),
              false,
              p,
              { installDiscount: 0 },
            )
            if (q) yield* g.install(q)
          },
          (g, p) => p.marks.used !== g.serial && g.hosted(p).some((t) => g.canInstall(t)),
        ),
      ),
    ),
  },

  maglectric_rapid_748_mod: {
    when: { success: at('hq') },
    on: {
      success: function* (g, p) {
        if (!(yield* g.yes('runner', 'Trash this hardware to derez a Corp card?', p))) return
        yield* g.trash(p)
        const q = yield* g.pick(
          'runner',
          'Derez a Corp card',
          g.installed('corp').filter((t) => t.rezzed),
          false,
          p,
        )
        if (q) yield* derez(g, q)
      },
    },
  },

  borrowed_goods: {
    mod: { mu },
    install: function* (g) {
      if (!g.runner.tags) yield* g.tag(1)
    },
  },

  read_write_share: {
    smartStop: runnerTiming.beforeStackDraw,

    install: turnHand,
    ...turn(turnHand),
    abilities: paid(
      'Shuffle hosted cards into the stack',
      function* (g, p) {
        const held = g.hosted(p)
        for (const q of held) {
          q.host = undefined
          q.zone = 'aside'
        }
        yield* g.trash(p)
        for (const q of held) g.move(q, 'deck')
        g.shuffle('runner')
      },
      (g, p) => g.hosted(p).length > 0,
    ),
  },

  rotary: {
    mod: { mu },
    when: { breach: (g) => !!(g.run?.flags['breaching:hq'] || g.run?.flags['breaching:rd']) },
    on: {
      breach: function* (g, p) {
        if (yield* g.yes('runner', 'Take 1 tag for an additional access?', p)) {
          yield* g.tag(1)
          g.run!.extra++
        }
      },
    },
    abilities: (g, p, s, phase) =>
      s === 'corp' && phase === 'action' && g.corp.clicks && g.runner.tags && g.corp.credits >= 2
        ? [
            {
              kind: 'ability',
              label: 'Trash Rotary · 1 click and 2 credits',
              exec: function* () {
                g.corp.clicks--
                yield* g.fund(s, 2)
                yield* g.trash(p)
              },
            },
          ]
        : [],
  },

  stowaway: {
    hostIce: true,
    when: { success: (g, p) => g.run?.server === p.host?.server },
    on: { success: earn(2) },
  },

  the_tungsten_tailor: {
    mod: { strength: (g, p, t) => (is(t, 'ice') ? -1 : 0) },
    when: { break: (g, p) => p.marks.used !== g.serial && g.strength(g.run!.ice!) <= 0 },
    on: {
      break: function* (g, p) {
        p.marks.used = g.serial
        g.gain('runner', 1)
      },
    },
  },

  cezve: { recurring: 2, creditFor: (g) => central(g) && runCredit(g) },

  mantle: {
    recurring: 1,
    creditFor: (g, p, type, t) =>
      (type === 'ability' || type === 'stealth') && (is(t, 'program') || is(t, 'hardware')),
  },

  methuselah: {
    mod: { mu },
    creditFor: runCredit,
    on: {
      runStart: function* (g, p) {
        const t = yield* g.pick(
          'runner',
          'Trash a hardware from your grip for 2 hosted credits',
          g.runner.hand.filter((q) => is(q, 'hardware')),
          true,
          p,
        )
        if (t) {
          yield* g.trash(t)
          p.counters.credit = (p.counters.credit || 0) + 2
        }
      },
    },
  },

  touchstone: {
    creditFor: runCredit,
    when: { played: firstEvent },
    on: {
      played: function* (g, p) {
        p.marks.used = g.serial
        yield* credit(g, p)
      },
    },
  },

  lampades: {
    install: set(3),
    accessAbilities: (g, p, t) => {
      const cost = t.card.cost
      return cost !== null && p.counters.power > 0 && money(g, p, true) >= cost
        ? [
            {
              kind: 'choice',
              label: 'Trash with Lampades · ' + cost + ' stealth credits',
              exec: function* () {
                yield* pay(g, p, cost, true)
                p.counters.power--
                yield* g.trash(t, true)
              },
            },
          ]
        : []
    },
  },

  mu_safecracker: {
    when: {
      success: (g, p) => (at('hq')(g) && money(g, p, true) >= 1) || (at('rd')(g) && money(g, p, true) >= 2),
    },
    on: {
      success: function* (g, p) {
        const n = at('rd')(g) ? 2 : 1
        if (
          money(g, p, true) >= n &&
          (yield* g.yes('runner', 'Pay ' + n + ' stealth credits for an extra access?', p))
        ) {
          yield* pay(g, p, n, true)
          const key = 'bonus:' + g.run!.server
          g.run!.flags[key] = (g.run!.flags[key] || 0) + 1
        }
      },
    },
  },

  ghosttongue: { install: hurt('core'), mod: { playCost: (g, p, t) => (is(t, 'event') ? -1 : 0) } },

  pan_weave: {
    install: hurt('meat'),
    when: { success: firstHQ },
    on: {
      success: function* (g) {
        if (g.corp.credits > 0) {
          g.gain('corp', -1)
          g.gain('runner', 1)
        }
      },
    },
  },

  endurance: {
    mod: { mu: () => 2 },
    install: set(3),
    when: { success: first },
    on: { success: increment },
    abilities: paid(
      'Spend 2 power counters to break up to 2 subroutines',
      function* (g, p) {
        p.counters.power -= 2
        yield* g.breakSubs(p, 2)
      },
      (g, p) => p.counters.power >= 2 && canBreak(g, p),
    ),
  },

  marrow: { mod: { mu, handSize: () => 3 }, install: hurt('core'), on: { score: sabotage(1) } },

  basilar_synthgland_2kvj: { mod: { clicks: () => 1 }, install: hurt('core', 2) },

  flux_capacitor: {
    hostIce: true,
    when: {
      encounter: hostedIce,
      break: (g, p) => g.run?.ice === p.host && !p.marks.used,
    },
    on: {
      encounter: function* (g, p) {
        p.marks.used = 0
      },
      break: function* (g, p) {
        p.marks.used = 1
        yield* holdCharge(g, p)
      },
    },
  },

  hippocampic_mechanocytes: {
    install: function* (g, p) {
      yield* set(2)(g, p)
      yield* g.damage(1, 'meat', p)
    },
    mod: { handSize: (g, p) => p.counters.power || 0 },
  },

  k2cp_turbine: { mod: { strength: (g, p, t) => (is(t, 'icebreaker') && !is(t, 'ai') ? 2 : 0) } },

  nga: {
    install: set(3),
    when: { success: first },
    on: {
      success: function* (g, p) {
        if (yield* g.yes('runner', 'Spend 1 power counter to sabotage 1?', p)) {
          yield* expend(g, p)
          yield* sabotage(1)(g, p)
        }
      },
    },
  },

  poison_vial: {
    install: set(3),
    abilities: paid(
      'Break up to 2 subroutines · 1 power counter',
      function* (g, p) {
        yield* expend(g, p)
        yield* g.breakSubs(p, 2)
      },
      (g, p) => canBreak(g, p) && g.run!.subs.some((q) => q.broken),
    ),
  },

  time_bomb: {
    install: set(1),
    canPlay: (g) => successes(g) > 0,
    ...turn(function* (g, p) {
      if (p.counters.power >= 3) {
        yield* doSabotage(g, 3, p)
      } else yield* increment(g, p)
    }),
  },

  wake_implant_v2a_jrj: {
    install: hurt('meat'),
    when: { success: at('hq'), breach: (g, p) => !!g.run?.flags['breaching:rd'] && p.counters.power > 0 },
    on: { success: increment, breach: extra(3) },
  },

  world_tree: {
    when: { success: first },
    on: {
      success: function* (g, p) {
        const old = yield* g.pick(
          'runner',
          'Trash an installed card to replace it',
          g.rig.filter((t) => p !== t),
          true,
          p,
        )
        if (!old) return
        const type = old.faceup ? old.card.type : undefined
        yield* g.trash(old)
        while (g.memory() > g.maxMemory()) {
          const over = yield* g.pick(
            'runner',
            'Free memory · Trash a program',
            g.rig.filter(program),
            false,
            p,
          )
          if (!over) break
          yield* g.trash(over)
        }
        const q = yield* g.pick(
          'runner',
          'Install from the stack with a 3-credit discount',
          g.runner.deck.filter((t) => type === t.card.type && g.canInstall(t, 3)),
          true,
          p,
          { installDiscount: 3 },
        )
        g.shuffle('runner')
        if (q) yield* g.install(q, undefined, 3)
      },
    },
  },

  zenit_chip_jz_2mj: {
    install: hurt('core'),
    when: { success: (g) => central(g) && successes(g) === 1 },
    on: { success: oneCard },
  },

  chisel: {
    hostIce: true,
    mod: { strength: (g, p, t) => (t === p.host ? -(p.counters.virus || 0) : 0) },
    when: { encounter: hostedIce },
    on: {
      encounter: function* (g, p, t) {
        if (!t) return
        if (g.strength(t) > 0) p.counters.virus = (p.counters.virus || 0) + 1
        else if (!g.mod('cannotTrash', t)) yield* g.trash(t, true)
      },
    },
  },

  rezeki: turn(earn(1)),

  supercorridor: {
    mod: { mu: () => 2, handSize: () => 1 },
    when: { turnEnd: own },
    on: {
      turnEnd: function* (g, p) {
        if (g.corp.credits === g.runner.credits && (yield* g.yes('runner', 'Gain 2 credits?', p)))
          g.gain('runner', 2)
      },
    },
  },

  masterwork_v37: {
    mod: { mu },
    when: { install: (g, p, t) => is(t, 'hardware') && g.flags['install:hardware'] === 1 },
    on: {
      install: oneCard,
      runStart: function* (g, p) {
        const q = yield* g.pick(
          'runner',
          'Install hardware for 1 credit more?',
          g.runner.hand.filter((t) => is(t, 'hardware') && g.canInstall(t, -1)),
          true,
          p,
          { installDiscount: -1 },
        )
        if (q) yield* g.install(q, undefined, -1)
      },
    },
  },

  stargate: {
    abilities: click(
      'Run R&D · reveal 3 and trash 1',
      function* (g, p) {
        p.marks.used = g.serial
        yield* g.makeRun('rd', p)
      },
      (g, p) => p.marks.used !== g.serial && g.money('runner') >= g.runFee('rd'),
    ),
    when: { replaceBreach: (g, p) => g.run?.source === p && at('rd')(g) },
    on: {
      replaceBreach: function* (g, p) {
        const r = g.run!
        r.flags.noBreach = 1
        const top = g.corp.deck.slice(0, 3)
        if (!top.length) return
        const prints = top.map((t) => t.card)
        g.log('Stargate reveals ' + prints.map((c) => c.title).join(', '))
        const i = yield* choosePrints('runner', 'Trash one of these cards', top, p)
        yield* g.trash(top[i], true)
      },
    },
  },

  amanuensis: {
    mod: { mu },
    when: {
      turnEnd: (g) => own(g) && !!g.runner.tags,
      removeTag: (g, p) => !g.flags.corpRemovedTag && !!p.counters.power,
    },
    on: {
      turnEnd: increment,
      removeTag: function* (g, p) {
        if (yield* g.yes('runner', 'Remove 1 power counter to draw 2?', p)) {
          p.counters.power--
          yield* g.draw('runner', 2)
        }
      },
    },
  },

  coalescence: {
    smartStop: runnerTiming.emergencyCredits,

    install: set(2),
    abilities: paid(
      'Spend 1 power counter to gain 2 credits',
      function* (g, p) {
        p.counters.power--
        g.gain('runner', 2)
      },
      (g, p) => own(g) && p.counters.power > 0,
    ),
  },

  alarm_clock: {
    when: { turnStart: own, encounter: (g, p) => g.run?.source === p && !g.run.flags[p.uid] },
    on: {
      turnStart: function* (g, p) {
        if (g.money('runner') >= g.runFee('hq') && (yield* g.yes('runner', 'Run HQ?', p)))
          yield* g.makeRun('hq', p)
      },
      encounter: function* (g, p) {
        g.run!.flags[p.uid] = 1
        if (g.runner.clicks >= 2 && (yield* g.yes('runner', 'Spend 2 clicks to bypass?', p))) {
          g.runner.clicks -= 2
          g.run!.flags.bypass = 1
        }
      },
    },
  },

  physarum_entangler: {
    hostIce: true,
    when: { encounter: hostedIce },
    on: {
      encounter: function* (g, p, t) {
        const n = g.run!.subs.length
        if (
          t &&
          !g.subtype(t, 'barrier') &&
          money(g, p) >= n &&
          (yield* g.yes('runner', 'Pay ' + n + ' to bypass?', p))
        ) {
          yield* pay(g, p, n)
          g.run!.flags.bypass = 1
        }
      },
      purge: function* (g, p) {
        yield* g.trash(p)
      },
    },
  },

  capybara: {
    on: {
      bypass: function* (g, p, t) {
        if (t?.rezzed && (yield* g.yes('runner', 'Remove Capybara to derez ' + t.card.title + '?', p))) {
          g.run!.flags['bypassedRezzed:' + t.uid] = 1
          remove(g, p)
          yield* derez(g, t)
        }
      },
    },
  },

  laser_pointer: {
    when: { encounter: (g, p, t) => is(t, 'ap') || is(t, 'destroyer') || is(t, 'observer') },
    on: {
      encounter: function* (g, p) {
        if (yield* g.yes('runner', 'Trash Laser Pointer to bypass this ice?', p)) {
          yield* g.trash(p)
          g.run!.flags.bypass = 1
        }
      },
    },
  },

  lilypad: {
    mod: { mu: () => 2 },
    when: { install: (g, p, t) => is(t, 'program') && g.flags['install:program'] === 1 },
    on: { install: mayDraw },
  },

  monkeywrench: {
    hostIce: true,
    mod: {
      strength: (g, p, t) => (!is(t, 'ice') ? 0 : p.host === t ? -2 : p.host?.server === t?.server ? -1 : 0),
    },
  },

  saci: { hostIce: true, when: { rez: hostedIce, derez: hostedIce }, on: { rez: earn(3), derez: earn(3) } },

  aniccam: {
    oncePerTrash: true,
    mod: { mu },
    when: { trash: (g, p, t) => is(t, 'event') && alone(g, p) },
    on: {
      trash: function* (g, p) {
        p.marks.used = g.serial
        yield* g.draw('runner', 1)
      },
    },
  },

  baker: {
    abilities: click(
      'Run Archives · may redirect for 1 stealth credit',
      function* (g, p) {
        p.marks.used = g.serial
        yield* g.makeRun('archives', p, { flags: { useSource: 1 } })
      },
      (g, p) => alone(g, p) && g.money('runner') >= g.runFee('archives'),
    ),
    when: { beforeApproach: (g, p) => g.run?.source === p && at('archives')(g) && money(g, p, true) > 0 },
    on: {
      beforeApproach: function* (g, p) {
        const i = yield* g.choose(
          'runner',
          'Pay 1 stealth credit to redirect the run?',
          [
            { value: 'archives', label: 'Stay on Archives' },
            { value: 'hq', label: 'HQ' },
            { value: 'rd', label: 'R&D' },
          ],
          p,
        )
        if (i) {
          yield* pay(g, p, 1, true)
          g.run!.server = i === 1 ? 'hq' : 'rd'
        }
      },
    },
  },

  cordyceps: {
    install: set(2, 'virus'),
    when: {
      success: (g, p) =>
        central(g) &&
        alone(g, p) &&
        p.counters.virus > 0 &&
        ice(g).some((q) => q.server === g.run!.server && swapTargets(g, q).length),
    },
    on: {
      success: function* (g, p) {
        const a = yield* g.pick(
          'runner',
          'Spend 1 virus counter to swap ice',
          ice(g).filter((q) => q.server === g.run!.server && swapTargets(g, q).length),
          true,
          p,
        )
        if (!a) return
        const b = yield* g.pick('runner', 'Swap with which ice?', swapTargets(g, a), false, p)
        if (b) {
          p.marks.used = g.serial
          p.counters.virus--
          swap(g, a, b)
        }
      },
    },
  },

  cupellation: {
    nonTrashAccess: true,
    accessAbilities: (g, p, t) =>
      !is(t, 'agenda') && money(g, p) > 0 && !g.hosted(p).length
        ? [
            {
              kind: 'choice',
              label: 'Host on Cupellation · 1 cr',
              exec: function* () {
                yield* pay(g, p, 1)
                for (const h of g.hosted(t)) yield* g.trash(h)
                g.host(p, t)
              },
            },
          ]
        : [],
    when: { breach: (g, p) => !!g.run?.flags['breaching:hq'] && !!g.hosted(p).length && money(g, p) > 0 },
    on: {
      breach: function* (g, p) {
        if (
          money(g, p) > 0 &&
          (yield* g.yes('runner', 'Pay 1 and trash Cupellation to access 2 more cards?', p))
        ) {
          yield* pay(g, p, 1)
          yield* g.trash(p)
          g.run!.extra += 2
        }
      },
    },
  },

  demolisher: { mod: { mu, trashCost: () => -1 }, when: { trash: firstTrash }, on: { trash: earn(1) } },

  devil_charm: {
    on: {
      encounter: function* (g, p, t) {
        if (t && (yield* g.yes('runner', 'Remove Devil Charm to reduce ice strength by 6 this run?', p))) {
          remove(g, p)
          const key = 'strength:' + t.uid,
            r = g.run!
          r.flags[key] = (r.flags[key] ?? 0) - 6
        }
      },
    },
  },

  flip_switch: {
    smartStop: (ctx) =>
      runnerTiming.tagRemoval(ctx) ||
      (ctx.window === 'approach-ice' && runnerTiming.encounterEffect(ctx.game, ctx.game.run?.ice)),
    onSmartPass: runnerTiming.passTagRemoval,

    abilities: both(
      abilityMode(
        'jack-out',
        paid(
          'Trash to jack out',
          function* (g, p) {
            yield* g.trash(p)
            yield* g.jackOut()
          },
          (g) => own(g) && !!g.run,
        ),
      ),
      abilityMode(
        'remove-tag',
        paid(
          'Trash to remove a tag',
          function* (g, p) {
            yield* g.trash(p)
            yield* g.removeTags(1)
          },
          (g) => own(g) && g.runner.tags > 0,
        ),
      ),
    ),
    when: { beforeTrace: own },
    on: {
      beforeTrace: function* (g, p) {
        if (yield* g.yes('runner', 'Trash Flip Switch to reduce the base trace to 0?', p)) {
          yield* g.trash(p)
          g.flags.trace = 0
        }
      },
    },
  },

  gachapon: {
    smartStop: runnerTiming.installWindow,

    abilities: paid(
      'Trash to set aside 6 stack cards',
      function* (g, p) {
        yield* g.trash(p)
        const options = g.runner.deck.slice(0, 6)
        for (const t of options) faced(g, t)
        const q = yield* g.pick(
          'runner',
          'Install for 2 credits less',
          options.filter(
            (t) => (program(t) || (is(t, 'resource') && is(t, 'virtual'))) && g.canInstall(t, 2),
          ),
          true,
          p,
          { installDiscount: 2 },
        )
        if (q) {
          options.splice(options.indexOf(q), 1)
          yield* g.install(q, undefined, 2)
        }
        const n = Math.min(3, options.length)
        for (let i = 0; i < n; i++) {
          const q = (yield* g.pick(
            'runner',
            'Shuffle into stack · ' + (n - i) + ' remaining',
            options,
            false,
            p,
          ))!
          options.splice(options.indexOf(q), 1)
          g.move(q, 'deck')
        }
        g.shuffle('runner')
        for (const t of options) remove(g, t)
      },
      (g) => !!g.runner.deck.length,
    ),
  },

  hermes: { mod: { mu }, on: { score: hermes, steal: hermes } },

  keiko: {
    mod: { mu: () => 2 },
    when: {
      install: (g, p, t) => is(t, 'companion') && g.flags.companion === 1 && alone(g, p),
      spendInstalled: (g, p) => g.flags.spentCompanion === 1 && alone(g, p),
    },
    on: { install: keiko, spendInstalled: keiko },
  },

  lucky_charm: {
    mod: { interceptEndRun: (g) => (g.flags['success:hq'] ? 1 : 0) },
    when: {
      wouldEndRun: (g) => !!g.flags['success:hq'] && !g.run?.flags.runnerEnd && !g.run?.flags.preventEnd,
    },
    on: {
      wouldEndRun: function* (g, p) {
        if (
          !g.run?.flags.preventEnd &&
          (yield* g.yes('runner', 'Remove Lucky Charm to prevent ending the run?', p))
        ) {
          remove(g, p)
          g.run!.flags.preventEnd = 1
        }
      },
    },
  },

  malandragem: {
    install: set(2),
    on: {
      encounter: function* (g, p, t) {
        if (!t) return
        const spend = alone(g, p) && g.strength(t) <= 3
        const banish = Math.max(g.corp.points, g.runner.points) >= 4
        const opts = [
          { value: 'decline', label: 'Decline' },
          ...(spend ? [{ value: 'spend', label: 'Spend 1 power counter' }] : []),
          ...(banish ? [{ value: 'remove', label: 'Remove Malandragem' }] : []),
        ]
        if (opts.length === 1) return
        const i = yield* g.choose('runner', 'Bypass ' + t.card.title + '?', opts, p)
        if (!i) return
        if (i === 1 && spend) {
          p.marks.used = g.serial
          if (--p.counters.power === 0) remove(g, p)
        } else remove(g, p)
        g.run!.flags.bypass = 1
      },
    },
  },

  muse: {
    install: function* (g, p) {
      const i = yield* g.choose(
        'runner',
        'Where should Muse search?',
        [
          { value: 'deck', label: 'Stack' },
          { value: 'discard', label: 'Heap' },
          { value: 'hand', label: 'Grip' },
        ],
        p,
      )
      const source = [g.runner.deck, g.runner.discard, g.runner.hand][i]
      const q = yield* g.pick(
        'runner',
        'Choose a non-daemon program',
        source.filter(
          (t) => program(t) && !is(t, 'daemon') && g.canInstall(is(t, 'trojan') ? t : { ...t, host: p }),
        ),
        i === 0,
        p,
        { installDiscount: 0 },
      )
      if (i === 0) g.shuffle('runner')
      if (q) {
        if (!is(q, 'trojan')) q.host = p
        yield* g.install(q)
        if (q.zone !== 'installed') q.host = undefined
      }
    },
  },

  pichacao: {
    hostIce: true,
    when: { passIce: hostedIce },
    on: {
      passIce: function* (g, p) {
        if (yield* g.yes('runner', 'Gain 1 click from Pichação?', p)) {
          g.runner.clicks++
          if (g.flags.gainedRunClick) g.move(p, 'hand')
          g.flags.gainedRunClick = 1
        }
      },
    },
  },

  prognostic_q_loop: {
    smartStop: runnerTiming.installWindow,

    when: { runStart: (g) => g.flags.runs === 1 && g.runner.deck.length > 0 },
    on: {
      runStart: function* (g, p) {
        if (yield* g.yes('runner', 'Look at the top 2 cards of the stack?', p))
          g.log(
            'Stack · ' +
              g.runner.deck
                .slice(0, 2)
                .map((q) => q.card.title)
                .join(', '),
            'runner',
          )
      },
    },
    abilities: paid(
      'Reveal the top stack card · 1 cr',
      function* (g, p) {
        p.marks.used = g.serial
        yield* pay(g, p, 1)
        const q = g.runner.deck[0]
        g.revealCards('runner', [q])
        if (
          (program(q) || is(q, 'hardware')) &&
          g.canInstall(q) &&
          (yield* g.yes('runner', 'Install ' + q.card.title + '?', q))
        )
          yield* g.install(q)
      },
      (g, p) => alone(g, p) && money(g, p) > 0 && !!g.runner.deck.length,
    ),
  },

  self_modifying_code: {
    smartStop: runnerTiming.installWindow,

    abilities: paid(
      'Trash to search for a program · 2 cr',
      function* (g, p) {
        yield* pay(g, p, 2)
        yield* g.trash(p)
        yield* stackInstall(0, program)(g, p)
      },
      (g, p) => money(g, p) >= 2 && !!g.runner.deck.length,
    ),
  },

  simulchip: {
    smartStop: (ctx) =>
      runnerTiming.installWindow(ctx, ({ game: g }) =>
        [...g.runner.discard, ...(g.flags.trashedProgram ? [] : g.rig)].filter(
          (p) => p.card.type === 'program',
        ),
      ),

    abilities: paid(
      'Trash to install a program from the heap',
      function* (g, p) {
        if (!g.flags.trashedProgram) {
          const q = yield* g.pick('runner', 'Trash an installed program', g.rig.filter(program), false, p)
          if (q) yield* g.trash(q)
        }
        yield* g.trash(p)
        const q = yield* g.pick(
          'runner',
          'Install a program for 3 credits less',
          g.runner.discard.filter((q) => program(q) && g.canInstall(q, 3)),
          false,
          p,
          { installDiscount: 3 },
        )
        if (q) yield* g.install(q, undefined, 3)
      },
      (g) => !!g.flags.trashedProgram || g.rig.some(program),
    ),
  },

  solidarity_badge: {
    when: { trash: firstTrash, turnStart: (g, p) => own(g) && p.counters.power > 0 },
    on: {
      trash: increment,
      turnStart: function* (g, p) {
        const labels = [
          { value: 'decline', label: 'Decline' },
          { value: 'draw', label: 'Draw 1' },
          ...(g.runner.tags ? [{ value: 'untag', label: 'Remove 1 tag' }] : []),
        ]
        const i = yield* g.choose('runner', 'Spend 1 power counter?', labels, p)
        if (i === 0) return
        p.counters.power--
        if (i === 1) yield* g.draw('runner', 1)
        else yield* g.removeTags(1)
      },
    },
  },

  swift: {
    mod: { mu },
    when: { played: (g, p, t) => is(t, 'event') && is(t, 'run') && alone(g, p) },
    on: {
      played: function* (g, p) {
        p.marks.used = g.serial
        g.runner.clicks++
      },
    },
  },

  the_wizards_chest: {
    smartStop: runnerTiming.installWindow,

    abilities: paid(
      'Trash to find and install a card for free',
      function* (g, p) {
        yield* g.trash(p)
        const types = ['hardware', 'program', 'resource']
        const type = types[yield* g.choose('runner', 'Choose a card type', types, p)]
        const held: Piece[] = []
        let n = 0
        while (n < 2 && g.runner.deck.length) {
          const q = g.runner.deck[0]
          faced(g, q)
          held.push(q)
          if (is(q, type)) n++
        }
        const q = yield* g.pick(
          'runner',
          'Install at no cost',
          held.filter((t) => is(t, type) && g.canInstall(t, Infinity)),
          true,
          p,
          { installDiscount: Infinity },
        )
        if (q) yield* g.install(q, undefined, Infinity)
        for (const t of held) if (t !== q) g.move(t, 'deck')
        g.shuffle('runner')
      },
      all,
    ),
  },

  airbladex_jsrf_ed: {
    paidPrevention: true,
    install: set(3),
    when: {
      beforeDamage: (g) => runCredit(g) && g.flags['damage:net'] > 0,
      beforeEncounter: (g) => !g.run?.flags.preventEncounter,
    },
    on: {
      beforeDamage: function* (g, p) {
        const n = Math.min(p.counters.power, g.flags['damage:net'])
        if (!n) return
        const i = yield* g.choose(
          'runner',
          'Spend counters to prevent net damage?',
          Array.from({ length: n + 1 }, (_, i) => String(i)),
          p,
        )
        g.flags['damage:net'] -= i
        p.counters.power -= i
        if (!p.counters.power) yield* g.trash(p)
      },
      beforeEncounter: function* (g, p, t) {
        if (
          !g.run?.flags.preventEncounter &&
          (yield* g.yes('runner', 'Prevent the encounter ability on ' + t!.card.title + '?', p))
        ) {
          yield* expend(g, p)
          g.run!.flags.preventEncounter = 1
        }
      },
    },
  },

  boomerang: {
    canPlay: (g) => ice(g).length > 0,
    install: function* (g, p) {
      const q = yield* g.pick('runner', 'Mark ice for Boomerang', ice(g), false, p)
      if (q) {
        p.marks.chosen = 1
        p.marks[q.uid] = 1
      }
    },
    abilities: paid(
      'Trash Boomerang to break up to 2 subroutines',
      function* (g, p) {
        yield* g.trash(p)
        ;(g.run!.deferred ??= []).push({ ...p, marks: { returnCopy: 1 } })
        yield* g.breakSubs(p, 2)
      },
      (g, p) => canBreak(g, p) && (!p.marks.chosen || !!p.marks[g.run!.ice!.uid]),
    ),
    when: { runEnd: (g, p) => !!g.run?.successful && !!p.marks.returnCopy },
    on: {
      runEnd: function* (g, p) {
        const q = yield* g.pick(
          'runner',
          'Shuffle a copy of Boomerang into the stack',
          g.runner.discard.filter((t) => t.id === p.id),
          true,
          p,
        )
        if (q) {
          g.move(q, 'deck')
          g.shuffle('runner')
        }
      },
    },
  },

  buffer_drive: {
    smartStop: runnerTiming.beforeStackDraw,

    oncePerTrash: true,
    abilities: paid(
      'Remove Buffer Drive to recover a card from the heap',
      function* (g, p) {
        remove(g, p)
        const q = yield* g.pick(
          'runner',
          'Return a card to the top of your stack',
          g.runner.discard,
          false,
          p,
        )
        if (q) g.move(q, 'deck')
      },
      (g) => !!g.runner.discard.length,
    ),
    when: { trash: (g, p, t) => alone(g, p) && t?.owner === 'runner' && !!t.marks.trashedFromHandOrDeck },
    on: {
      trash: function* (g, p, t) {
        if (!t) return
        p.marks.used = g.serial
        const batch = t.marks.trashBatch
        const q = yield* g.pick(
          'runner',
          'Return a trashed card to the bottom of your stack',
          g.runner.discard.filter((c) => c.marks.trashedFromHandOrDeck && c.marks.trashBatch === batch),
          true,
          p,
        )
        if (q) {
          g.move(q, 'deck')
          g.runner.deck.push(g.runner.deck.shift()!)
        }
      },
    },
  },

  cataloguer: {
    install: set(2),
    abilities: click(
      'Spend a power counter to breach R&D',
      function* (g, p) {
        yield* expend(g, p)
        yield* g.breach('rd')
      },
      (g) => !!g.flags['success:rd'],
    ),
    when: { replaceBreach: (g) => at('rd')(g) && !g.run!.flags.noBreach },
    on: {
      replaceBreach: function* (g, p) {
        if (
          g.run!.flags.noBreach ||
          !(yield* g.yes('runner', 'Reorder the top 4 cards instead of breaching R&D?', p))
        )
          return
        g.run!.flags.noBreach = 1
        yield* expend(g, p)
        const top = g.corp.deck.slice(0, 4),
          result: Piece[] = []
        g.log('Top of R&D · ' + top.map((t) => t.card.title).join(', '), 'runner')
        while (top.length > 1) {
          const i = yield* choosePrints(
            'runner',
            'Put which card in position ' + (result.length + 1) + '?',
            top,
            p,
          )
          result.push(top.splice(i, 1)[0])
        }
        result.push(...top)
        for (const t of result.reverse()) g.move(t, 'deck')
      },
    },
  },

  heliamphora: {
    when: {
      beforeArchivesAccess: (g, p, t) =>
        !!t && p.marks.breach !== g.serial * 10000 + g.flags['breach:archives'],
    },
    on: {
      beforeArchivesAccess: function* (g, p, t) {
        if (
          t?.zone === 'discard' &&
          (yield* g.yes(
            'runner',
            'Host ' + (t.faceup ? t.card.title : 'a facedown card') + ' instead of accessing it?',
            p,
          ))
        ) {
          p.marks.breach = g.serial * 10000 + g.flags['breach:archives']
          g.host(p, t)
        }
      },
      purge: function* (g, p) {
        const hand = g.corp.hand.slice(),
          chosen: Piece[] = []
        while (chosen.length < 2 && hand.length) chosen.push(hand.splice(g.random(hand.length), 1)[0])
        yield* g.trashMany(chosen, 'corp')
        yield* g.trash(p)
      },
    },
  },

  hush: {
    hostIce: true,
    suppressHost: true,
    install: hush,
    abilities: click(
      'Move Hush to different ice',
      function* (g, p) {
        const t = yield* g.pick(
          'runner',
          'Choose a new host',
          ice(g).filter((q) => q !== p.host),
          false,
          p,
        )
        if (t) {
          if (p.host?.marks.suppressHost) p.host.marks.suppressHost--
          p.host = t
          yield* hush(g, p)
        }
      },
      (g) => ice(g).length > 1,
    ),
  },

  sipa: {
    when: {
      passIce: (g, p, t) => {
        const s = g.servers.find((s) => s.id === t?.server)
        return !!s && s.ice.at(-1) === t && !!g.run?.flags.lastFullyBroken && g.flags.breakOuter === 1
      },
    },
    on: {
      passIce: function* (g, p, t) {
        p.marks.used = g.serial
        const q = yield* g.pick(
          'runner',
          'Swap the outermost ice with another ice',
          ice(g).filter((q) => q !== t),
          true,
          p,
        )
        if (t && q) {
          swap(g, t, q)
          g.run!.flags.keepPosition = 1
        }
      },
    },
  },

  virtuoso: {
    mod: { mu },
    when: {
      turnStart: own,
      success: (g) => marked(g) && g.flags.markSuccess === 1,
      runEnd: (g, p) => !!g.run?.flags[p.uid],
    },
    on: {
      turnStart: function* (g) {
        mark(g)
      },
      success: function* (g, p) {
        p.marks.used = g.serial
        if (at('hq')(g)) g.run!.flags['bonus:hq'] = (g.run!.flags['bonus:hq'] || 0) + 1
        else g.run!.flags[p.uid] = 1
      },
      runEnd: function* (g) {
        const r = g.run
        g.run = undefined
        yield* g.breach('hq')
        g.run = r
      },
    },
  },

  pelangi: {
    smartStop: ({ game }) => !!game.run?.subs.some((s) => !s.broken && !s.fired),

    install: set(2, 'virus'),
    abilities: paid(
      'Spend a virus counter to add an ice subtype',
      function* (g, p) {
        p.marks.used = g.serial
        p.counters.virus--
        const i = yield* g.choose('runner', 'Which subtype should the encountered ice gain?', iceKinds, p)
        const r = g.run!
        r.boosts['type:' + iceKinds[i] + ':' + r.ice!.uid] = 1
        g.log(r.ice!.card.title + ' gains ' + iceKinds[i] + ' this encounter')
      },
      (g, p) => g.run?.phase === 'encounter-ice' && alone(g, p) && p.counters.virus > 0,
    ),
  },

  jeitinho: {
    discardTriggers: ['bypass'],
    when: {
      turnEnd: (g) => own(g) && all(g),
      bypass: (g, p) =>
        p.zone === 'discard' &&
        Math.max(g.runner.points, g.corp.points) >= 3 &&
        g.runner.clicks > 0 &&
        g.canInstall(p),
    },
    on: {
      turnEnd: function* (g, p) {
        if (yield* g.yes('runner', 'Score Jeitinho as an assassination agenda?', p)) {
          g.move(p, 'scored')
          g.log('Runner scores Jeitinho')
          if (g.runner.scored.filter((t) => is(t, 'assassination') || t.id === 'jeitinho').length >= 3)
            g.finish('runner', 'Three assassination agendas')
        }
      },
      bypass: function* (g, p) {
        if (
          g.runner.clicks &&
          g.canInstall(p) &&
          (yield* g.yes('runner', 'Spend 1 click to install Jeitinho from the heap?', p))
        ) {
          g.runner.clicks--
          yield* g.install(p)
        }
      },
    },
  },
}
