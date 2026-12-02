import { creditText, hasPrintedType as is } from '../../pieces.ts'
import { combined, conditional, risk } from '../../encounterData.ts'
import type { Definition, Effect, Game, Piece, Value } from '../../api.ts'
import { orderAs, choiceValue, duringRun, registry } from '../../api.ts'
import { singleBreak } from '../../breakers.ts'

export { is }

export const attacked = (g: Game, p: Piece) => duringRun(g) && p.server === g.run!.server

export const threat = (g: Game) => Math.max(g.corp.points, g.runner.points)

export const adv = (p: Piece) => p.counters.advancement ?? 0

export const defenses = (g: Game) => g.servers.flatMap((s) => s.ice)

export function counter(p: Piece, type: string, n: number) {
  if (p.zone === 'discard') return
  p.counters[type] = Math.max(0, (p.counters[type] ?? 0) + n)
}

export const end: Effect = risk({ end: 'run' }, function* (g) {
  g.endRun()
})

export const lockAccess: Effect = risk({ noSteal: true }, function* (g, p) {
  if (!g.run) return
  g.run.flags.noSteal = 1
  g.run.flags.noTrash = 1
  g.run.accessLock = p.card.title
})

export const click: Effect = function* (g) {
  g.runner.clicks = Math.max(0, g.runner.clicks - 1)
}

export const tag = (n = 1): Effect =>
  risk({ tag: true }, function* (g) {
    yield* g.tag(n)
  })

export const net = (n: number): Effect =>
  risk({ damage: n }, function* (g, p) {
    yield* g.damage(n, 'net', p)
  })

export const core = (n = 1): Effect =>
  risk({ core: true, damage: n }, function* (g, p) {
    yield* g.damage(n, 'core', p)
  })

export const gain = (n: number): Effect =>
  risk({ credit: true }, function* (g) {
    g.gain('corp', n)
  })

export const loss = (n: number): Effect =>
  risk({ credit: true }, function* (g) {
    g.gain('runner', -Math.min(g.runner.credits, n))
  })

export const selfTrash: Effect = risk({ selfTrash: true }, function* (g, p) {
  yield* g.trash(p)
})

export const chain = (...list: Effect[]): Effect =>
  risk(combined(list), function* (g, p) {
    for (const fx of list) yield* fx(g, p)
  })

export const when = (test: (g: Game, p: Piece) => boolean, fx: Effect): Effect =>
  orderAs((g, p) => {
    if (test(g, p)) return
    // Gaining credits or counters cannot change the attacked server.
    return test === attacked ? 'noTargets' : 'dormant'
  }, risk(conditional(fx, 'conditional'), function* (g, p) {
    if (test(g, p)) yield* fx(g, p)
  }))

export const mayDraw = (n = 1): Effect =>
  function* (g, p) {
    if (yield* g.yes('corp', `Draw ${n} card${n === 1 ? '' : 's'}?`, p, 'draw')) yield* g.draw('corp', n)
  }

export const payOr = (n: number, label: string, fx: Effect): Effect =>
  risk(conditional(fx, 'unless'), function* (g, p) {
    if (
      g.money('runner') >= n &&
      (yield* g.choose(
        'runner',
        p.card.title,
        [
          { value: 'pay', label: 'Pay ' + creditText(n), creditCost: n },
          { value: 'resolve', label, subEffect: fx.subEffect },
        ],
        p,
        'mode',
      )) === 0
    )
      yield* g.fund('runner', n)
    else yield* fx(g, p)
  })

export const payEnd = (n: number) => payOr(n, 'End the run', end)

export const spendOr = (label: string, fx: Effect): Effect =>
  risk(conditional(fx, 'unless'), function* (g, p) {
    if (
      g.runner.clicks &&
      (yield* g.choose(
        'runner',
        p.card.title,
        [
          { value: 'spend', label: 'Spend 1 click', clickCost: 1 },
          { value: 'resolve', label, subEffect: fx.subEffect },
        ],
        p,
        'mode',
      )) === 0
    )
      yield* click(g, p)
    else yield* fx(g, p)
  })

export const advanceable = (p: Piece) => is(p, 'agenda') || registry[p.id].advanceable

export const purge: Effect = function* (g) {
  for (const q of [...g.installed('corp'), ...g.installed('runner')])
    if (q.counters.virus) q.counters.virus = 0
  yield* g.emit('purge')
}

export const installFrom = (archives = false, free = false): Effect =>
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

export const eligible = (g: Game, type: string) => g.installed('runner').filter((q) => !type || is(q, type))

export const trash = (type = '', optional = false, filter = (_q: Piece) => true): Effect =>
  risk({ trash: true }, function* (g, p) {
    const q = yield* g.pick(
      'corp',
      'Trash an installed Runner card',
      eligible(g, type).filter(filter),
      optional,
      p,
      { purpose: 'trash' },
    )
    if (q) yield* g.trash(q)
  })

const specialist = (q: Piece) => ['fracter', 'killer', 'decoder'].some((t) => is(q, t))

export const trashNonSpecialist = trash('program', false, (q) => !specialist(q))

export const bounce: Effect = function* (g, p) {
  const q = yield* g.pick('corp', 'Return an installed card to the grip', g.installed('runner'), false, p)
  if (q) yield* g.uninstall(q, 'hand')
}

export const oncePass = (fx: Effect): Effect =>
  function* (g, p, t) {
    if (p === t) yield* fx(g, p)
  }

export const eSub = { label: 'End the run.', effect: end }

export const eSubs = (n: number) => Array.from({ length: n }, () => ({ ...eSub, native: false }))

export const trashHandFor = (label: string, fx: Effect): Effect =>
  risk(conditional(fx, 'conditional'), function* (g, p) {
    const q = yield* g.pick('corp', label, g.corp.hand, true, p, { purpose: 'trash' })
    if (q) {
      yield* g.trash(q, false)
      yield* fx(g, p)
    }
  })

export function breaker(
  type: string,
  breakCost: number | Value,
  breaks: number | Value,
  pumpCost: number | Value,
  pump: number,
): Definition {
  return { breaker: { type, breakCost, breaks, pumpCost, pump } }
}

export const firstFullBreak = (fx: Effect): Definition => {
  const fullBreak: Effect = function* (g, p) {
    p.marks.full = g.serial
    yield* fx(g, p)
  }
  fullBreak.order = fx.order
  return {
    when: { fullBreak: (g, p, t) => t === p && p.marks.full !== g.serial },
    on: { fullBreak },
  }
}

export const tokenPump = (type: 'virus' | 'power', n: number): Definition => ({
  install: orderAs('fixed', function* (g, p) {
    counter(p, type, n)
  }),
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

export const expel: Effect = function* (g, p) {
  for (const t of g.hosted(p)) yield* g.trash(t)
  g.removeFromGame(p, 'Removed ' + p.card.title + ' from the game')
}

export const expend = (fx: Effect): Definition => ({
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
              g.revealCards(side, [p])
              yield* g.trash(p, true)
              yield* fx(g, p)
            },
          },
        ]
      : [],
})

// CR 9.10.1. A run-long effect survives derezzing or blanking its
// source. Store bonuses on the affected copies, never on the source.
export function strengthen(g: Game, ice: Piece, n: number) {
  if (!duringRun(g)) return
  const flags = g.run!.flags
  const key = 'strength:' + ice.uid
  flags[key] = (flags[key] ?? 0) + n
}

export function grantSub(g: Game, ice: Piece, sub: { label: string; effect: Effect }) {
  if (!duringRun(g)) return
  const r = g.run!
  const extras = (r.gainedSubs ??= {})
  const list = (extras[ice.uid] ??= [])
  const gained = { ...sub, origin: 'run' as const, native: false }
  list.push(gained)
  if (r.phase === 'encounter-ice' && r.ice === ice && !ice.marks.suppressHost)
    r.subs.push({ ...gained, broken: false, fired: false })
}

export const upAll = (n: number): Effect =>
  function* (g) {
    for (const q of defenses(g)) strengthen(g, q, n)
  }

export const switchPump = (type: string, cost: number, n: number) => breaker(type, 0, 0, cost, n)

// Non-credit and mixed costs are deliberately paid one activation at a time.
export const customBreak =
  (
    type: string,
    n: number,
    enabled: (g: Game, p: Piece) => boolean,
    cost: number | string,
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
      g.run?.flags['noBreak' + p.uid] ||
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
    const otherCost = typeof cost === 'number' ? cost + '₡' : cost
    return options.map((count) => ({
      kind: 'ability',
      [choiceValue]: 'custom-break/' + count,
      card: p.uid,
      label: `Break ${!perSub && count > 1 ? 'up to ' : ''}${count} · ${
        perSub ? count + '₡ + ' : ''
      }${otherCost}`,
      creditCost: perSub ? count : typeof cost === 'number' ? cost : undefined,
      ...singleBreak(g, p, count, otherCost, pay, perSub),
    }))
  }

export const alternatives =
  (...fns: NonNullable<Definition['abilities']>[]): Definition['abilities'] =>
  (g, p, s, phase) =>
    fns.flatMap((f) => f(g, p, s, phase))

export const extraBreak = (g: Game, p: Piece, n: number, key: string) => g.money('runner', key, p) >= n

export const stealthPump =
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
        creditCost: 1,
        [choiceValue]: 'stealth',
        exec: function* () {
          yield* g.fund('runner', 1, 'stealth', p)
          g.boost(drain ? t! : p, drain ? -n : n)
        },
      },
    ]
  }
