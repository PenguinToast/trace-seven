import { canInstallAt, resolveTrace, type TraceOrigin } from './events.ts'
import { activated, needCounter } from '../../activated.ts'
import { needPayment, preventsDamageCost } from '../../requirements.ts'
import { runChoice } from '../../persistentChoices.ts'
import { breakLabel, breakTargetReason, customBreakFee, interfaceTerms, needIce, needIceType, needStrength, pumpTerms, type BreakCheck } from '../../breakRequirements.ts'
import { publicCondition } from '../../publicQuestion.ts'
import { payCredits, spendClicks, termsOffer } from '../../actionTerms.ts'
import { EncounterRow, namedSub } from '../../encounterSubs.ts'
import { reply, ask, mechanic } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, creditMessage, joinMessages, labeled, msg, type Message } from '../../messages.ts'
import { choiceLabel, counterStrength, type StealthChange, type PumpCounter } from '../../gameplayMessages.ts'
import { def, canAdvance, icePosition, hasPrintedType as is } from '../../pieces.ts'
import { combined, conditional, plainStop, risk } from '../../encounterData.ts'
import { Piece, choiceValue, combineAbilities, duringRun, includesBreakFees, orderAs, registry, wrapEffect } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, TraceRule, Value } from '../../api.ts'
import { boostWithCounter, singleBreak, type PerSubCost } from '../../breakers.ts'
import { turnLimit } from '../../turnLimits.ts'

export { is }

// Central or set-aside ice is encountered as a temporary rezzed copy.
// Its public handle identifies this encounter, never the hidden card.
// Use a new slot each time so run-long effects cannot cross copies.
export function encounterOnAccess(g: Game, p: Piece) {
  const temporary = p.zone !== 'installed'
  const ice = new Piece({
    ...p, server: g.run?.server ?? 'rd',
    ...(temporary && { zone: 'encounter', uid: 'encounter-' + g.serial + '-' + (g.flags.encounters ?? 0) }),
  }, 'rezzed')
  return g.encounterIce(ice)
}

// Keep a printed arrow's interruption with its effect. The declaration
// outlives an individual call, including when another ice copies the arrow.
export function arrow(effect: Effect, during: NonNullable<Effect['during']>) {
  return Object.assign(wrapEffect(effect), { during })
}

export const attacked = publicCondition((g: Game, p: Piece) => duringRun(g) && p.server === g.run!.server)

// CR 1.16.1. Optional prevention cannot interrupt payment. A mandatory
// prevention effect or insufficient cards in the grip rules out that cost.
// Earlier pools keep their original offers when restoring a decision.
export const canPayIceDamage = (g: Game, n: number, type: 'net' | 'core') =>
  g.cardPoolVersion < 6 || g.runner.hand.length >= n && !preventsDamageCost(g, type)

export const threat = (g: Game) => Math.max(g.corp.points, g.runner.points)

// Virtual counters contribute to values, but cannot be spent or removed.
export const adv = (p: Piece, g?: Game) =>
  (p.counters.advancement ?? 0) + (g && p.card.type === 'ice' ? g.mod('virtualAdvancements', p, 'corp') : 0)

export function advanceToDiscount(amount: number): Definition {
  return { advanceable: true, ai: { rezPerAdvancement: amount }, cost: (g, p) => -amount * adv(p, g) }
}

export const defenses = (g: Game) => g.servers.flatMap((s) => s.ice)

// CR 8.5.14. A relative install needs the firing ice's position. An empty
// optional pick skips the question and leaves a decline on older open saves.
export function pickInwardIce({ g, p }: CardContext, from: 'hq' | 'hqArchives', subtype?: string) {
  const slot = icePosition(g, p)
  const cards = from === 'hq' ? g.corp.hand : g.corp.hand.concat(g.corp.discard)
  const eligible = slot ? cards.filter(q => q.card.type === 'ice' && (!subtype || g.subtype(q, subtype)) &&
    canInstallAt(g, q, slot.site.id, Infinity)) : []
  return g.pick('corp', msg('Install ice inward from {0} for free?', cardName(p)), eligible, true, p, {
    installDiscount: Infinity, server: slot?.site.id, inwardFrom: p.uid,
    // With no targets, a restored pick cannot infer the source zone.
    declineLabel: eligible.length ? undefined : msg('Decline'),
  })
}

export function* installInward({ g, p }: CardContext, ice: Piece): Flow {
  const slot = icePosition(g, p)
  if (slot) yield* g.install(ice, slot.site.id, Infinity, slot.index)
}

// A subtype granted by Panchatantra or copied by Loki need not appear on
// any installed ice. Check the current card, including changes and losses.
export function iceSubtypes(g: Game, ice: Piece) {
  const types = new Set(['barrier', 'sentry', 'code gate'])
  // Mother Goddess can also see the subtypes of other rezzed ice.
  for (const q of [ice, ...defenses(g).filter(q => q !== ice && q.rezzed)]) {
    for (const type of q.card.subtypes) types.add(type)
    for (const key of Object.keys(q.marks))
      if (key.startsWith('gained:')) types.add(key.slice(7))
  }
  if (g.run) for (const [prefix, marks] of [['runType:', g.run.flags], ['type:', g.run.boosts]] as const) {
    for (const key of Object.keys(marks))
      if (key.startsWith(prefix)) types.add(key.slice(prefix.length, key.indexOf(':', prefix.length)))
  }
  return [...types].filter(type => g.subtype(ice, type))
}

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
    g.logBoard([first, second].map(q => ({ kind: 'move', uid: q.uid, ...(q.host && { host: q.host.uid }) })),
      L.runner(L.msg('Runner swaps hosted ice'), ...g.attribution()))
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
  g.report({ kind: 'iceSwap', side, first: first.uid, second: second.uid }, L.line(side, 'ice', where, ...g.attribution()))
}

export function counter(p: Piece, type: string, n: number) {
  if (p.zone === 'discard') return
  p.counters[type] = Math.max(0, (p.counters[type] ?? 0) + n)
}

export const end: Effect = risk(plainStop, function* (g) {
  g.endRun()
})

export const lockAccess: Effect = risk({ noSteal: true }, function* (g, p) {
  if (!g.run) return
  g.run.flags.noSteal = 1
  g.run.flags.noTrash = 1
  g.run.accessLock = p.id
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

export const runnerGain = (n: number): Effect =>
  risk({ safeToFire: true, runnerGain: n }, function* (g) { g.gain('runner', n) })

export const loss = (n: number): Effect =>
  risk({ credit: true, creditLoss: n }, function* (g) {
    g.gain('runner', -Math.min(g.runner.credits, n))
  })

export const selfTrash: Effect = risk({ selfTrash: true, safeToFire: true }, function* (g, p) {
  yield* g.trash(p)
})

type IceSource = CardContext

// An immediate gain cannot open a reaction window. The second effect
// owns any choices and never needs to remember that the gain happened.
export function gainThen(amount: number, effect: Effect): Effect {
  return risk(combined([gain(amount), effect]), wrapEffect(effect, function* (g, p) {
    g.gain('corp', amount)
    return yield* effect(g, p)
  }))
}

export const loseClickAndCredit = risk({ credit: true, creditLoss: 1 }, function* (g, p) {
  if (g.runner.clicks > 0) g.changeClicks('runner', -1, p)
  g.gain('runner', -Math.min(g.runner.credits, 1))
})

export function when(test: (g: Game, p: Piece) => boolean, fx: Effect): Effect {
  return orderAs((g, p) => {
    if (test(g, p)) return
    // Gaining credits or counters cannot change the attacked server.
    return test === attacked ? 'noTargets' : 'dormant'
  }, risk(conditional(fx, 'conditional'), wrapEffect(fx, function* (g, p) {
    if (test(g, p)) return yield* fx(g, p)
  })))
}

export const mayDraw = (n = 1): Effect =>
  function* (g, p) {
    return yield* sharedMayDrawResolveConfirm({ g, p, n })
  }

export const advanceable = canAdvance

export { purge } from '../../purge.ts'

export const installFrom = (archives = false, free = false): Effect =>
  risk({ installFrom: archives ? 'hqArchives' : 'hq' }, function* (g, p) {
    return yield* sharedInstallFromResolveTarget({ g, p, archives, free })
  })

export const eligible = (g: Game, type: string) => g.installed('runner').filter((q) => !type || is(q, type))

// Optionality and target eligibility are printed text. A save only
// identifies the printed choice and the ice that is actually firing.
type TrashTarget = 'resource' | 'icebreaker' | 'any' | 'program' | 'hardware' | 'non-specialist' | 'resource-or-hardware' | 'trojan'
function trashChoice(cardType: TrashTarget, optional = false) {
  const target = ask({ choose: 'trash-runner-card', mechanic: 'ice', cardType },
    ({ g, p }: CardContext) => g.pick(
      'corp',
      msg('Trash an installed Runner card'),
      cardType === 'non-specialist' ? eligible(g, 'program').filter(q => !specialist(q))
        : cardType === 'resource-or-hardware' ? eligible(g, '').filter(q => is(q, 'resource') || is(q, 'hardware'))
          : eligible(g, cardType === 'any' ? '' : cardType),
      optional, p, { purpose: 'trash' },
    ),
    function* ({ g }, q): Flow {
      if (q) yield* g.trash(q)
    })
  return arrow(risk({ trash: true }, (g, p) => target({ g, p })), (child, source) =>
    child.trash || child.choice === 'trash-runner-card' && child.position.choice.mechanic === 'ice' &&
      child.position.choice.cardType === cardType && child.selection.p === source)
}

export const trash = trashChoice('any')
export const trashResource = trashChoice('resource')
export const trashBreaker = trashChoice('icebreaker')
export const trashProgram = trashChoice('program')
export const trashHardware = trashChoice('hardware')
export const trashResourceOrHardware = trashChoice('resource-or-hardware')
export const trashNonSpecialist = trashChoice('non-specialist')
export const mayTrashTrojan = trashChoice('trojan', true)

const penalties = {
  end: { label: msg('End the run'), effect: end },
  tag: { label: msg('Take 1 tag'), effect: tag() },
  net1: { label: msg('Suffer 1 net damage'), effect: net(1) },
  net2: { label: msg('Suffer 2 net damage'), effect: net(2) },
  trashProgram: { label: msg('Let the Corp trash a program'), effect: trashProgram },
}
type Penalty = keyof typeof penalties
type CreditToll = IceSource & { n: number }

// Only the quoted price follows the player across a rules update. Identify
// the printed arrow independently of the piece that is currently firing it.
export function payOr(card: string, ordinal: number, n: number, penalty: Penalty): Effect {
  const { effect, label } = penalties[penalty]
  const toll = ask({ card, choose: 'pay-ice-toll', ordinal },
    ({ g, p, n }: CreditToll) => g.choose('runner', cardName(p), [
      { value: 'pay', ...payCredits(n), creditCost: n },
      { value: 'resolve', ...labeled(label), subEffect: effect.subEffect },
    ], p, 'mode'),
    function* ({ g, p, n }, choice): Flow {
      if (!choice) return yield* g.fund('runner', n)
      return yield* effect(g, p)
    })
  return arrow(risk(conditional(effect, 'unless'), function* (g, p) {
    if (g.money('runner') < n) return yield* effect(g, p)
    return yield* toll({ g, p, n })
  }), (child, ice) => {
    if (child.choice === 'pay-ice-toll')
      return child.position.choice.ordinal === ordinal && child.selection.p === ice
    return child.paying || (effect.during ? effect.during(child, ice) : child.damage || child.tag)
  })
}

export const payEnd = (card: string, ordinal: number, n: number) => payOr(card, ordinal, n, 'end')

export function spendOr(card: string, penalty: Penalty, clickCost = 1): Effect {
  const { effect, label } = penalties[penalty]
  const toll = ask({ card, choose: 'spend-clicks-on-ice' },
    ({ g, p }: IceSource) => g.choose('runner', cardName(p), [
      { value: 'spend', ...spendClicks(clickCost) },
      { value: 'resolve', ...labeled(label), subEffect: effect.subEffect },
    ], p, 'mode'),
    function* ({ g, p }, choice): Flow {
      if (choice) return yield* effect(g, p)
      g.spendClicks('runner', clickCost, p)
    })
  return risk(conditional(effect, 'unless'), function* (g, p) {
    if (g.runner.clicks < clickCost) return yield* effect(g, p)
    return yield* toll({ g, p })
  })
}

const specialist = (q: Piece) => ['fracter', 'killer', 'decoder'].some((t) => is(q, t))

export const bounce = risk({ returnToGrip: true }, function* (g, p) {
  return yield* sharedBounceResolveTarget({ g, p })
})

export const oncePass = (fx: Effect): Effect =>
  function* (g, p, t) {
    if (p === t) yield* fx(g, p)
  }

const endInstruction = { ...labeled(msg('End the run.')), effect: end, native: false }
export const eSub = namedSub(['granted', 'end-run'], { ...endInstruction, origin: 'run' })
const variableEnd = namedSub(['variable', 'end-run'], endInstruction)

export const eSubs = (n: number) => Array.from({ length: n }, () => variableEnd)

type TrashCost = IceSource & { print: string }
const trashCost = mechanic('ice-trash-cost', ({ g, p, print }: TrashCost) => registry[print].trashHQ!(g, p), child => child.trash)

export function trashHandFor(print: TrashCost['print'], prompt: Message): Effect {
  const trashCard = reply(function* (data: IceSource, q?: Piece): Flow {
    if (q) return yield* trashCost.resolve({ ...data, print }, data.g.trash(q, false))
  })
  const choose = ask({ card: print, choose: 'trash-from-hq' }, ({ g, p }: IceSource) =>
    g.pick('corp', prompt, g.corp.hand, true, p, { purpose: 'trash' }), trashCard)
  return arrow((g, p) => choose({ g, p }), (child, ice) => child.selection.p === ice &&
    (child.choice === 'trash-from-hq' ||
      child.mechanic === 'ice-trash-cost' && Reflect.get(child.selection, 'print') === print))
}

export function breaker(
  type: string,
  breakCost: number | Value,
  breaks: number,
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
    turnLimits: [turnLimit(label, 'full')],
    when: { fullBreak: (g, p, t) => t === p && p.marks.full !== g.serial },
    on: { fullBreak },
  }
}

export const firstFullBreakRefund = (n: number): Definition => ({
  runnerPayoff: { credits: n > 0 },
  ...firstFullBreak('Refund', orderAs('fixed', function* (g, p) { g.gain('runner', n, p, 'refund') })),
})

const counterPumpTerms = (type: PumpCounter) => ({ effect: msg('+{0} strength', counterStrength), cost: L.counter(1, type) })

export const tokenPump = (type: PumpCounter, n: number): Definition => ({
  install: orderAs('fixed', function* (g, p) {
    g.loadCounters(p, type, n, 'install')
  }),
  abilities: activated({
    side: 'runner', kind: 'pump', publicTerms: pumpTerms(counterPumpTerms(type)), need: (_g, p) => needCounter(p, type),
  }, (g, p, _side, phase) =>
    phase === 'encounter-ice' || phase === 'outside-pump'
      ? [
          {
            kind: 'ability',
            card: p.uid,
            ...choiceLabel({ kind: 'counterPump', type }),
            terms: counterPumpTerms(type),
            dynamic: 'pump',
            exec: function* () {
              boostWithCounter(g, p, type)
            },
          },
        ]
      : []),
})

export const expel: Effect = function* (g, p) {
  return yield* expelHosted({ g, p, hosted: g.hosted(p) })
}

type Expel = { g: Game; p: Piece; hosted: Piece[] }
const expulsion = mechanic('expel', expelHosted, child => child.trash)
function* expelHosted(data: Expel): Flow {
  const { g, p, hosted } = data
  const t = hosted.shift()
  if (t) return yield* expulsion.resolve(data, g.trash(t))
  g.removeFromGame(p, L.event(L.text('Removed {card} from the game', { card: L.card(p) })))
}

// CR 9.10.1. A run-long effect survives derezzing or blanking its
// source. Store bonuses on the affected copies, never on the source.
export function changeRunStrength(g: Game, source: Piece, ice: Piece, n: number) {
  if (!duringRun(g) || n < 0 && ice.rezzed && def(ice).cannotLower) return
  const flags = g.run!.flags
  const key = 'strength:' + ice.uid
  flags[key] = (flags[key] ?? 0) + n
  runChoice(g, source, { card: ice, rule: n < 0 ? 'weaken' : 'strengthen', amount: n })
}

export function grantSub(g: Game, ice: Piece, gained: typeof eSub) {
  if (!duringRun(g)) return
  const r = g.run!
  const extras = (r.gainedSubs ??= {})
  const list = (extras[ice.uid] ??= [])
  list.push(gained)
  if (r.phase === 'encounter-ice' && r.ice === ice && !ice.marks.suppressHost)
    r.subs.push(new EncounterRow(gained))
}

export const upAll = (n: number): Effect =>
  function* (g, p) {
    for (const q of defenses(g)) changeRunStrength(g, p, q, n)
  }

export const switchPump = (type: string, cost: number, n: number) => breaker(type, 0, 0, cost, n)

// Non-credit and mixed costs are deliberately paid one activation at a time.
export function customBreak(
  ice: string | BreakCheck, n: number, checks: BreakCheck | { need: BreakCheck; cost?: BreakCheck },
  cost: number | Message, pay: Effect | PerSubCost | { stealth: number }, fixedBatch = false,
): NonNullable<Definition['abilities']> {
  const perSub = typeof pay === 'string'
  const otherCost = breakCostLabel(cost)
  const type = typeof ice === 'string' ? ice : ''
  const target = typeof ice === 'string' ? { type } : ice
  const { need, cost: payable } = typeof checks === 'function' ? { need: undefined, cost: checks } : checks
  const fees = (g: Game, p: Piece) => {
    const fee = g.quotesBreakFees ? customBreakFee(g, p) : g.mod('breakFee', p)
    return typeof pay === 'object' && g.quotesBreakFees
      ? { fee: 0, stealth: pay.stealth + fee } : { fee, stealth: 0 }
  }
  const terms = (p: Piece, { fee, stealth }: ReturnType<typeof fees>, count?: number) => interfaceTerms(p, type,
    (perSub || fixedBatch) && count ? msg('Break {0}', count) : breakLabel(count ?? n),
    stealth ? L.credits(stealth, true)
      : perSub ? msg('{0}₡ + {1}', count ? count + fee : 'X', otherCost)
      : fee ? msg('{0}₡ + {1}', fee, otherCost) : otherCost,
  )
  return activated({
    side: 'runner', kind: 'break', publicTerms: (g, p) => terms(p, fees(g, p)),
    need: (g, p, _side, phase) => breakTargetReason(g, p, target, phase) ?? need?.(g, p),
    breakCost: (g, p) => {
      const { fee, stealth } = fees(g, p)
      if (stealth) return needPayment(g, 'runner', stealth, 'stealth', p) ?? needStrength(g, p)
      return payable?.(g, p) ?? needStrength(g, p) ?? ((perSub || fee)
        ? needPayment(g, 'runner', (perSub ? 1 : typeof cost === 'number' ? cost : 0) + fee, 'ability', p)
        : undefined)
    },
  }, (g, p) => {
    const r = g.run!, t = r.ice!
    const charges = fees(g, p), { fee, stealth } = charges
    const max = Math.min(
      n,
      g.breakLimit(t, p),
      r.subs.filter((s) => !s.broken && !s.fired).length,
      perSub ? g.money('runner', 'ability', p) - fee : Infinity,
    )
    if (!max) return []
    const options = perSub ? Array.from({ length: max }, (_, i) => i + 1) : [max]
    return options.map((count) => {
      const offer = terms(p, charges, count)
      const payment = typeof pay !== 'object' ? pay
        : () => g.fund('runner', stealth || pay.stealth, { purpose: 'stealth', target: p })
      return {
        kind: 'ability',
        [choiceValue]: 'custom-break/' + count,
        card: p.uid,
        ...labeled(joinMessages([offer.effect, offer.cost!])),
        terms: offer,
        creditCost: stealth || (perSub ? count + fee : typeof cost === 'number' ? cost + fee
          : g.quotesBreakFees && fee ? fee : undefined),
        [includesBreakFees]: g.quotesBreakFees,
        ...singleBreak(g, p, count, stealth ? offer.cost! : otherCost, payment, fixedBatch, fee, stealth),
      }
    })
  })
}

function breakCostLabel(cost: number | Message) {
  return typeof cost === 'number' ? msg('{0}₡', cost) : cost
}

export { combineAbilities as alternatives }

export const extraBreak = (g: Game, p: Piece, n: number, key: string) => g.money('runner', key, p) >= n

export const weakenIceOffer = (amount: number, cost: Message) =>
  termsOffer({ effect: msg('This ice gets −{0} strength this encounter', amount), cue: 'weaken', cost })

export function stealthPump(type: string, change: StealthChange, extra?: Definition['abilities']) {
  const cost = creditMessage(1, 'stealth')
  const weaken = change < 0 ? weakenIceOffer(-change, cost) : undefined
  const terms = weaken?.terms ?? { effect: msg('+{0} strength', change), cost }
  const pump = activated({
    side: 'runner', kind: 'pump', publicTerms: weaken ? () => terms : pumpTerms(terms),
    need: (g, p, _side, phase) => (change < 0 ? needIce(g, phase) ?? needIceType(g, type) : undefined)
      ?? (extraBreak(g, p, 1, 'stealth') ? undefined : msg('Requires a stealth credit.')),
  }, (g, p, _side, phase) => {
    if (phase !== 'encounter-ice' && phase !== 'outside-pump') return []
    const t = g.run?.ice
    return [
      {
        kind: 'ability',
        ...choiceLabel({ kind: 'stealth', change }),
        ...weaken,
        terms,
        dynamic: 'pump',
        creditCost: 1,
        [choiceValue]: 'stealth',
        exec: function* () {
          return yield* stealthBoost.resolve({ g, target: change < 0 ? t! : p, change },
            g.fund('runner', 1, { purpose: 'stealth', target: p }))
        },
      },
    ]
  })
  return { stealthCost: true, abilities: extra ? combineAbilities(pump, extra) : pump } as const
}

const sharedMayDrawResolveConfirm = ask({ choose: 'draw', mechanic: 'ice' },
  ({ g, p, n }: { g: Game; p: Piece; n: number }) => g.yes('corp', n === 1 ? msg('Draw {0} card?', n) : msg('Draw {0} cards?', n), p, 'draw'),
  function* ({ g, n }, answer): Flow {
    if (answer) yield* g.draw('corp', n)
  })

const sharedInstallFromResolveTarget = ask({ choose: 'install-corp-card' },
  ({ g, p, archives, free }: IceSource & { archives: boolean; free: boolean }) => g.pick(
    'corp',
    msg('Install a card'),
    (archives ? [...g.corp.hand, ...g.corp.discard] : g.corp.hand).filter(c =>
      g.canInstall(c, !free ? 0 : g.cardPoolVersion >= 6 ? Infinity : 999)),
    true,
    p,
    { installDiscount: free ? 999 : 0 },
  ),
  function* ({ g, free }, q): Flow {
    if (q) yield* g.install(q, undefined, free ? Infinity : 0)
  })

const sharedBounceResolveTarget = ask({ choose: 'return-to-grip' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Return an installed card to the grip'), g.installed('runner'), false, p),
  function* ({ g }, q): Flow {
    if (q) yield* g.uninstall(q, 'hand')
  })

// A separate encounter bonus does not inherit the printed pump duration
// of its target. Hardware extending all boosts still applies.
export function encounterBonus(g: Game, target: Piece, amount: number) {
  if (amount > 0 && g.mod('turnPump', target)) g.boost(target, amount)
  else g.run!.boosts[target.uid] = (g.run!.boosts[target.uid] || 0) + amount
}

const stealthBoost = mechanic('stealth-boost', function* ({ g, target, change }: { g: Game; target: Piece; change: StealthChange }): Flow {
    g.boost(target, change)
  }, child => child.paying)

export const trace = (origin: Extract<TraceOrigin, { arrow: number }>, base: number | ((g: Game, p: Piece) => number), rule: TraceRule) =>
  arrow(risk(conditional(rule.success, 'conditional'), resolveTrace(origin, base)), (child, ice) => {
    if (child.mechanic === 'trace-bonus' || child.mechanic === 'trace-effects' || child.mechanic === 'trace' || child.choice === 'bid' && child.position.choice.contest === 'trace') {
      const saved = Reflect.get(child.selection, 'origin')
      return saved?.print === origin.print && saved.arrow === origin.arrow && child.selection.p === ice
    }
    return rule.success.during?.(child, ice) ?? child.ability
  })
