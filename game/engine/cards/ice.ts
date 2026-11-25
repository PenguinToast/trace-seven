import * as runnerTiming from './shared/runnerTiming.ts'
import * as corpTiming from './shared/corpTiming.ts'
import { abilityMode, choiceValue } from '../api.ts'

import type { Definition, Effect, Game, Piece, Value } from '../api.ts'

import { registry, choosePrints } from '../api.ts'

const is = (p: Piece | undefined, type: string) => p?.card.type === type || !!p?.card.subtypes.includes(type)

const attacked = (g: Game, p: Piece) => !!g.run && p.server === g.run.server

const threat = (g: Game) => Math.max(g.corp.points, g.runner.points)

const adv = (p: Piece) => p.counters.advancement ?? 0

const defenses = (g: Game) => g.servers.flatMap((s) => s.ice)

const harmonic = (g: Game) => defenses(g).filter((q) => q.rezzed && g.subtype(q, 'harmonic'))

function counter(p: Piece, type: string, n: number) {
  if (p.zone === 'discard') return
  p.counters[type] = Math.max(0, (p.counters[type] ?? 0) + n)
}

const end: Effect = function* (g) {
  g.endRun()
}

const click: Effect = function* (g) {
  g.runner.clicks = Math.max(0, g.runner.clicks - 1)
}

const tag = (n = 1): Effect =>
  function* (g) {
    yield* g.tag(n)
  }

const net = (n: number): Effect =>
  function* (g, p) {
    yield* g.damage(n, 'net', p)
  }

const core = (n = 1): Effect =>
  function* (g, p) {
    yield* g.damage(n, 'core', p)
  }

const gain = (n: number): Effect =>
  function* (g) {
    g.gain('corp', n)
  }

const loss = (n: number): Effect =>
  function* (g) {
    g.gain('runner', -Math.min(g.runner.credits, n))
  }

const selfTrash: Effect = function* (g, p) {
  yield* g.trash(p)
}

const chain = (...list: Effect[]): Effect =>
  function* (g, p) {
    for (const fx of list) yield* fx(g, p)
  }

const when = (test: (g: Game, p: Piece) => boolean, fx: Effect): Effect =>
  function* (g, p) {
    if (test(g, p)) yield* fx(g, p)
  }

const mayDraw = (n = 1): Effect =>
  function* (g, p) {
    if (yield* g.yes('corp', `Draw ${n} card${n === 1 ? '' : 's'}?`, p)) yield* g.draw('corp', n)
  }

const payOr = (n: number, label: string, fx: Effect): Effect =>
  function* (g, p) {
    if (
      g.money('runner') >= n &&
      (yield* g.choose(
        'runner',
        p.card.title,
        [
          { value: 'pay', label: `Pay ${n} credits` },
          { value: 'resolve', label: label },
        ],
        p,
      )) === 0
    )
      yield* g.fund('runner', n)
    else yield* fx(g, p)
  }

const payEnd = (n: number) => payOr(n, 'End the run', end)

const spendOr = (label: string, fx: Effect): Effect =>
  function* (g, p) {
    if (
      g.runner.clicks &&
      (yield* g.choose(
        'runner',
        p.card.title,
        [
          { value: 'spend', label: 'Spend 1 click' },
          { value: 'resolve', label: label },
        ],
        p,
      )) === 0
    )
      yield* click(g, p)
    else yield* fx(g, p)
  }

const advanceable = (p: Piece) => is(p, 'agenda') || registry[p.id].advanceable

const advance: Effect = function* (g, p) {
  const q = yield* g.pick(
    'corp',
    'Place 1 advancement counter',
    g.installed('corp').filter(advanceable),
    true,
    p,
  )
  if (q) counter(q, 'advancement', 1)
}

const purge: Effect = function* (g) {
  for (const q of [...g.installed('corp'), ...g.installed('runner')])
    if (q.counters.virus) q.counters.virus = 0
  yield* g.emit('purge')
}

const installFrom = (archives = false, free = false): Effect =>
  function* (g, p) {
    const options = archives ? [...g.corp.hand, ...g.corp.discard] : g.corp.hand
    const q = yield* g.pick(
      'corp',
      'Install a card',
      options.filter((c) => g.canInstall(c, free ? 999 : 0)),
      true,
      p,
      { installDiscount: free ? 999 : 0 },
    )
    if (q) yield* g.install(q, undefined, free ? 999 : 0)
  }

const eligible = (g: Game, type: string) => g.installed('runner').filter((q) => !type || is(q, type))

const trash = (type = '', optional = false, filter = (_q: Piece) => true): Effect =>
  function* (g, p) {
    const q = yield* g.pick(
      'corp',
      'Trash an installed Runner card',
      eligible(g, type).filter(filter),
      optional,
      p,
    )
    if (q) yield* g.trash(q)
  }

const specialist = (q: Piece) => ['fracter', 'killer', 'decoder'].some((t) => is(q, t))

const trashNonSpecialist = trash('program', false, (q) => !specialist(q))

const bounce: Effect = function* (g, p) {
  const q = yield* g.pick('corp', 'Return an installed card to the grip', g.installed('runner'), false, p)
  if (q) {
    for (const h of g.hosted(q)) yield* g.trash(h)
    g.move(q, 'hand')
  }
}

const oncePass = (fx: Effect): Effect =>
  function* (g, p, t) {
    if (p === t) yield* fx(g, p)
  }

const oneLeft = (g: Game) => Math.max(0, 1 - (g.run?.subs.filter((s) => s.broken).length ?? 0))

const oneBreakIf =
  (test: (g: Game, p: Piece) => boolean): Value =>
  (g, p) =>
    test(g, p) ? oneLeft(g) : Infinity

const eSub = { label: 'End the run.', effect: end }

const eSubs = (n: number) => Array.from({ length: n }, () => ({ ...eSub }))

const shuffleCard: Effect = function* (g, p) {
  const q = yield* g.pick('corp', 'Shuffle a card into R&D', [...g.corp.hand, ...g.corp.discard], true, p)
  if (q) {
    g.move(q, 'deck')
    g.shuffle('corp')
  }
}

const gainDraw = chain(gain(1), mayDraw())

const trashHandFor = (label: string, fx: Effect): Effect =>
  function* (g, p) {
    const q = yield* g.pick('corp', label, g.corp.hand, true, p)
    if (q) {
      yield* g.trash(q, false)
      yield* fx(g, p)
    }
  }

const lightOut: Effect = function* (g, p, t) {
  if ((g.run?.server ?? t?.server) === p.server) yield* g.trash(p)
}

const trashOrEnd = (type: string): Effect =>
  function* (g, p) {
    if (!eligible(g, type).length) {
      if (
        (yield* g.choose(
          'corp',
          p.card.title,
          [
            { value: 'end', label: 'End the run' },
            { value: 'trash', label: 'Trash 1 installed ' + type },
          ],
          p,
        )) === 0
      )
        g.endRun()
      return
    }
    const q = yield* g.pick('corp', `Trash a ${type} or end the run`, eligible(g, type), true, p)
    if (q) yield* g.trash(q)
    else g.endRun()
  }

const liab: Definition['payRez'] = function* (g, p, cost) {
  if (
    g.runner.tags &&
    (yield* g.choose(
      'corp',
      p.card.title,
      [
        { value: 'publicity', label: 'Take 1 bad publicity' },
        { value: 'tag', label: 'Remove 1 tag' },
      ],
      p,
    )) === 1
  )
    g.runner.tags--
  else yield* g.badPublicity(1)
  return cost
}

const chooseType: Effect = function* (g, p) {
  g.run!.boosts['choice:' + p.uid] = yield* g.choose(
    'corp',
    'Choose a Runner card type',
    [
      { value: 'event', label: 'Event' },
      { value: 'program', label: 'Program' },
      { value: 'hardware', label: 'Hardware' },
      { value: 'resource', label: 'Resource' },
    ],
    p,
  )
}

const chosen = (g: Game, p: Piece) =>
  ['event', 'program', 'hardware', 'resource'][g.run?.boosts['choice:' + p.uid] ?? -1] ?? 'none'

const reveal: Effect = function* (g, p) {
  g.revealCards('runner', g.runner.hand)
  const options = g.runner.hand.filter((t) => is(t, chosen(g, p)))
  if (!options.length) return
  const i = yield* choosePrints('corp', 'Trash a revealed card', options, p, 'Decline')
  const q = options[i]
  if (q) yield* g.trash(q)
}

const chosenDamage: Effect = function* (g, p) {
  const hit = yield* g.damage(1, 'net', p)
  if (hit.some((q) => is(q, chosen(g, p)))) yield* g.damage(1, 'net', p)
}

const trashForEnd = trashHandFor('Trash a card from HQ to end the run', end)

const attini: Effect = function* (g, p) {
  if (threat(g) >= 3) {
    g.flags.noSpend = 1
    yield* g.damage(1, 'net', p)
    g.flags.noSpend = 0
  } else yield* payOr(2, 'Suffer 1 net damage', net(1))(g, p)
}

const sorocaban = (type: string): Effect =>
  function* (g, p) {
    if (g.run?.boosts['spent:' + p.uid]) return
    const q = yield* g.pick('corp', `Trash one installed ${type}`, eligible(g, type), false, p)
    if (q) {
      if (g.run) g.run.boosts['spent:' + p.uid] = 1
      yield* g.trash(q)
    }
  }

function breaker(
  type: string,
  breakCost: number | Value,
  breaks: number | Value,
  pumpCost: number | Value,
  pump: number,
): Definition {
  return { breaker: { type, breakCost, breaks, pumpCost, pump } }
}

const full = (fx: Effect, once = false): Definition => ({
  when: { fullBreak: (g, p, t) => t === p && (!once || p.marks.full !== g.serial) },
  on: {
    fullBreak: function* (g, p) {
      p.marks.full = g.serial
      yield* fx(g, p)
    },
  },
})

const reward = (n: number): Effect =>
  function* (g) {
    g.gain('runner', n)
  }

const tokenPump = (type: 'virus' | 'power', n: number): Definition => ({
  install: function* (g, p) {
    counter(p, type, n)
  },
  abilities: (g, p, side, phase) =>
    side === 'runner' && (phase === 'encounter-ice' || phase === 'outside-pump') && p.counters[type] > 0
      ? [
          {
            kind: 'ability',
            card: p.uid,
            label: `Spend 1 ${type} counter for +2 strength`,
            dynamic: 'pump',
            exec: function* () {
              counter(p, type, -1)
              g.boost(p, 2)
            },
          },
        ]
      : [],
})

const virtual = (g: Game) => eligible(g, 'resource').filter((q) => is(q, 'virtual')).length

const currentTurn = (g: Game, p: Piece) => p.installed === g.serial

const expel: Effect = function* (g, p) {
  for (const t of g.hosted(p)) yield* g.trash(t)
  g.move(p, 'other')
  g.log('Removed ' + p.card.title + ' from the game')
}

const expend = (fx: Effect): Definition => ({
  handAbilities: (g, p, side) =>
    side === 'corp' && g.money(side) >= 1
      ? [
          {
            kind: 'expend',
            card: p.uid,
            id: p.id,
            label: 'Expend ' + p.card.title + ' for 1 credit',
            exec: function* () {
              g.corp.clicks--
              yield* g.fund(side, 1)
              yield* g.trash(p, true)
              yield* fx(g, p)
            },
          },
        ]
      : [],
})

const searchIce: Effect = function* (g, p) {
  for (const subtype of ['barrier', 'sentry']) {
    const q = yield* g.pick(
      'corp',
      'Search R&D for a ' + subtype,
      g.corp.deck.filter((t) => is(t, subtype)),
      true,
      p,
    )
    if (q) {
      g.revealCards('corp', [q])
      g.move(q, 'hand')
    }
  }
  g.shuffle('corp')
}

const moveBottom = (g: Game, q: Piece) => {
  g.move(q, 'deck')
  g.corp.deck.push(g.corp.deck.shift()!)
}

const swap = (g: Game, p: Piece, q: Piece) => {
  const a = g.servers.find((s) => s.id === p.server)!,
    b = g.servers.find((s) => s.id === q.server)!
  const i = a.ice.indexOf(p),
    j = b.ice.indexOf(q)
  a.ice[i] = q
  b.ice[j] = p
  q.server = a.id
  p.server = b.id
}

const upAll = (n: number): Effect =>
  function* (g, p) {
    // Mark each ice separately so later installations don't get the bonus.
    if (!g.run) return
    const flags = g.run.flags
    for (const q of defenses(g)) {
      const key = p.uid + ':' + q.uid
      flags[key] = (flags[key] ?? 0) + n
    }
  }

const strengthAll: Value = (g, p, t) => g.run?.flags[p.uid + ':' + t?.uid] ?? 0

const switchPump = (type: string, cost: number, n: number) => breaker(type, 0, 0, cost, n)

// Non-credit and mixed costs are deliberately paid one activation at a time.
const customBreak =
  (
    type: string,
    n: number,
    enabled: (g: Game, p: Piece) => boolean,
    label: string,
    pay: Effect,
    perSub = false,
  ): NonNullable<Definition['abilities']> =>
  (g, p, side, phase) => {
    const r = g.run,
      t = r?.ice
    if (
      side !== 'runner' ||
      phase !== 'encounter-ice' ||
      !r ||
      !t ||
      (type && !g.subtype(t, type)) ||
      g.mod('preventBreak', t) ||
      g.flags['noBreak' + p.uid] ||
      !enabled(g, p) ||
      g.strength(t) > g.strength(p)
    )
      return []
    const max = Math.min(
      n,
      g.breakLimit(t, p),
      r.subs.filter((s) => !s.broken && !s.fired).length,
      perSub ? g.money('runner', 'ability', p) : Infinity,
    )
    if (!max) return []
    const options = perSub ? Array.from({ length: max }, (_, i) => i + 1) : [max]
    return options.map((count) => ({
      kind: 'ability',
      [choiceValue]: 'custom-break/' + count,
      card: p.uid,
      label: `Break ${!perSub && count > 1 ? 'up to ' : ''}${count} · ${
        perSub ? count + ' cr + ' : ''
      }${label}`,
      exec: function* () {
        if (perSub) yield* g.fund('runner', count, 'ability', p)
        yield* pay(g, p)
        yield* g.breakSubs(p, count)
      },
    }))
  }

const free: Effect = function* () {}

const virtualBreak = (type: string, cost: number) =>
  customBreak(
    type,
    1,
    (g, p) => virtual(g) >= 3 && g.money('runner', 'ability', p) >= cost,
    cost + ' cr',
    function* (g, p) {
      yield* g.fund('runner', cost, 'ability', p)
    },
  )

const alternatives =
  (...fns: NonNullable<Definition['abilities']>[]): Definition['abilities'] =>
  (g, p, s, phase) =>
    fns.flatMap((f) => f(g, p, s, phase))

import { link, mark } from './events.ts'

const trace = (base: number, fx: Effect): Effect =>
  function* (g, p) {
    g.flags.trace = base
    yield* g.emit('beforeTrace', p)
    const range = (n: number) => Array.from({ length: n + 1 }, (_, i) => String(i))
    const corp = yield* g.choose(
      'corp',
      'Trace ' + g.flags.trace + ' · spend credits',
      range(g.money('corp')),
      p,
    )
    yield* g.fund('corp', corp)
    const value = corp + g.flags.trace
    const runner = yield* g.choose(
      'runner',
      'Trace ' + value + ' vs link ' + link(g) + ' · spend credits',
      range(g.money('runner')),
      p,
    )
    yield* g.fund('runner', runner)
    const success = runner + link(g) < value
    g.log('Trace ' + (success ? 'successful' : 'unsuccessful'))
    if (success) yield* fx(g, p)
  }

const iceTypes = ['barrier', 'sentry', 'code gate']

const multi = (t: string, fx: Effect) => when((g, p) => g.subtype(p, t), fx)

const extraBreak = (g: Game, p: Piece, n: number, key: string) => g.money('runner', key, p) >= n

const stealthPump =
  (type: string, n: number, drain = false): Definition['abilities'] =>
  (g, p, side, phase) => {
    const t = g.run?.ice
    if (
      side !== 'runner' ||
      (phase !== 'encounter-ice' && phase !== 'outside-pump') ||
      !extraBreak(g, p, 1, 'stealth')
    )
      return []
    if (drain && (phase !== 'encounter-ice' || !t || !g.subtype(t, type))) return []
    return [
      {
        kind: 'ability',
        label: 'Spend 1 stealth credit for ' + (drain ? '−' : '+') + n + ' strength',
        dynamic: 'pump',
        [choiceValue]: 'stealth',
        exec: function* () {
          yield* g.fund('runner', 1, 'stealth', p)
          g.boost(drain ? t! : p, drain ? -n : n)
        },
      },
    ]
  }

const resolveOther = (kind: string): Effect =>
  function* (g, p) {
    const opts = defenses(g).filter(
      (t) => t.rezzed && g.subtype(t, kind) && g.subs(t).length && (kind !== 'code gate' || t !== p),
    )
    const q = yield* g.pick('corp', 'Resolve a subroutine on a ' + kind, opts, false, p)
    if (!q) return
    const subs = g.subs(q)
    const i = yield* g.choose(
      'corp',
      'Choose a subroutine',
      subs.map((s, i) => ({ value: i, label: s.label })),
      q,
    )
    yield* g.fireSub(q, subs[i])
  }
const winchesterSubs = (g: Game, p: Piece) => [
  { label: 'Trace 4. If successful, trash 1 program.', effect: trace(4, trash('program')) },
  { label: 'Trace 3. If successful, trash 1 hardware.', effect: trace(3, trash('hardware')) },
  ...(p.server === 'hq' ? [{ label: 'Trace 3. If successful, end the run.', effect: trace(3, end) }] : []),
]
export const ice: Record<string, Definition> = {
  bumi_1_0: {
    iceBreakCost: -1,
    rez: when(attacked, trash('trojan', true)),
    subs: [trash('program'), core()],
  },

  doomscroll: { subs: [tag(), net(1), when((g) => g.runner.tags >= 2, net(2))] },

  empiricist: {
    subs: [
      function* (g, p) {
        yield* g.draw('corp', 1)
        const q = yield* g.pick('corp', 'Return an HQ card to the top of R&D', g.corp.hand, true, p)
        if (q) g.move(q, 'deck')
      },
      chain(net(1), tag()),
      net(2),
    ],
  },

  flyswatter: { rez: when(attacked, purge), subs: [end] },

  kessleroid: { subs: [end, end], mod: { cannotTrash: (g, p, t) => Number(t === p) } },

  n_pot: { iceBreakCost: 3, subs: [end, when((g) => threat(g) >= 2, end), when((g) => threat(g) >= 4, end)] },

  scatter_field: {
    strength: (g, p) => (g.servers.find((s) => s.id === p.server)?.ice.length === 1 ? 4 : 0),
    subs: [installFrom(), end],
  },

  semak_samun: {
    maxPrintedBreak: (g, p, t) => (is(t, 'fracter') ? Infinity : 0),
    subs: [
      function* (g, p) {
        if (
          (yield* g.choose(
            'runner',
            p.card.title,
            [
              { value: 'end', label: 'End the run' },
              { value: 'damage', label: 'Suffer 3 net damage' },
            ],
            p,
          )) === 0
        )
          g.endRun()
        else yield* g.damage(3, 'net', p, true)
      },
    ],
  },

  syailendra: {
    advanceable: true,
    encounter: when((g, p) => adv(p) >= 3, advance),
    subs: [advance, loss(2), net(1)],
  },

  event_horizon: {
    smartStop: corpTiming.endRunWindow,

    abilities: (g, p, side) =>
      side === 'corp' && attacked(g, p)
        ? [
            {
              kind: 'ability',
              label: 'Trash Event Horizon to end the run',
              card: p.uid,
              exec: function* () {
                yield* g.trash(p)
                g.endRun()
              },
            },
          ]
        : [],
    subs: [payOr(3, 'Let the Corp trash a program', trash('program')), payEnd(3)],
  },

  flywheel: { subs: [gainDraw, gainDraw] },

  grubber: {
    rez: function* (g, p) {
      if (['hq', 'rd', 'archives'].includes(p.server!)) yield* g.badPublicity(1)
    },
    subs: [payEnd(3), payEnd(3)],
  },

  lionsmane: {
    subs: [
      net(2),
      payOr(3, 'Suffer 2 net damage', net(2)),
      function* (g, p) {
        if (yield* g.yes('runner', 'Jack out to avoid 2 net damage?', p)) yield* g.jackOut()
        else yield* g.damage(2, 'net', p)
      },
    ],
  },

  paywall: { encounter: loss(1), subs: [payEnd(1)] },

  reverb: { cost: (g, p) => -defenses(g).filter((q) => q !== p && !q.rezzed).length, subs: [end, end] },

  sleipnir: { subs: [mayDraw(), shuffleCard, end] },

  vertigo: {
    when: { passIce: (g, p, t) => p === t },

    on: {
      passIce: oncePass(function* (g) {
        if (g.runner.clicks === 0 && g.run) {
          g.run.flags.noSteal = 1
          g.run.flags.noTrash = 1
        }
      }),
    },
    subs: [click],
  },

  vicsek: {
    subs: [
      function* (g, p) {
        const x = g.runner.tags
        if (x) {
          yield* g.damage(x, 'net', p)
          yield* g.tag(x)
        }
      },
      chain(tag(), selfTrash),
    ],
  },

  afshar: { maxPrintedBreak: (g, p) => (p.server === 'hq' ? 1 : Infinity), subs: [loss(2), end] },

  congratulations: {
    when: { passIce: (g, p, t) => p === t },

    on: { passIce: oncePass(gain(1)) },
    subs: [
      function* (g) {
        g.gain('corp', 2)
        g.gain('runner', 1)
      },
    ],
  },

  hagen: { strength: (g) => -eligible(g, 'icebreaker').length, subs: [trashNonSpecialist, end] },

  sandstone: {
    strength: (g, p) => -(p.counters.virus ?? 0),
    encounter: function* (g, p) {
      counter(p, 'virus', 1)
    },
    subs: [end],
  },

  akhet: {
    advanceable: true,
    strength: (g, p) => (adv(p) >= 3 ? 3 : 0),
    maxPrintedBreak: (g, p) => (adv(p) >= 3 ? 1 : Infinity),
    subs: [
      function* (g, p) {
        g.gain('corp', 1)
        const q = yield* g.pick(
          'corp',
          'Place 1 advancement counter',
          [...g.installed('corp'), ...g.installed('runner')],
          false,
          p,
        )
        if (q) counter(q, 'advancement', 1)
      },
      end,
    ],
  },

  drafter: {
    subs: [
      function* (g, p) {
        const q = yield* g.pick('corp', 'Return an Archives card to HQ', g.corp.discard, true, p)
        if (q) g.move(q, 'hand')
      },
      installFrom(true, true),
    ],
  },

  f2p: {
    iceBreakCost: 2,
    maxBreak: (g, p, b) => (p === b && g.runner.tags > 0 ? 0 : Infinity),
    subs: [bounce, tag()],
  },

  colossus: {
    advanceable: true,
    strength: (g, p) => adv(p),
    subs: [
      function* (g, p) {
        yield* g.tag(adv(p) >= 3 ? 2 : 1)
      },
      chain(
        trash('program'),
        when((g, p) => adv(p) >= 3, trash('resource')),
      ),
    ],
  },

  gold_farmer: {
    when: { break: (g, p) => p === g.run?.ice },
    on: {
      break: function* (g, p) {
        if (g.run?.ice !== p) return
        const n = g.run.subs.filter((s) => s.broken).length
        const paid = g.run.boosts['gold:' + p.uid] ?? 0
        g.run.boosts['gold:' + p.uid] = n
        yield* loss(n - paid)(g, p)
      },
    },
    subs: [payEnd(3), payEnd(3)],
  },

  biawak: {
    rezDiscount: (g) => (g.corp.scored.some((t) => !t.marks.noForfeit) ? 10 : 0),
    payRez: function* (g, p, cost) {
      const q = yield* g.pick(
        'corp',
        'Forfeit an agenda to reduce the rez cost by 10',
        g.corp.scored.filter((t) => !t.marks.noForfeit),
        g.money('corp', 'rez', p) >= cost,
        p,
      )
      if (!q) return cost
      g.log('Corp forfeits ' + q.card.title)
      g.move(q, 'other')
      yield* g.emit('forfeit', q)
      return Math.max(0, cost - 10)
    },
    subs: [trashOrEnd('program'), trashOrEnd('resource'), end],
  },

  lamplighter: {
    on: { score: lightOut, steal: lightOut },
    subs: [payOr(3, 'Take 1 tag', tag()), when((g) => g.runner.tags > 0, end)],
  },

  anemone: {
    rez: when(attacked, trashHandFor('Trash a card from HQ to do 2 net damage', net(2))),
    subs: [net(1)],
  },

  bathynomus: { strength: (g, p) => (p.server === 'archives' ? 3 : 0), subs: [net(3)] },

  echo: {
    printedSubs: [],

    on: {
      rez: function* (g, p, t) {
        if (is(t, 'harmonic')) counter(p, 'power', 1)
      },
    },
    subs: (g, p) => eSubs(p.counters.power ?? 0),
  },

  envelopment: {
    printedSubs: () => [{ label: 'Trash this ice.', effect: selfTrash }],

    rez: function* (g, p) {
      counter(p, 'power', 4)
    },
    on: {
      turnStart: when(
        (g) => g.active === 'corp',
        function* (g, p) {
          counter(p, 'power', -1)
        },
      ),
    },
    subs: (g, p) => [...eSubs(p.counters.power ?? 0), { label: 'Trash this ice.', effect: selfTrash }],
  },

  ivik: {
    cost: (g) => -defenses(g).filter((t) => t.rezzed && g.subtype(t, 'code gate')).length,
    subs: [net(2), end],
  },

  maskirovka: { subs: [gain(2), end] },

  mestnichestvo: {
    advanceable: true,
    encounter: function* (g, p) {
      if (adv(p) && (yield* g.yes('corp', 'Remove 1 advancement to drain 3 credits?', p))) {
        counter(p, 'advancement', -1)
        yield* loss(3)(g, p)
      }
    },
    subs: [loss(3), end],
  },

  stavka: {
    rez: function* (g, p) {
      const q = yield* g.pick(
        'corp',
        'Trash another installed card for +5 strength this run',
        g.installed('corp').filter((t) => t !== p),
        true,
        p,
      )
      if (q) {
        yield* g.trash(q)
        if (g.run) g.run.flags[p.uid] = 5
      }
    },
    strength: (g, p) => g.run?.flags[p.uid] ?? 0,
    subs: [trash('program'), trash('program')],
  },

  vasilisa: {
    encounter: function* (g, p) {
      if (g.money('corp') < 1) return
      const q = yield* g.pick(
        'corp',
        'Pay 1 credit to place an advancement counter',
        g.installed('corp').filter(advanceable),
        true,
        p,
      )
      if (q) {
        yield* g.fund('corp', 1)
        counter(q, 'advancement', 1)
      }
    },
    subs: [tag()],
  },

  wave: {
    rez: when(attacked, function* (g, p) {
      if (!(yield* g.yes('corp', 'Search R&D for ice?', p))) return
      const q = yield* g.pick(
        'corp',
        'Reveal ice and add it to HQ',
        g.corp.deck.filter((t) => is(t, 'ice')),
        true,
        p,
      )
      if (q) {
        g.revealCards('corp', [q])
        g.move(q, 'hand')
      }
      g.shuffle('corp')
    }),
    subs: [
      function* (g) {
        g.gain('corp', harmonic(g).length)
      },
    ],
  },

  anvil: {
    encounter: function* (g, p) {
      const q = yield* g.pick(
        'corp',
        'Trash another installed card to stop the Runner breaking this ice',
        g.installed('corp').filter((t) => t !== p),
        true,
        p,
      )
      g.run!.boosts['lock:' + p.uid] = q ? 1 : 0
      if (q) yield* g.trash(q)
    },
    maxBreak: (g, p) => (g.run?.boosts['lock:' + p.uid] ? 0 : Infinity),
    subs: [
      chain(gain(1), loss(1)),
      function* (g, p) {
        const q = yield* g.pick('runner', 'Trash one installed card', g.installed('runner'), false, p)
        if (q) yield* g.trash(q)
      },
    ],
  },

  bloop: {
    canRez: (g) => harmonic(g).length > 0,
    payRez: function* (g, p, cost) {
      const q = yield* g.pick('corp', 'Derez another harmonic ice', harmonic(g), false, p)
      if (q) {
        q.rezzed = false
        g.log('Corp derezzes ' + q.card.title)
        yield* g.emit('derez', q)
      }
      return cost
    },
    subs: [core(), trash('program'), trash('program')],
  },

  pulse: {
    rez: when(attacked, click),
    subs: [
      function* (g, p) {
        yield* loss(harmonic(g).length)(g, p)
      },
      spendOr('End the run', end),
    ],
  },

  unsmiling_tsarevna: {
    rez: when(attacked, function* (g, p) {
      if (yield* g.yes('corp', 'Give the Runner 2 credits to limit them to breaking 1 subroutine?', p)) {
        g.gain('runner', 2)
        g.run!.flags[p.uid] = 1
      }
    }),
    maxBreak: oneBreakIf((g, p) => !!g.run?.flags[p.uid]),
    subs: [tag(), net(2), mayDraw(2)],
  },

  vampyronassa: {
    subs: [
      loss(2),
      gain(2),
      net(2),
      function* (g, p) {
        const n = yield* g.choose(
          'corp',
          'How many cards?',
          [
            { value: 'none', label: 'None' },
            { value: 'draw-1', label: 'Draw 1' },
            { value: 'draw-2', label: 'Draw 2' },
          ],
          p,
        )
        if (n) yield* g.draw('corp', n)
      },
    ],
  },

  attini: { subs: [attini, attini, attini] },

  jaguarundi: {
    encounter: when((g) => threat(g) >= 4, spendOr('Take 1 tag', tag())),
    subs: [tag(), when((g) => g.runner.tags > 0, core())],
  },

  m_i_c: {
    smartStop: ({ game, window }) => {
      // Demand a click after the Runner spends on a break and before other subs resolve.
      return (
        window === 'approach-server' || (window === 'encounter-ice' && !!game.run?.subs.some((s) => s.broken))
      )
    },

    abilities: (g, p, side) =>
      side === 'corp' && attacked(g, p)
        ? [
            {
              kind: 'ability',
              card: p.uid,
              label: 'Trash M.I.C. to demand a click',
              exec: function* () {
                yield* g.trash(p)
                yield* spendOr('End the run', end)(g, p)
              },
            },
          ]
        : [],
    subs: [click, click, end],
  },

  phoneutria: {
    when: { passIce: (g, p, t) => p === t },

    on: { passIce: oncePass(when((g) => g.runner.hand.length >= 4, tag())) },
    subs: [net(1), net(1)],
  },

  valentao: { payRez: liab, subs: [gain(2), loss(2), when((g) => g.corp.credits > g.runner.credits, end)] },

  virtual_service_agent: {
    when: { passIce: (g, p, t) => p === t },

    on: {
      passIce: oncePass(function* (g, p) {
        if (g.run?.ice === p && g.run.subs.length && !is(g.run.subs.find((s) => s.native)?.by, 'decoder'))
          yield* g.tag(1)
      }),
    },
    subs: [loss(1)],
  },

  boto: { strength: (g) => (threat(g) >= 4 ? 2 : 0), subs: [net(2), trashForEnd, trashForEnd] },

  capacitor: {
    strength: (g) => (g.runner.tags ? 2 : 0),
    subs: [
      function* (g) {
        g.gain('corp', g.runner.tags)
      },
      end,
    ],
  },

  cloud_eater: {
    when: { encounterEnd: (g, p, t) => p === t },

    rez: function* (g, p) {
      p.marks.rez = g.serial
    },
    on: {
      encounterEnd: oncePass(function* (g, p) {
        if (p.marks.rez !== g.serial) return
        const n = yield* g.choose(
          'runner',
          p.card.title,
          [
            { value: 'trash', label: 'Let the Corp trash a card' },
            { value: 'tags', label: 'Take 2 tags' },
            { value: 'net', label: 'Suffer 3 net damage' },
          ],
          p,
        )
        yield* [trash(), tag(2), net(3)][n](g, p)
      }),
    },
    subs: [trash(), tag(2), net(3)],
  },

  hammer: {
    maxPrintedBreak: (g, p, t) =>
      is(t, 'killer')
        ? Infinity
        : 1 + g.run!.subs.filter((s) => s.native && s.broken && is(s.by, 'killer')).length,
    subs: [tag(), trash('', false, (q) => is(q, 'resource') || is(q, 'hardware')), trashNonSpecialist],
  },

  logjam: {
    advanceable: true,
    strength: (g, p) => adv(p),
    rez: function* (g, p) {
      counter(
        p,
        'advancement',
        1 + new Set(g.corp.discard.filter((q) => q.faceup).map((q) => q.card.type)).size,
      )
    },
    subs: [chain(gain(2), end), end, end],
  },

  piranhas: {
    payRez: liab,
    subs: [mayDraw(), net(1), when((g) => g.corp.hand.length > g.runner.hand.length, end)],
  },

  seraph: {
    encounter: function* (g, p) {
      const n = yield* g.choose(
        'runner',
        p.card.title,
        [
          { value: 'credits', label: 'Lose 3 credits' },
          { value: 'net', label: 'Suffer 2 net damage' },
          { value: 'tag', label: 'Take 1 tag' },
        ],
        p,
      )
      yield* [loss(3), net(2), tag()][n](g, p)
    },
    subs: [loss(3), net(2), tag()],
  },

  sorocaban_blade: { subs: ['resource', 'hardware', 'program'].map(sorocaban) },

  saisentan: {
    encounter: chooseType,
    subs: [chosenDamage, chosenDamage, chosenDamage],
    when: {
      trash: (g, p, t) =>
        g.run?.ice === p && !!g.run.boosts.addedSub && !!t?.marks.damage && is(t, chosen(g, p)),
    },
    on: {
      trash: function* (g, p) {
        const b = g.run!.boosts
        b.addedSub = 0
        yield* g.damage(1, 'net', p)
        b.addedSub = 1
      },
    },
  },

  engram_flush: { encounter: chooseType, subs: [reveal, reveal] },

  hantu: { ...breaker('sentry', 1, 1, 0, 0), ...tokenPump('virus', 2) },

  principia: { ...breaker('barrier', 1, 1, 2, 2), discountPerProgram: (q) => +is(q, 'icebreaker') },

  rising_tide: {
    ...breaker('barrier', 1, 1, 1, 1),
    strength: (g) => g.runner.discard.filter((q) => is(q, 'fracter')).length,
  },

  sang_kancil: breaker(
    'code gate',
    1,
    1,
    (g) => (is(g.run?.source, 'event') && is(g.run?.source, 'run') ? 1 : 3),
    2,
  ),

  abaasy: {
    ...breaker('code gate', 1, 1, 2, 2),
    ...full(function* (g, p) {
      const q = yield* g.pick('runner', 'Trash a card to draw 1', g.runner.hand, true, p)
      if (q) {
        yield* g.trash(q)
        yield* g.draw('runner', 1)
      }
    }, true),
  },

  begemot: { ...breaker('barrier', 1, 999, 0, 0), install: core(), strength: (g) => g.runner.core },

  bukhgalter: { ...breaker('sentry', 1, 1, 1, 1), ...full(reward(2), true) },

  cats_cradle: {
    ...breaker('code gate', 1, 1, 1, 1),
    mod: { rezCost: (g, p, t) => (t && g.subtype(t, 'code gate') ? 1 : 0) },
  },

  gauss: { ...breaker('barrier', 1, 1, 2, 2), strength: (g, p) => (currentTurn(g, p) ? 3 : 0) },

  hyperbaric: {
    smartStop: ({ game, window }) => window === 'response' && game.active === 'runner',
    pumpBenefit: (g, p, ice) => !ice,

    ...breaker('code gate', 1, 1, 0, 0),
    install: function* (g, p) {
      counter(p, 'power', 1)
    },
    strength: (g, p) => p.counters.power ?? 0,
    abilities: (g, p, side, phase) =>
      side === 'runner' && phase !== 'outside-pump' && g.money(side, 'ability', p) >= 2
        ? [
            {
              kind: 'ability',
              card: p.uid,
              label: 'Pay 2 credits to place 1 power counter',
              dynamic: 'pump',
              exec: function* () {
                yield* g.fund(side, 2, 'ability', p)
                counter(p, 'power', 1)
              },
            },
          ]
        : [],
  },

  living_mural: {
    ...breaker('sentry', 1, (g, p) => (g.run?.server === p.host?.server ? 1 : 0), 1, 2),
    hostIce: true,
    install: function* (g, p) {
      if (threat(g) >= 4) p.marks.pumped = g.serial
    },
    strength: (g, p) => (p.marks.pumped === g.serial ? 3 : 0),
  },

  makler: { ...breaker('barrier', 2, 2, 2, 2), ...full(reward(1), true) },

  num: breaker('sentry', 2, 1, 0, 0),

  orca: {
    ...breaker('sentry', 2, 999, 2, 3),
    ...full(function* (g, p) {
      const q = yield* g.pick(
        'runner',
        'Add a power counter',
        g.rig.filter((t) => t.counters.power > 0),
        true,
        p,
      )
      if (q) counter(q, 'power', 1)
    }, true),
  },

  pressure_spike: {
    ...breaker('barrier', 1, 1, 2, 3),
    abilities: (g, p, side, phase) =>
      side === 'runner' &&
      (phase === 'encounter-ice' || phase === 'outside-pump') &&
      g.run &&
      !g.run.flags[p.uid] &&
      g.money(side, 'ability', p) >= 2 &&
      threat(g) >= 4
        ? [
            {
              kind: 'ability',
              card: p.uid,
              label: 'Pay 2 credits for +9 strength',
              dynamic: 'pump',
              exec: function* () {
                const run = g.run!
                run.flags[p.uid] = 1
                yield* g.fund(side, 2, 'ability', p)
                g.boost(p, 9)
              },
            },
          ]
        : [],
  },

  propeller: { ...breaker('barrier', 1, 1, 0, 0), ...tokenPump('power', 4) },

  shibboleth: { ...breaker('code gate', 1, 1, 2, 2), strength: (g) => (threat(g) >= 4 ? -2 : 0) },

  tremolo: breaker(
    'barrier',
    (g) => Math.max(0, 3 - eligible(g, 'hardware').filter((t) => is(t, 'cybernetic')).length),
    2,
    2,
    2,
  ),

  knowledge_seeker: {
    when: { encounterEnd: (g, p, t) => p === t },

    on: {
      encounterEnd: oncePass(function* (g, p) {
        if (p.counters.virus >= 3) {
          yield* purge(g, p)
          p.rezzed = false
          g.log('Corp derezzes Knowledge Seeker')
          yield* g.emit('derez', p)
        }
      }),
    },
    subs: [
      function* (g, p) {
        counter(p, 'virus', 1)
      },
      function* (g, p) {
        const options = g.corp.deck.slice(0, 4)
        g.log('Top of R&D · ' + options.map((q) => q.card.title).join(', '), 'corp')
        const order: Piece[] = []
        while (options.length > 1) {
          const t = (yield* g.pick(
            'corp',
            'Choose position ' + (order.length + 1) + ' from the top',
            options,
            false,
            p,
          ))!
          order.push(t)
          options.splice(options.indexOf(t), 1)
        }
        order.push(...options)
        for (const q of order.reverse()) g.move(q, 'deck')
      },
      end,
    ],
  },

  lethe: {
    when: { bypass: (g, p, t) => p === t },

    on: { bypass: oncePass(tag()), fullBreak: when((g, p) => g.run?.ice === p, tag()) },
    subs: [
      function* (g, p) {
        const q = yield* g.pick('corp', 'Move a card from Archives to R&D', g.corp.discard, true, p)
        if (q) {
          if (
            (yield* g.choose(
              'corp',
              'Where in R&D?',
              [
                { value: 'top', label: 'Top' },
                { value: 'bottom', label: 'Bottom' },
              ],
              p,
            )) === 0
          )
            g.move(q, 'deck')
          else moveBottom(g, q)
        }
      },
      bounce,
    ],
  },

  tree_line: {
    ...expend(function* (g, p) {
      const q = yield* g.pick('corp', 'Place 3 advancements on ice', defenses(g), false, p)
      if (q) counter(q, 'advancement', 3)
    }),
    advanceable: true,
    strength: (g, p) => adv(p),
    subs: [chain(gain(1), end)],
  },

  tocsin: { ...expend(searchIce), subs: [loss(2), end, end] },

  descent: {
    ...expend(function* (g, p) {
      yield* g.draw('corp', 1)
      let moved = false
      for (let i = 0; i < 2; i++) {
        const q = yield* g.pick(
          'corp',
          'Reveal an agenda to shuffle into R&D',
          [...g.corp.hand, ...g.corp.discard].filter((t) => is(t, 'agenda')),
          true,
          p,
        )
        if (!q) break
        g.revealCards('corp', [q])
        g.move(q, 'deck')
        moved = true
      }
      if (moved) g.shuffle('corp')
    }),
    on: {
      turnStart: function* (g, p) {
        if (g.active === 'corp' && (yield* g.yes('corp', 'Add Descent to HQ?', p))) {
          for (const t of g.hosted(p)) yield* g.trash(t)
          g.move(p, 'hand')
        }
      },
    },
    subs: [end],
  },

  ezam: {
    abilities: (g, p, side, phase) =>
      side === 'corp' && phase === 'action' && g.corp.clicks && defenses(g).length > 1
        ? [
            {
              kind: 'ability',
              card: p.uid,
              label: 'Spend 1 click to swap Ezam with another ice',
              exec: function* () {
                const q = yield* g.pick(
                  'corp',
                  'Swap with which ice?',
                  defenses(g).filter((t) => t !== p),
                  false,
                  p,
                )
                if (q) {
                  g.corp.clicks--
                  swap(g, p, q)
                }
              },
            },
          ]
        : [],
    mod: { strength: strengthAll },
    subs: [
      function* (g, p) {
        const q = g.corp.deck[0]
        if (!q) return
        g.log('Top of R&D · ' + q.card.title, 'corp')
        if (yield* g.yes('corp', 'Put ' + q.card.title + ' on the bottom of R&D?', q)) moveBottom(g, q)
      },
      upAll(1),
    ],
  },

  loot_box: {
    subs: [
      payEnd(2),
      function* (g, p) {
        const cards = g.runner.deck.slice(0, 3)
        if (cards.length) {
          g.revealCards('corp', cards)
          const i = yield* choosePrints('corp', 'Choose a card for the Runner to take', cards, p)
          const q = cards[i]
          g.gain('corp', q.card.cost ?? 0)
          g.move(q, 'hand')
        }
        g.shuffle('runner')
        yield* g.trash(p)
      },
    ],
  },

  tatu_bola: {
    when: { passIce: (g, p, t) => p === t },

    on: {
      passIce: oncePass(function* (g, p) {
        const q = yield* g.pick(
          'corp',
          'Swap this ice with one from HQ to gain 4 credits',
          g.corp.hand.filter((t) => is(t, 'ice')),
          true,
          p,
        )
        if (!q) return
        const s = g.servers.find((s) => s.id === p.server)!
        const pos = s.ice.indexOf(p)
        for (const t of g.hosted(p)) yield* g.trash(t)
        g.move(p, 'hand')
        // The swap skips install costs and trashing, but meets install triggers.
        g.move(q, 'hand')
        g.corp.hand.splice(g.corp.hand.indexOf(q), 1)
        q.zone = 'installed'
        q.server = s.id
        q.installed = g.serial
        s.ice.splice(pos, 0, q)
        g.flags.installedHQ = 1
        g.flags['install:ice'] = (g.flags['install:ice'] || 0) + 1
        g.log('Corp swaps Tatu-Bola with ice from HQ')
        yield* g.emit('install', q)
        g.gain('corp', 4)
      }),
    },
    subs: [end],
  },

  ansel_2_0: {
    iceBreakCost: -2,
    subs: [
      trash(),
      function* (g, p) {
        const t = yield* g.pick('corp', 'Remove a card in the heap from the game', g.runner.discard, false, p)
        if (t) yield* expel(g, t)
      },
      installFrom(true),
      end,
    ],
  },

  rime: { mod: { strength: (g, p, t) => (is(t, 'ice') && t?.server === p.server ? 1 : 0) }, subs: [loss(1)] },

  hafrun: {
    rez: when(
      attacked,
      trashHandFor('Trash a card to disable a breaker during this run', function* (g, p) {
        const q = yield* g.pick(
          'corp',
          'Prevent this card from breaking subroutines',
          g.installed('runner'),
          false,
          p,
        )
        if (q) {
          g.flags['noBreak' + q.uid] = 1
          g.run!.flags['noBreak' + q.uid] = 1
        }
      }),
    ),
    on: {
      runEnd: function* (g) {
        for (const key of Object.keys(g.run!.flags)) if (key.startsWith('noBreak')) delete g.flags[key]
      },
    },
    subs: [end],
  },

  starlit_knight: {
    printedSubs: () => [
      { label: 'Give the Runner 1 tag.', effect: tag() },
      { label: 'Give the Runner 1 tag.', effect: tag() },
    ],

    encounter: function* (g, p) {
      if (threat(g) < 4) return
      const r = g.run!
      r.flags[p.uid] = (r.flags[p.uid] ?? 0) + g.runner.tags
      for (let i = 0; i < g.runner.tags; i++) r.subs.push({ ...eSub, broken: false, fired: false })
    },
    subs: (g, p) => [
      { label: 'Give the Runner 1 tag.', effect: tag() },
      { label: 'Give the Runner 1 tag.', effect: tag() },
      ...eSubs(g.run?.flags[p.uid] ?? 0),
    ],
  },

  ablative_barrier: {
    rez: when(
      (g, p) => attacked(g, p) && threat(g) >= 3,
      function* (g, p) {
        const q = yield* g.pick(
          'corp',
          'Install a non-agenda card',
          [...g.corp.hand, ...g.corp.discard].filter((t) => !is(t, 'agenda') && g.canInstall(t)),
          true,
          p,
          { installDiscount: 0 },
        )
        if (!q) return
        const sites = g.destinations(q).filter((s) => s.id !== p.server)
        if (sites.length) yield* g.install(q, yield* g.installDestination(q, 'Choose another server', sites))
      },
    ),
    subs: [end],
  },

  tributary: {
    mod: { strength: strengthAll },
    when: { runStart: (g, p) => g.flags.runs === 1 },
    on: {
      runStart: function* (g, p) {
        const r = g.run!
        if (!(yield* g.yes('corp', 'Move Tributary to protect the attacked server?', p))) return
        const a = g.servers.find((s) => s.id === p.server)!,
          b = g.servers.find((s) => s.id === r.server)!
        a.ice.splice(a.ice.indexOf(p), 1)
        b.ice.push(p)
        p.server = b.id
        r.position = b.ice.length
      },
    },
    subs: [
      chain(mayDraw(), function* (g, p) {
        const q = yield* g.pick(
          'corp',
          'Install ice protecting another server',
          g.corp.hand.filter((t) => is(t, 'ice')),
          true,
          p,
          { installDiscount: Infinity },
        )
        if (!q) return
        const sites = g.destinations(q).filter((s) => s.id !== p.server)
        if (sites.length)
          yield* g.install(
            q,
            yield* g.installDestination(q, 'Choose another server', sites, Infinity),
            Infinity,
          )
      }),
      upAll(2),
    ],
  },

  tyr: {
    iceBreakCost: -1,
    on: {
      iceBreakClick: function* (g, p, t) {
        if (t !== p) return
        g.flags.nextClicks = (g.flags.nextClicks ?? 0) + 1
      },
    },
    subs: [core(2), chain(trash(), gain(3)), end],
  },

  audrey_v2: {
    pumpTarget: (g, p) => p.counters.virus > 0,
    // A private benefit affects the ordering of options only. It must never signal a pause.
    pumpBenefit: (g) => g.runner.hand.some((t) => t.id === 'strike_fund' || t.id === 'steelskin_scarring'),

    on: {
      accessTrash: function* (g, p) {
        counter(p, 'virus', 1)
      },
    },
    abilities: alternatives(
      customBreak(
        '',
        2,
        (g, p) => p.counters.virus > 0,
        '1 virus counter',
        function* (g, p) {
          counter(p, 'virus', -1)
        },
      ),
      (g, p, side, phase) =>
        side === 'runner' && g.runner.hand.length
          ? [
              {
                kind: 'ability',
                card: p.uid,
                label:
                  'Trash 1 grip card for +3 strength' +
                  (phase === 'encounter-ice' ? '' : ' · expires immediately'),
                dynamic: 'pump',
                exec: function* () {
                  const q = yield* g.pick('runner', 'Trash a card from the grip', g.runner.hand, false, p)
                  if (q) {
                    yield* g.trash(q)
                    g.boost(p, 3)
                  }
                },
              },
            ]
          : [],
    ),
  },

  banner: {
    smartStop: ({ game }) => !!game.run?.subs.some((s) => !s.broken && !s.fired),

    abilities: (g, p, s, phase) =>
      s === 'runner' &&
      phase === 'encounter-ice' &&
      !!g.run?.ice &&
      g.subtype(g.run.ice, 'barrier') &&
      !g.run!.flags.noEtr &&
      g.money(s, 'ability', p) >= 2 &&
      g.strength(p) >= g.strength(g.run!.ice!)
        ? [
            {
              kind: 'ability',
              card: p.uid,
              label: 'Pay 2 credits to prevent this barrier ending the run',
              exec: function* () {
                yield* g.fund(s, 2, 'ability', p)
                g.run!.flags.noEtr = 1
              },
            },
          ]
        : [],
  },

  curupira: {
    ...breaker('barrier', 1, 1, 1, 1),
    when: {
      encounter: (g, p, t) => !!t && g.subtype(t, 'barrier') && p.counters.power >= 3,
      fullBreak: (g, p, t) => t === p,
    },
    on: {
      encounter: function* (g, p) {
        if (yield* g.yes('runner', 'Spend 3 power counters to bypass this barrier?', p)) {
          counter(p, 'power', -3)
          g.run!.flags.bypass = 1
        }
      },
      fullBreak: function* (g, p) {
        counter(p, 'power', 1)
      },
    },
  },

  euler: {
    ...breaker('code gate', 2, 2, 1, 1),
    abilities: customBreak('code gate', 1, currentTurn, '0 cr', free),
  },

  lobisomem: {
    pumpTarget: (g, p, ice) =>
      g.subtype(ice, 'code gate') || (g.subtype(ice, 'barrier') && p.counters.power > 0),

    ...breaker('code gate', 1, 1, 1, 2),
    install: function* (g, p) {
      counter(p, 'power', 1)
    },
    ...full(
      when(
        (g) => !!g.run?.ice && g.subtype(g.run.ice, 'code gate'),
        function* (g, p) {
          counter(p, 'power', 1)
        },
      ),
    ),
    abilities: customBreak(
      'barrier',
      999,
      (g, p) => p.counters.power > 0,
      '1 power counter',
      function* (g, p) {
        counter(p, 'power', -1)
      },
      true,
    ),
  },

  odore: { ...breaker('sentry', 2, 999, 3, 3), abilities: virtualBreak('sentry', 0) },

  revolver: {
    ...switchPump('sentry', 2, 3),
    install: function* (g, p) {
      counter(p, 'power', 6)
    },
    abilities: alternatives(
      abilityMode(
        'power',
        customBreak(
          'sentry',
          1,
          (g, p) => p.counters.power > 0,
          '1 power counter',
          function* (g, p) {
            counter(p, 'power', -1)
          },
        ),
      ),
      abilityMode(
        'trash',
        customBreak('sentry', 1, () => true, 'trash Revolver', selfTrash),
      ),
    ),
  },

  slap_vandal: {
    hostIce: true,
    abilities: customBreak(
      '',
      1,
      (g, p) =>
        g.run?.ice === p.host && !g.run?.subs.some((s) => s.by === p) && g.money('runner', 'ability', p) >= 1,
      '1 cr',
      function* (g, p) {
        yield* g.fund('runner', 1, 'ability', p)
      },
    ),
  },

  umbrella: {
    breaker: {
      type: 'code gate',
      breakCost: 2,
      breaks: (g, p, t) => (g.rig.some((q) => is(q, 'trojan') && q.host === t) ? 3 : 0),
      pump: 0,
      pumpCost: 0,
      onBreak: function* (g, p) {
        const first = g.active,
          second = first === 'runner' ? 'corp' : 'runner'
        const a = yield* g.yes(first, 'Draw 1 card?', p)
        const b = yield* g.yes(second, 'Draw 1 card?', p)
        if (a && b) yield* g.drawTogether()
        else if (a || b) yield* g.draw(a ? first : second, 1)
      },
    },
  },

  utae: {
    ...switchPump('code gate', 1, 1),
    abilities: alternatives(
      abilityMode('virtual', virtualBreak('code gate', 1)),
      abilityMode(
        'paid',
        customBreak(
          'code gate',
          999,
          (g, p) => !g.run?.flags[p.uid],
          'once per run',
          function* (g, p) {
            g.run!.flags[p.uid] = 1
          },
          true,
        ),
      ),
    ),
  },

  mycoweb: {
    subs: [
      function* (g, p) {
        const q = yield* g.pick(
          'corp',
          'Install ice from Archives at no cost',
          g.corp.discard.filter((t) => is(t, 'ice')),
          true,
          p,
          { installDiscount: Infinity },
        )
        if (q) yield* g.install(q, undefined, Infinity)
      },
      function* (g, p) {
        const q = yield* g.pick(
          'corp',
          'Rez ice for 2 credits less',
          defenses(g).filter((t) => !t.rezzed),
          true,
          p,
        )
        if (q) yield* g.rez(q, 2)
      },
      resolveOther('sentry'),
      resolveOther('code gate'),
    ],
  },

  trebuchet: {
    rez: function* (g) {
      yield* g.badPublicity(1)
    },
    subs: [
      trash(),
      trace(6, function* (g) {
        if (g.run) {
          g.run.flags.noSteal = 1
          g.run.flags.noTrash = 1
        }
      }),
    ],
  },

  winchester: { subs: winchesterSubs, printedSubs: (g, p) => winchesterSubs(g, p).slice(0, 2) },

  hakarl_1_0: {
    iceBreakCost: -1,
    rez: when(attacked, function* (g, p) {
      const q = yield* g.pick(
        'corp',
        'Derez a card to prevent bioroid click breaks',
        g.installed('corp').filter((t) => t !== p && t.rezzed),
        true,
        p,
      )
      if (q) {
        q.rezzed = false
        g.flags.noBioroid = 1
        yield* g.emit('derez', q)
      }
    }),
    subs: [core(), end],
  },

  lycian_multi_munition: {
    rez: function* (g, p) {
      const sets = Array.from({ length: 7 }, (_, i) => iceTypes.filter((_, j) => (1 + i) & (1 << j)))
      const types =
        sets[
          yield* g.choose(
            'corp',
            'Choose ice subtypes',
            sets.map((t) => ({ value: [...t].sort().join('/'), label: t.join(' + ') })),
            p,
          )
        ]
      g.log(p.card.title + ' gains ' + types.join(', '))
      for (const name of iceTypes) p.marks['gained:' + name] = Number(types.includes(name))
    },
    on: {
      turnEnd: function* (g, p) {
        p.rezzed = false
        yield* g.emit('derez', p)
      },
    },
    subs: [
      multi('code gate', chain(click, loss(1))),
      multi('sentry', trash('program')),
      multi('barrier', chain(gain(1), end)),
    ],
  },

  afterimage: {
    ...breaker('sentry', 1, 2, 0, 0),
    abilities: stealthPump('sentry', 2),
    when: {
      encounter: (g, p, t) =>
        !!t && g.subtype(t, 'sentry') && p.marks.used !== g.serial && extraBreak(g, p, 2, 'stealth'),
    },
    on: {
      encounter: function* (g, p) {
        if (
          extraBreak(g, p, 2, 'stealth') &&
          (yield* g.yes('runner', 'Pay 2 stealth credits to bypass?', p))
        ) {
          p.marks.used = g.serial
          yield* g.fund('runner', 2, 'stealth', p)
          g.run!.flags.bypass = 1
        }
      },
    },
  },

  boi_tata: breaker(
    'sentry',
    (g) => (g.flags.trashedOwn ? 1 : 2),
    2,
    (g) => (g.flags.trashedOwn ? 2 : 3),
    3,
  ),

  corsair: {
    smartStop: runnerTiming.canAffectIce,
    pumpBenefit: (g, p, ice) => !!ice && g.strength(ice) > 0,
    pumpTarget: () => false,
    ...breaker('barrier', 1, 1, 0, 0),
    abilities: stealthPump('barrier', 3, true),
  },

  penrose: {
    pumpTarget: (g, p, ice) =>
      g.subtype(ice, 'code gate') || (g.subtype(ice, 'barrier') && p.installed === g.serial),

    ...breaker('code gate', 1, 1, 0, 0),
    abilities: alternatives(
      stealthPump('code gate', 3)!,
      customBreak(
        'barrier',
        1,
        (g, p) => currentTurn(g, p) && extraBreak(g, p, 1, 'ability'),
        '1 cr',
        function* (g, p) {
          yield* g.fund('runner', 1, 'ability', p)
        },
      ),
    ),
  },

  tunnel_vision: {
    ...breaker('all', 2, (g) => (g.flags['mark:' + g.run?.server] ? 2 : 0), 2, 2),
    when: { turnStart: (g) => g.active === 'runner' },
    on: {
      turnStart: function* (g) {
        mark(g)
      },
    },
  },

  nanuq: { ...breaker('all', 2, 2, 1, 1), removeOnUninstall: true, on: { score: expel, steal: expel } },

  matryoshka: {
    pumpTarget: (g, p) => g.hosted(p).some((t) => t.id === p.id && t.faceup),

    ...switchPump('all', 1, 1),
    when: { turnStart: (g) => g.active === 'runner' },
    on: {
      turnStart: function* (g, p) {
        for (const q of g.hosted(p)) q.faceup = true
      },
    },
    abilities: alternatives(
      (g, p, s, phase) => {
        const copies = g.runner.hand.filter((t) => t.id === p.id)
        return s === 'runner' && phase === 'action' && g.runner.clicks && copies.length
          ? [
              {
                kind: 'ability',
                label: 'Host a copy of Matryoshka · 1 click',
                exec: function* () {
                  g.runner.clicks--
                  g.host(p, copies[0])
                },
              },
            ]
          : []
      },
      customBreak(
        '',
        999,
        (g, p) => g.hosted(p).some((t) => t.id === p.id && t.faceup),
        'flip one copy',
        function* (g, p) {
          g.hosted(p).find((t) => t.id === p.id && t.faceup)!.faceup = false
        },
        true,
      ),
    ),
  },

  konjin: {
    encounter: function* (g, p) {
      const choice = (s: 'corp' | 'runner') =>
        g.choose(
          s,
          'Psi game · secretly bid credits',
          Array.from({ length: 1 + Math.min(2, g.money(s)) }, (_, i) => String(i)),
          p,
        )
      // Neither pool, log nor projection changes until both bids are locked.
      const corp = yield* choice('corp')
      const runner = yield* choice('runner')
      yield* g.fund('corp', corp)
      yield* g.fund('runner', runner)
      g.log('Psi game · Corp bid ' + corp + ', Runner bid ' + runner)
      if (corp !== runner) {
        const q = yield* g.pick(
          'corp',
          'Force an encounter with another rezzed ice',
          defenses(g).filter((t) => t.rezzed && t !== p),
          true,
          p,
        )
        if (q) yield* g.encounterIce(q)
      }
    },
  },

  klevetnik: {
    rez: when(attacked, function* (g, p) {
      const t = yield* g.pick(
        'corp',
        'Give the Runner 2 credits to blank a resource',
        eligible(g, 'resource'),
        true,
        p,
      )
      if (t) {
        g.gain('runner', 2)
        t.marks.muted = g.serial + (g.active === 'runner' ? 1 : 2)
        g.log(t.card.title + ' loses its abilities until the end of the next Corp turn')
      }
    }),
    subs: [end],
  },
}
