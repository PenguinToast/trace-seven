import type { Side } from '../../../types.ts'
import { after, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, creditMessage, joinMessages, labeled, msg, type Message } from '../../messages.ts'
import { choiceLabel, type StealthChange, type PumpCounter } from '../../gameplayMessages.ts'
import { hasPrintedType as is } from '../../pieces.ts'
import { combined, conditional, risk } from '../../encounterData.ts'
import { choiceValue, duringRun, orderAs, registry } from '../../api.ts'
import type { Definition, Effect, Flow, Game, Piece, Value } from '../../api.ts'
import { singleBreak, type PerSubCost } from '../../breakers.ts'
import { turnLimit } from '../../turnLimits.ts'

export { is }

export const attacked = (g: Game, p: Piece) => duringRun(g) && p.server === g.run!.server

export const threat = (g: Game) => Math.max(g.corp.points, g.runner.points)

export const adv = (p: Piece) => p.counters.advancement ?? 0

export const defenses = (g: Game) => g.servers.flatMap((s) => s.ice)

// The effect chooses legal partners. Exchange their slots, leaving counters
// and attachments on the pieces. Only server ice has two public board slots.
export function swapIce(g: Game, first: Piece, second: Piece, side: 'runner' | 'corp') {
  const slot = (p: Piece) => {
    const site = p.host ? undefined : g.servers.find(s => s.id === p.server)!
    const row = site ? site.ice : g.corp.other
    return { site, row, index: row.indexOf(p) }
  }
  const a = slot(first), b = slot(second)
  a.row[a.index] = second
  b.row[b.index] = first
  const host = first.host
  first.host = second.host
  second.host = host
  first.server = b.site?.id
  second.server = a.site?.id
  if (!a.site || !b.site) {
    g.log(L.runner(L.msg('Runner swaps hosted ice')))
    return
  }
  const r = g.run
  if (r?.phase === 'encounter-ice' && !r.flags.forcedDepth && (r.ice === first || r.ice === second)) {
    r.server = r.ice.server!
    r.position = 1 + (r.ice === first ? b.index : a.index)
    r.flags.followsIce = 1
  }
  const server = L.server(a.site)
  const where = a.site === b.site
    ? L.text(side === 'runner' ? 'Runner swaps ice on {server}' : 'Corp swaps ice on {server}', { server })
    : L.text(side === 'runner' ? 'Runner swaps ice between {server} and {server2}' : 'Corp swaps ice between {server} and {server2}',
      { server, server2: L.server(b.site) })
  g.report({ kind: 'iceSwap', side, first: first.uid, second: second.uid }, L.line(side, 'ice', where))
}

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

export const click: Effect = function* (g, p) {
  if (g.runner.clicks > 0) g.changeClicks('runner', -1, p)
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

// Keep each nested instruction reachable through its owning printed rule.
// A paused instruction can then refer to it by card and role, including
// when the card has left play during a cost or the first half of a chain.
type Consequence = { g: Game; p: Piece; fx: Effect }
const resolveConsequence = after('ice', 'consequence', function* ({ g, p, fx }: Consequence): Flow {
  return yield* fx(g, p)
})

export const chain = (first: Effect, second: Effect): Effect =>
  Object.assign(risk(combined([first, second]), function* (g, p) {
    return yield* follow(first(g, p), resolveConsequence, { g, p, fx: second })
  }), { first, second })

export const when = (test: (g: Game, p: Piece) => boolean, fx: Effect): Effect =>
  Object.assign(orderAs((g, p) => {
    if (test(g, p)) return
    // Gaining credits or counters cannot change the attacked server.
    return test === attacked ? 'noTargets' : 'dormant'
  }, risk(conditional(fx, 'conditional'), function* (g, p) {
    if (test(g, p)) return yield* fx(g, p)
  })), { consequence: fx })

export const mayDraw = (n = 1): Effect =>
  function* (g, p) {
    return yield* follow(g.yes('corp', n === 1 ? msg('Draw {0} card?', n) : msg('Draw {0} cards?', n), p, 'draw'), sharedMayDrawResolveAfterYes, { g, n })
  }

export const payOr = (n: number, label: string, fx: Effect): Effect =>
  Object.assign(risk(conditional(fx, 'unless'), function* (g, p) {
    if (g.money('runner') < n) return yield* fx(g, p)
    const choice = g.choose('runner', cardName(p.card.title), [
      { value: 'pay', ...labeled(msg('Pay {0}', creditMessage(n))), creditCost: n },
      { value: 'resolve', ...labeled(msg(label)), subEffect: fx.subEffect },
    ], p, 'mode')
    return yield* follow(choice, payOrResolve, { g, p, fx, n })
  }), { consequence: fx })

const payOrResolve = after('ice', 'payOr', function* ({ g, p, fx, n }: Consequence & { n: number }, choice: number): Flow {
  if (!choice) return yield* g.fund('runner', n)
  return yield* fx(g, p)
})

export const payEnd = (n: number) => payOr(n, 'End the run', end)

export const spendOr = (label: string, fx: Effect): Effect =>
  Object.assign(risk(conditional(fx, 'unless'), function* (g, p) {
    if (!g.runner.clicks) return yield* fx(g, p)
    const choice = g.choose('runner', cardName(p.card.title), [
      { value: 'spend', ...labeled(msg('Spend 1 click')), clickCost: 1 },
      { value: 'resolve', ...labeled(msg(label)), subEffect: fx.subEffect },
    ], p, 'mode')
    return yield* follow(choice, spendOrResolve, { g, p, fx })
  }), { consequence: fx })

const spendOrResolve = after('ice', 'spendOr', function* ({ g, p, fx }: Consequence, choice: number): Flow {
  if (choice) return yield* fx(g, p)
  g.spendClicks('runner', 1, p)
})

export const advanceable = (p: Piece) => is(p, 'agenda') || registry[p.id].advanceable

export { purge } from '../../purge.ts'

export const installFrom = (archives = false, free = false): Effect =>
  function* (g, p) {
    const options = archives ? [...g.corp.hand, ...g.corp.discard] : g.corp.hand
    return yield* follow(g.pick(
      'corp',
      msg('Install a card'),
      options.filter((c) => g.canInstall(c, free ? 999 : 0)),
      true,
      p,
      { installDiscount: free ? 999 : 0 },
    ), sharedInstallFromResolveAfterPick, { g, free })
  }

export const eligible = (g: Game, type: string) => g.installed('runner').filter((q) => !type || is(q, type))

export const trash = (type = '', optional = false, filter = (_q: Piece) => true): Effect =>
  risk({ trash: true }, function* (g, p) {
    return yield* follow(g.pick(
      'corp',
      msg('Trash an installed Runner card'),
      eligible(g, type).filter(filter),
      optional,
      p,
      { purpose: 'trash' },
    ), sharedTrashResolveAfterPick, { g })
  })

const specialist = (q: Piece) => ['fracter', 'killer', 'decoder'].some((t) => is(q, t))

export const trashNonSpecialist = trash('program', false, (q) => !specialist(q))

export const bounce: Effect = function* (g, p) {
  return yield* follow(g.pick('corp', msg('Return an installed card to the grip'), g.installed('runner'), false, p), sharedBounceResolveAfterPick, { g })
}

export const oncePass = (fx: Effect): Effect =>
  function* (g, p, t) {
    if (p === t) yield* fx(g, p)
  }

export const eSub = { ...labeled(msg('End the run.')), effect: end }

export const eSubs = (n: number) => Array.from({ length: n }, () => ({ ...eSub, native: false }))

export const trashHandFor = (label: Message, fx: Effect): Effect =>
  Object.assign(risk(conditional(fx, 'conditional'), function* (g, p) {
    return yield* follow(g.pick('corp', label, g.corp.hand, true, p, { purpose: 'trash' }), sharedTrashHandForResolveAfterPick, { g, p, fx })
  }), { consequence: fx })

export function breaker(
  type: string,
  breakCost: number | Value,
  breaks: number | Value,
  pumpCost: number | Value,
  pump: number,
): Definition {
  return { breaker: { type, breakCost, breaks, pumpCost, pump } }
}

export const firstFullBreak = (label: string, fx: Effect): Definition => {
  const fullBreak: Effect = function* (g, p) {
    p.marks.full = g.serial
    yield* fx(g, p)
  }
  fullBreak.order = fx.order
  return {
    turnLimits: [turnLimit(label, (g, p) => p.marks.full === g.serial)],
    when: { fullBreak: (g, p, t) => t === p && p.marks.full !== g.serial },
    on: { fullBreak },
  }
}

export const tokenPump = (type: PumpCounter, n: number): Definition => ({
  install: orderAs('fixed', function* (g, p) {
    counter(p, type, n)
  }),
  abilities: (g, p, side, phase) =>
    side === 'runner' && (phase === 'encounter-ice' || phase === 'outside-pump') && p.counters[type] > 0
      ? [
          {
            kind: 'ability',
            card: p.uid,
            ...choiceLabel({ kind: 'counterPump', type }),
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
  return yield* expelHosted({ g, p, hosted: g.hosted(p) })
}

type Expel = { g: Game; p: Piece; hosted: Piece[] }
const afterExpelTrash = after('expel', 'trashHosted', expelHosted)
function* expelHosted(data: Expel): Flow {
  const { g, p, hosted } = data
  const t = hosted.shift()
  if (t) return yield* follow(g.trash(t), afterExpelTrash, data)
  g.removeFromGame(p, L.event(L.text('Removed {card} from the game', { card: L.card(p.card.title) })))
}

export const expend = (fx: Effect): Definition => {
  const handAbilities: NonNullable<Definition['handAbilities']> = (g, p, side) =>
    side === 'corp' && g.money(side) >= 1
      ? [
          {
            kind: 'expend',
            card: p.uid,
            id: p.id,
            ...labeled(msg('Expend {0} for 1 credit', cardName(p.card.title))),
            exec: function* () {
              return yield* follow(g.fund(side, 1, { clicks: 1, reason: 'expend' }), expendHandAbilitiesExecAfterFund, { g, p, side, fx })
            },
          },
        ]
      : []
  return { handAbilities: Object.assign(handAbilities, { consequence: fx }) }
}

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
    cost: number | string | Message,
    pay: Effect | PerSubCost,
  ): NonNullable<Definition['abilities']> =>
  (g, p, side, phase) => {
    const perSub = typeof pay === 'string'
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
    const otherCost = typeof cost === 'number' ? msg('{0}₡', cost) : typeof cost === 'string' ? msg(cost) : cost
    return options.map((count) => ({
      kind: 'ability',
      [choiceValue]: 'custom-break/' + count,
      card: p.uid,
      ...labeled(joinMessages([
        !perSub && count > 1 ? msg('Break up to {0}', count) : msg('Break {0}', count),
        perSub ? msg('{0}₡ + {1}', count, otherCost) : otherCost,
      ])),
      creditCost: perSub ? count : typeof cost === 'number' ? cost : undefined,
      ...singleBreak(g, p, count, otherCost, pay),
    }))
  }

export const alternatives =
  (...fns: NonNullable<Definition['abilities']>[]): Definition['abilities'] =>
  (g, p, s, phase) =>
    fns.flatMap((f) => f(g, p, s, phase))

export const extraBreak = (g: Game, p: Piece, n: number, key: string) => g.money('runner', key, p) >= n

export const stealthPump =
  (type: string, change: StealthChange): Definition['abilities'] =>
  (g, p, side, phase) => {
    const t = g.run?.ice
    if (
      side !== 'runner' ||
      (phase !== 'encounter-ice' && phase !== 'outside-pump') ||
      !extraBreak(g, p, 1, 'stealth')
    )
      return []
    if (change < 0 && (phase !== 'encounter-ice' || !t || !g.subtype(t, type))) return []
    return [
      {
        kind: 'ability',
        ...choiceLabel({ kind: 'stealth', change }),
        dynamic: 'pump',
        creditCost: 1,
        [choiceValue]: 'stealth',
        exec: function* () {
          return yield* follow(g.fund('runner', 1, { purpose: 'stealth', target: p }), stealthPumpExecAfterFund, { g, p, change, t })
        },
      },
    ]
  }

const sharedMayDrawResolveAfterYes = after('ice-may-draw', 'resolve-after-yes',
  function* ({ g, n }: { g: Game; n: number }, answer: boolean): Flow {
    if (answer) yield* g.draw('corp', n)
  })

const sharedInstallFromResolveAfterPick = after('shared-installFrom', 'resolve-after-pick',
  function* ({ g, free }: { g: Game; free: boolean }, q: Piece | undefined): Flow {
    if (q) yield* g.install(q, undefined, free ? 999 : 0)
  })

const sharedTrashResolveAfterPick = after('shared-trash', 'resolve-after-pick',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) yield* g.trash(q)
  })

const sharedBounceResolveAfterPick = after('shared-bounce', 'resolve-after-pick',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) yield* g.uninstall(q, 'hand')
  })

const sharedTrashHandForResolveAfterPick = after('shared-trashHandFor', 'resolve-after-pick',
  function* ({ g, p, fx }: { g: Game; p: Piece; fx: Effect }, q: Piece | undefined): Flow {
    if (q) {
      return yield* follow(g.trash(q, false), resolveConsequence, { g, p, fx })
    }
  })

const expendHandAbilitiesExecAfterFund = after('expend', 'hand-abilities-exec-after-fund',
  function* ({ g, p, side, fx }: { g: Game; p: Piece; side: Side; fx: Effect }): Flow {
    g.revealCards(side, [p])
    return yield* follow(g.trash(p, true), resolveConsequence, { g, p, fx })
  })

const stealthPumpExecAfterFund = after('stealthPump', 'exec-after-fund',
  function* ({ g, p, change, t }: { g: Game; p: Piece; change: 2 | 3 | -3; t: Piece | undefined }): Flow {
    g.boost(change < 0 ? t! : p, change)
  })
