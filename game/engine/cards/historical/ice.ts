import { isTagged, tagCount } from '../../requirements.ts'
import { viruses, useVirus } from '../shared/viruses.ts'
import { unusedMemory } from '../../memory.ts'
import { iceReverie, breakersReverie } from './iceReverie.ts'
import { kitaraEffects } from './kitaraEffects.ts'
import { kitaraRuns } from './kitaraRuns.ts'
import { reverieCorp } from './reverieCorp.ts'
import { reverieRunner } from './reverieRunner.ts'
import { kitara } from './kitara.ts'
import { iceKitara, breakersKitara } from './iceKitara.ts'
import { iceSand, breakersSand } from './iceSand.ts'
import { iceFlashpoint, breakersFlashpoint } from './iceFlashpoint.ts'
import { iceMumbad, breakersMumbad } from './iceMumbad.ts'
import { iceSanSan, breakersSanSan } from './iceSanSan.ts'
import { iceLunar, breakersLunar } from './iceLunar.ts'
import { iceLater, breakersLater } from './iceLater.ts'
import { traced, type PrintedTrace } from './traced.ts'
import { activated, needCounter } from '../../activated.ts'
import { termsOffer, preventDamage } from '../../actionTerms.ts'
import { choosePrints, duringRun, type CardContext, type Definition, type Effect, type Flow, type Game, type Piece, type RuleChoice } from '../../api.ts'
import { breakRestriction, needIce, needStrength } from '../../breakRequirements.ts'
import { ask, cardRule, publishRez } from '../../effects.ts'
import { risk } from '../../encounterData.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg } from '../../messages.ts'
import { def } from '../../pieces.ts'
import { publicCard } from '../../projection.ts'
import { needPayment } from '../../requirements.ts'
import { redirectRun } from '../../run.ts'
import { trashSelf } from '../shared/abilityRules.ts'
import { addCounters } from '../shared/counters.ts'
import { suggestAmount } from '../shared/amountSuggestions.ts'
import { iceBoostAmount } from '../shared/iceAmounts.ts'
import { namedSub } from '../../encounterSubs.ts'
import { placeOnDeck } from '../shared/deck.ts'
import { amounts, link, psi, resolveTrace } from '../shared/events.ts'
import { derez } from '../shared/extras.ts'
import { click as spendClick } from '../shared/gateway.ts'
import { bypass } from '../shared/runs.ts'
import {
  adv, advanceable, arrow, bounce, breaker, click, core, defenses, eligible, end, eSub, eSubs, gain,
  gainThen, mayDraw, loss, net, payEnd, payOr, selfTrash, tag, trace, trashProgram, trashHardware, customBreak, upAll, weakenIceOffer, when,
} from '../shared/ice.ts'

const traceTag = (base: number): PrintedTrace => ({ base, consequenceMessage: msg('Give the Runner 1 tag.'), success: tag() })
const traceEnd = (base: number): PrintedTrace => ({ base, consequenceMessage: msg('End the run'), success: end })
const traceCore = (base: number): PrintedTrace => ({ base, consequenceMessage: msg('Do 1 core damage'), success: core() })
const traceClick = (base: number): PrintedTrace => ({ base, consequenceMessage: msg('The Runner loses [click].'), success: click })
const armored: Definition = { advanceable: true, strength: (g, p) => adv(p, g) }
const spaceIce: Definition = { advanceable: true, cost: (g, p) => -3 * adv(p, g) }
const bioroid = { iceBreakCost: -1 }
const bioroid2 = { iceBreakCost: -2, iceBreakCount: 2 }
const taggedEnd = when(g => isTagged(g), end)
const centralBonus = (server: string): Definition => ({ strength: (_g, p) => p.server === server ? 3 : 0 })
const nextCount = (g: Game) => defenses(g).filter(p => p.rezzed && g.subtype(p, 'next')).length
const repeatEnd = (count: (g: Game, p: Piece) => number): Definition => ({
  printedSubs: () => [], previewSubs: [end], subs: (g, p) => eSubs(count(g, p)),
})

const ichiTag = cardRule('ichi_1_0', function* ({ g, p }: CardContext): Flow {
  return yield* g.tag(1, false, p)
}, child => child.damage)
const ichiSuccess = arrow(risk({ damage: 1, core: true, tag: true }, function* (g, p) {
  return yield* ichiTag.resolve({ g, p }, g.damage(1, 'core', p))
}), child => !!child.card || child.ability)
const mineTrash = cardRule('data_mine', function* ({ g, p }: CardContext): Flow {
  if (p.zone === 'installed') yield* g.trash(p)
}, child => child.damage)
const archerCost = ask({ card: 'archer', choose: 'agenda-to-forfeit' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Forfeit an agenda'), g.corp.scored.filter(t => !t.marks.noForfeit), false, p, { purpose: 'forfeit', verb: 'Forfeit' }),
  function* (_data, card): Flow<{ kind: 'forfeit'; card: Piece }> {
    return publishRez({ kind: 'forfeit', card: card! })
  })
const matrixPay = cardRule('matrix_analyzer', function* ({ g, p, target }: CardContext & { target: Piece }): Flow {
  g.placeAdvancement(target, 1, p)
}, child => child.pays('corp', undefined, 1))
const matrixTarget = ask({ card: 'matrix_analyzer', choose: 'card-to-advance' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Pay {0} credit to place an advancement counter', 1),
    g.installed('corp').filter(advanceable), true, p, { purpose: 'advance' }),
  function* ({ g, p }, target): Flow {
    if (target) return yield* matrixPay.resolve({ g, p, target }, g.fund('corp', 1))
  })
const ravenOffer = termsOffer({ effect: msg('Give the Runner 1 tag.'), cost: L.counter(1, 'power') })
const ravenEncounter = ask({ card: 'data_raven', choose: 'take-tag-or-end-run' },
  ({ g, p }: CardContext) => g.choose('runner', msg('Enter {0}?', cardName(p)), [
    { value: 'end', ...labeled(msg('End the run')), subEffect: { end: 'run' } },
    { value: 'take-tag', ...labeled(msg('Take 1 tag')), subEffect: { tag: true } },
  ], p, 'mode'),
  function* ({ g, p }, takeTag): Flow {
    if (takeTag) return yield* g.tag(1, false, p)
    g.endRun()
  })

const portalDerez = cardRule('cell_portal', function* ({ g, p }: CardContext): Flow {
  if (p.rezzed) yield* derez(g, p)
}, child => child.mechanic === 'run-interrupt')
const portalLeave = ask({ card: 'cell_portal', choose: 'jack-out' },
  ({ g, p }: CardContext) => g.yes('runner', msg('{0} sent you back outside the server. Jack out?', cardName(p)), p, 'jackOut'),
  function* ({ g, p }, leave): Flow {
    if (leave) return yield* portalDerez.resolve({ g, p }, g.jackOut())
    if (p.rezzed) yield* derez(g, p)
  })
const chumActive = (g: Game, p: Piece) =>
  !!p.marks.nextEncounter && p.marks.nextEncounter === g.run?.boosts.encounterIndex

// Atman needs exact strength. Only use rezzed ice, including its public
// modifiers, and account for any strength Atman has before buying counters.
function atmanAmount(g: Game, p: Piece, max: number) {
  const base = g.strength(p)
  const classic = Math.max(0, Math.min(max, 4 - base))
  const target = (ice: Piece) => {
    if (!ice.rezzed || def(ice).noAIBreak || def(ice).denyAI?.(g, ice)) return
    const n = g.strength(ice) - base
    if (n >= 0 && n <= max) return n
  }
  const r = g.run
  if (r?.ice?.rezzed && !r.ended &&
      (r.phase === 'approach-ice' || r.phase === 'encounter-ice' && !breakRestriction(g, p))) {
    const now = target(r.ice)
    if (now !== undefined) return now
  }
  const matches = new Map<number, number>()
  for (const ice of defenses(g)) {
    const n = target(ice)
    if (n !== undefined) matches.set(n, (matches.get(n) ?? 0) + 1)
  }
  return [...matches].sort(([a, countA], [b, countB]) =>
    countB - countA || Math.abs(a - classic) - Math.abs(b - classic) || a - b)[0]?.[0] ?? classic
}

// Installation and rez use the same one-credit-per-counter quote. Preserve
// the chosen amount through any funding-source selection.
function buyPower(card: 'atman' | 'draco', side: 'corp' | 'runner'): Effect {
  const paid = card === 'draco' ? dracoEnd : cardRule('atman', function* ({ g, p, n }: CardContext & { n: number }): Flow {
    if (p.zone === 'installed') addCounters(g, p, 'power', n)
  }, (child, { p, n }) => child.pays(side, p, n, 'ability'))
  const amount = ask({ card, choose: 'power-counters' },
    ({ g, p }: CardContext) => {
      const max = g.money(side, 'ability', p)
      const choices: RuleChoice[] = amounts(max, '₡')
      if (card === 'atman') {
        const value = atmanAmount(g, p, max)
        choices[value].amountOffer = { value, preferred: true }
      } else suggestAmount(choices, iceBoostAmount(g, p, max, 0))
      return g.choose(side, msg('Pay for power counters'), choices, p)
    },
    function* ({ g, p }, n): Flow {
      if (n) return yield* paid.resolve({ g, p, n }, g.fund(side, n, { purpose: 'ability', target: p }))
    })
  return (g, p) => amount({ g, p })
}

const dracoEnd = cardRule('draco', function* ({ g, p, n }: CardContext & { n?: number }): Flow {
  if (n === undefined) g.endRun()
  else if (p.zone === 'installed') addCounters(g, p, 'power', n)
}, (child, { p, n }) => n === undefined ? child.tag : child.pays('corp', p, n, 'ability'))
const dracoSuccess = arrow(risk({ tag: true, end: 'run' }, function* (g, p) {
  return yield* dracoEnd.resolve({ g, p }, g.tag(1, false, p))
}), child => !!child.card)
const types = ['sentry', 'code gate', 'barrier'] as const
const chimeraType = ask({ card: 'chimera', choose: 'ice-subtype' },
  ({ g, p }: CardContext) => g.choose('corp', msg('Choose ice subtypes'),
    types.map(type => ({ value: type, ...labeled(msg(type)) })), p),
  function* ({ g, p }, answer): Flow {
    const type = types[answer]
    for (const option of types) p.marks['gained:' + option] = Number(option === type)
    g.logBoard({ kind: 'subtype', uid: p.uid }, L.line('corp', 'ice',
      L.text('{card} gains {types}', { card: L.card(p), types: msg(type) })))
  })
const noRuns: Effect = function* (g) { g.flags.noMoreRuns = 1 }
const burkeTrash = ask({ card: 'burke_bugs', choose: 'trash-program' },
  ({ g, p }: CardContext) => g.pick('runner', msg('Trash a program'), eligible(g, 'program'), false, p, { purpose: 'trash' }),
  function* ({ g }, q): Flow { if (q) return yield* g.trashMany([q], 'runner') })

const stackLabel = joinMessages([msg('Program'), msg('Top of stack')])
const stackProgram = ask({ mechanic: 'ice', choose: 'installed-program-to-stack' },
  ({ g, p }: CardContext) => g.pick('corp', stackLabel, eligible(g, 'program'), false, p),
  function* ({ g }, q): Flow { if (q) placeOnDeck(g, q, 'top', 'corp') })
const returnProgram = arrow((g, p) => stackProgram({ g, p }), child => child.choice === 'installed-program-to-stack')
const returnTrace: PrintedTrace = { base: 4, consequenceMessage: stackLabel, success: returnProgram }
const gainWhenAdvanced: Definition = { advanceable: true, advanceRezzedOnly: true, printedSubs: () => [] }
const woodSub = namedSub(['woodcutter', 'advancement'], { ...labeled(msg('Do 1 net damage')), effect: net(1), native: false })
const salvageTag = traceTag(2)
const salvageSub = namedSub(['salvage', 'advancement'], {
  ...labeled(joinMessages([msg('Trace {0}', 2), salvageTag.consequenceMessage])),
  effect: trace({ print: 'salvage', arrow: 1 }, 2, salvageTag), native: false,
})
const darwinPaid = cardRule('darwin', function* ({ g, p }: CardContext): Flow {
  addCounters(g, p, 'virus')
}, (child, { p }) => child.pays('runner', p, 1, 'ability'))
const darwinGrow = ask({ card: 'darwin', choose: 'buy-virus-counter' },
  ({ g, p }: CardContext) => g.yes('runner', joinMessages([msg('Pay {0}₡', 1), msg('Place 1 virus counter here.')]), p),
  function* ({ g, p }, yes): Flow {
    if (yes) return yield* darwinPaid.resolve({ g, p }, g.fund('runner', 1, { purpose: 'ability', target: p }))
  })

const bullfrogMove = ask({ card: 'bullfrog', choose: 'move-to-server' },
  ({ g, p }: CardContext) => g.choose('corp', msg('Choose a server'),
    g.servers.filter(s => s.id !== p.server).map(s => ({ value: s.id, ...labeled(L.server(s)) })), p),
  function* ({ g, p }, index): Flow {
    const from = g.servers.find(s => s.id === p.server)
    const to = g.servers.filter(s => s.id !== p.server)[index]
    if (!from?.ice.includes(p) || !to) return
    from.ice.splice(from.ice.indexOf(p), 1)
    to.ice.push(p)
    p.server = to.id
    const r = g.run
    if (r?.phase === 'encounter-ice' && !r.flags.forcedDepth && r.ice === p) {
      r.server = to.id
      r.position = to.ice.length
      r.flags.followsIce = 1
    }
    g.logBoard({ kind: 'move', uid: p.uid }, L.line('corp', 'ice',
      L.text('{card} moves to {server}', { card: L.card(p), server: L.server(to) }), msg('Outermost')))
  })
const flareRule = cardRule('flare', function* ({ g, p, dealt }: CardContext & { dealt?: true }): Flow {
  if (dealt) return g.endRun()
  // Old pending traces issued a cost receipt for the unpreventable hit.
  return yield* flareRule.resolve({ g, p, dealt: true }, g.damage(2, 'meat', p, g.legacyChoices, false))
}, (child, { dealt }) => dealt ? child.damage : child.trash || child.choice === 'trash-runner-card')
const flareHit = arrow(risk({ damage: 2, trash: true, end: 'run' }, function* (g, p) {
  return yield* flareRule.resolve({ g, p }, trashHardware(g, p))
}), child => !!child.card)

type StackOrder = CardContext & { remaining: Piece[]; ordered: Piece[] }
function* orderStack(data: StackOrder): Flow {
  const { g, remaining, ordered } = data
  if (remaining.length > 1) return yield* houndOrder(data)
  const cards = [...ordered, ...remaining]
  if (cards.every(p => g.runner.deck.slice(0, cards.length).includes(p)))
    g.runner.deck.splice(0, cards.length, ...cards)
}
const houndOrder = ask({ card: 'data_hound', choose: 'order-stack' },
  ({ p, remaining, ordered }: StackOrder) => choosePrints('corp',
    msg('Which card goes in position {0}?', ordered.length + 1), remaining, p, undefined, {
      fromTop: [...ordered, ...remaining],
      progress: { picked: [], limit: ordered.length + remaining.length, orderedPrints: ordered.map(q => q.id) },
    }),
  function* (data, i): Flow {
    data.ordered.push(...data.remaining.splice(i, 1))
    return yield* orderStack(data)
  })
const houndAfterTrash = cardRule('data_hound', orderStack, child => child.trash)
const houndTrash = ask({ card: 'data_hound', choose: 'trash-from-stack' },
  ({ p, remaining }: StackOrder) => choosePrints('corp', msg('Trash'), remaining, p, undefined, { fromTop: remaining }),
  function* (data, i): Flow {
    const [card] = data.remaining.splice(i, 1)
    return yield* houndAfterTrash.resolve(data, data.g.trashMany([card], 'corp'))
  })
const hound = arrow(risk({ trash: true }, function* (g, p) {
  const remaining = g.runner.deck.slice(0, g.flags.traceMargin)
  if (remaining.length) return yield* houndTrash({ g, p, remaining, ordered: [] })
}), child => !!child.card || child.choice === 'trash-from-stack' || child.choice === 'order-stack')
const deusPrevent = ask({ card: 'deus_x', choose: 'prevent-net-damage' },
  ({ g, p }: CardContext) => g.choose('runner', msg('Damage prevention'), amounts(g.flags['damage:net']).map((a, n) => ({
    ...a, ...(n > 0 && { terms: preventDamage(n, { cost: trashSelf.cost }) }), ...labeled(n ? msg('Prevent {0} [trash]', n) : msg('Decline')),
  })), p, 'preventDamage'),
  function* ({ g, p }, n): Flow {
    if (!n) return
    g.flags['damage:net'] -= n
    yield* g.trashAsCost(p)
  })

const badPub: Effect = function* (g) { yield* g.badPublicity(1) }

export const ice: Record<string, Definition> = {
  ...iceLater, ...iceSanSan, ...iceMumbad, ...iceFlashpoint, ...iceSand, ...iceKitara, ...kitara, ...reverieRunner, ...reverieCorp, ...kitaraRuns, ...kitaraEffects, ...iceReverie, ...iceLunar,
  heimdall_1_0: { ...bioroid, subs: [core(), end, end] },
  ichi_1_0: { ...bioroid, ...traced('ichi_1_0', trashProgram, trashProgram, {
    base: 1, consequenceMessage: joinMessages([msg('Do 1 core damage'), msg('Give the Runner 1 tag.')]), success: ichiSuccess,
  }) },
  viktor_1_0: { ...bioroid, subs: [core(), end] },
  rototurret: { subs: [trashProgram, end] },
  cell_portal: {
    subs: [arrow(function* (g, p) {
      if (!duringRun(g)) {
        if (p.rezzed) yield* derez(g, p)
        return
      }
      redirectRun(g, g.run!.server, 'outside')
      return yield* portalLeave({ g, p })
    }, child => child.choice === 'jack-out' || !!child.card || child.event === 'derez')],
  },
  chum: {
    subs: [function* (g, p) {
      if (!duringRun(g)) return
      const r = g.run!
      const source = p.snapshot({ marks: { nextEncounter: (r.flags.encounters || 0) + 1 } })
      ;(r.persistent ??= []).push(source)
    }],
    persistent: { mod: ['strength'], on: ['encounterEnd'] },
    mod: { strength: (g, p, ice) => chumActive(g, p) && g.run!.ice === ice ? 2 : 0 },
    when: { encounterEnd: (g, p) => chumActive(g, p) && !g.run!.boosts.fullyBroken },
    on: { encounterEnd: net(3) },
  },
  data_mine: { subs: [arrow(risk({ damage: 1, selfTrash: true }, function* (g, p) {
    return yield* mineTrash.resolve({ g, p }, g.damage(1, 'net', p))
  }), child => !!child.card || child.trash)] },
  neural_katana: { subs: [net(3)] },
  wall_of_thorns: { subs: [net(2), end] },
  data_raven: {
    ai: { runTag: 'encounter', giveTags: { base: 1, power: true } },
    encounter: function* (g, p) {
      // A choice of effects, unlike Funhouse’s nested cost (CR 9.12.3).
      return yield* ravenEncounter({ g, p })
    },
    ...traced('data_raven', {
      base: 3, consequenceMessage: msg('+1 power'),
      success: function* (g, p) { addCounters(g, p, 'power') },
    }),
    abilities: activated({ terms: ravenOffer.terms, need: (_g, p) => needCounter(p, 'power') },
      (g, p) => [{ kind: 'ability', ...ravenOffer, exec: function* () {
        addCounters(g, p, 'power', -1)
        return yield* g.tag(1, false, p)
      } }]),
  },
  matrix_analyzer: {
    encounter: function* (g, p) {
      if (g.money('corp') >= 1) return yield* matrixTarget({ g, p })
    },
    ...traced('matrix_analyzer', traceTag(2)),
  },
  tollbooth: {
    encounter: risk({ creditLoss: 3, end: 'conditional' }, function* (g) {
      if (g.money('runner') < 3) return g.endRun()
      yield* g.fund('runner', 3)
    }),
    subs: [end],
  },
  archer: {
    ai: { forfeitToRez: true },
    rezRestriction: (g, _p, discount) => discount === Infinity || g.corp.scored.some(t => !t.marks.noForfeit) ? undefined : msg('Forfeit an agenda'),
    additionalRezCost: (g, p) => archerCost({ g, p }),
    subs: [gain(2), trashProgram, trashProgram, end],
  },
  hadrians_wall: { ...armored, subs: [end, end] },
  ice_wall: { ...armored, subs: [end] },
  shadow: { ...armored, ...traced('shadow', gain(2), traceTag(3)) },
  enigma: { subs: [click, end] },
  hunter: traced('hunter', traceTag(3)),
  wall_of_static: { subs: [end] },
  tmi: {
    rez: resolveTrace({ print: 'tmi' }, 2),
    traces: { play: { consequenceMessage: msg('Rez'), success: function* () {}, failure: (g, p) => derez(g, p) } },
    subs: [end],
  },
  draco: {
    rez: buyPower('draco', 'corp'), strength: (_g, p) => p.counters.power || 0,
    ...traced('draco', { base: 2, consequenceMessage: joinMessages([msg('Give the Runner 1 tag.'), msg('End the run')]), success: dracoSuccess }),
  },
  sherlock_1_0: { ...bioroid, ...traced('sherlock_1_0', returnTrace, returnTrace) },
  sensei: {
    encounterGrantedSub: eSub,
    subs: [function* (g, p) {
      if (duringRun(g)) (g.run!.persistent ??= []).push(p.snapshot({ marks: {} }))
    }],
  },
  woodcutter: { ...gainWhenAdvanced, previewSubs: [woodSub.effect], subs: (g, p) => Array.from({ length: adv(p, g) }, () => woodSub) },
  chimera: {
    rezMarkPrefix: 'gained:',
    rez: (g, p) => chimeraType({ g, p }),
    choice: (_g, p) => {
      const type = types.find(t => p.marks['gained:' + t])
      return type && { value: msg(type), effect: msg('Gains these subtypes until derezzed.') }
    },
    on: { turnEnd: (g, p) => derez(g, p) },
    subs: [end],
  },
  uroboros: traced('uroboros', { base: 4, consequenceMessage: msg('No more runs this turn.'), success: noRuns }, traceEnd(4)),
  tyrant: { ...gainWhenAdvanced, ...repeatEnd((g, p) => adv(p, g)) },
  whirlpool: { subs: [risk({ selfTrash: true }, function* (g, p) {
    if (duringRun(g)) g.run!.flags.noJackOut = 1
    if (p.zone === 'installed') yield* g.trash(p)
  })] },
  salvage: {
    ...gainWhenAdvanced, traces: { 1: salvageTag }, previewSubs: [salvageSub.effect],
    subs: (g, p) => Array.from({ length: adv(p, g) }, () => salvageSub),
  },
  burke_bugs: traced('burke_bugs', {
    base: 0, consequenceMessage: msg('Trash 1 installed program'),
    success: arrow(risk({ trash: true }, (g, p) => burkeTrash({ g, p })), child => child.choice === 'trash-program' || child.trash),
  }),
  excalibur: { subs: [noRuns] },
  owl: { subs: [returnProgram] },
  bullfrog: {
    psi: {
      match: msg('Run continues'), differ: msg('Choose a server'),
      resolve: function* ({ g, p }, different) {
        if (different && p.zone === 'installed') return yield* bullfrogMove({ g, p })
      },
    },
    subs: [arrow(psi('bullfrog'), child => child.mechanic === 'psi' || child.choice === 'bid' || child.choice === 'move-to-server')],
  },
  data_hound: traced('data_hound', { base: 2, margin: true, consequenceMessage: joinMessages([msg('Top of stack'), msg('Trash')]), success: hound }),
  flare: traced('flare', {
    base: 6, consequenceMessage: joinMessages([msg('Trash 1 installed piece of hardware'), L.damage(2, 'meat'), msg('End the run')]),
    success: flareHit,
  }),
  janus_1_0: { ...bioroid, subs: [core(), core(), core(), core()] },
  snowflake: {
    ai: { psi: 'endRun' },
    psi: { match: msg('Run continues'), differ: msg('End the run'), resolve: function* ({ g }, different) {
      if (different) g.endRun()
    } },
    subs: [arrow(risk({ end: 'conditional' }, psi('snowflake')), child => child.mechanic === 'psi' || child.choice === 'bid')],
  },
  caduceus: traced('caduceus', { base: 3, consequenceMessage: msg('Gain {0} credits', 3), success: gain(3) }, traceEnd(2)),
  viper: traced('viper', traceClick(3), traceEnd(3)),
  satellite_grid: { mod: { virtualAdvancements: (_g, p, t) => Number(t?.server === p.server && t?.card.type === 'ice') } },
  pop_up_window: { encounter: gain(1), subs: [payEnd('pop_up_window', 1, 1)] },
  hourglass: { subs: [click, click, click] },
  eli_1_0: { ...bioroid, subs: [end, end] },
  bastion: { subs: [end] },
  datapike: { subs: [risk({ end: 'conditional', creditLoss: 2 }, function* (g) {
    if (g.money('runner') < 2) return g.endRun()
    yield* g.fund('runner', 2)
  }), end] },
  next_bronze: { strength: nextCount, subs: [end] },
  grim: { rez: badPub, subs: [trashProgram] },
  muckraker: { rez: badPub, ...traced('muckraker', traceTag(1), traceTag(2), traceTag(3), taggedEnd) },
  paper_wall: { when: { fullBreak: (g, p) => p === g.run?.ice }, on: { fullBreak: function*(g, p) { if (p.zone === 'installed') yield* g.trash(p) } }, subs: [end] },
  fenris: { rez: badPub, subs: [core(), end] },
  curtain_wall: {
    strength: (g, p) => g.servers.find(site => site.id === p.server)?.ice.at(-1) === p ? 4 : 0,
    subs: [end, end, end],
  },
  quandary: { subs: [end] },
  pup: { subs: [payOr('pup', 1, 1, 'net1'), payOr('pup', 2, 1, 'net1')] },
  rainbow: { subs: [end] },
  next_silver: repeatEnd(nextCount),
  iq: { cost: g => g.corp.hand.length, strength: g => g.corp.hand.length, subs: [end] },
  ashigaru: repeatEnd(g => g.corp.hand.length),
  asteroid_belt: { ...spaceIce, subs: [end] },
  nebula: { ...spaceIce, subs: [trashProgram] },
  fire_wall: { ...armored, subs: [end] },
  cortex_lock: { subs: [risk({ damage: 4 }, function* (g, p) {
    const unused = unusedMemory(g)
    if (unused > 0) yield* g.damage(unused, 'net', p)
  })] },
  gutenberg: { ...centralBonus('rd'), ...traced('gutenberg', traceTag(7)) },
  meru_mati: { ...centralBonus('hq'), subs: [end] },
  little_engine: { subs: [end, end, function* (g) { g.gain('runner', 5) }] },
  pachinko: { subs: [taggedEnd, taggedEnd] },
  spiderweb: { subs: [end, end, end] },
  tour_guide: repeatEnd(g => g.installed('corp').filter(p => p.rezzed && p.card.type === 'asset').length),
  resistor: { strength: g => tagCount(g), ...traced('resistor', traceEnd(4)) },
  special_offer: { subs: [gainThen(5, selfTrash)] },
  turnpike: { encounter: loss(1), ...traced('turnpike', traceTag(5)) },
  assassin: traced('assassin', { base: 5, consequenceMessage: msg('Deal {0} net damage', 3), success: net(3) },
    { base: 4, consequenceMessage: msg('Trash 1 installed program'), success: trashProgram }),
  cobra: { subs: [trashProgram, net(2)] },
  red_tape: { subs: [upAll(3)] },
  vanilla: { subs: [end] },
  veritas: traced('veritas', gain(2), loss(2), traceTag(2)),
  kakugo: { when: { passIce: (_g, p, t) => p === t }, on: { passIce: net(1) }, subs: [end] },
  battlement: { subs: [end, end] },
  eli_2_0: { ...bioroid2, subs: [mayDraw(), end, end] },
  executive_functioning: traced('executive_functioning', traceCore(4)),
  sandman: { subs: [bounce, bounce] },
  envelope: { subs: [net(1), end] },
}

const weaken = weakenIceOffer(1, msg('{0}₡', 1))
const wyrmWeaken = cardRule('wyrm', function* ({ g, p }: CardContext): Flow {
  if (g.run?.ice && !needStrength(g, p)) g.boost(g.run.ice, -1)
}, (child, { p }) => child.pays('runner', p, 1, 'ability'))
const femmeTarget = ask({ card: 'femme_fatale', choose: 'ice-to-mark' },
  ({ g, p }: CardContext) => g.pick('runner', msg('Mark ice for {0}', cardName(p)), defenses(g), false, p, { purpose: 'markIce' }),
  function* ({ g, p }, target): Flow {
    if (!target) return
    p.marks[target.uid] = 1
    target.marks['femme:' + p.uid] = 1
    const effect = publicCard(target) ? L.card(target) : g.hiddenMessage(target)
    g.log(L.runner(L.text('{card} targets {effect}', { card: L.card(p), effect })))
  })
const femmeChosen = (p: Piece, ice: Piece) => !!(p.marks[ice.uid] && ice.marks['femme:' + p.uid])
type FemmeOffer = CardContext & { amount: number }
const femmePaid = cardRule('femme_fatale', function* ({ g, p, amount }: FemmeOffer): Flow {
  const entry = bypass(g, p, L.amount('credits', L.credits(amount)))
  if (amount) g.claimPayment(entry)
}, (child, { p, amount }) => child.pays('runner', p, amount, 'ability'))
const femmeBypass = ask({ card: 'femme_fatale', choose: 'pay-to-bypass' },
  ({ g, p, amount }: FemmeOffer) => g.yes('runner', msg('Pay {0}₡ to bypass {1}?', amount, cardName(g.run!.ice!)), p, 'optional'),
  function* (data, accepted): Flow {
    if (accepted) return yield* femmePaid.resolve(data,
      data.g.fund('runner', data.amount, { purpose: 'ability', target: data.p, receipt: 'included' }))
  })

const broke = (g: Game, p: Piece) => !!g.run?.subs.some(s => s.broken && s.by === p)
const crypsisChoice = ask({ card: 'crypsis', choose: 'counter-or-trash' },
  ({ g, p }: CardContext) => g.choose('runner', cardName(p), [
    { value: 'virus', ...labeled(msg('Spend virus counter')) },
    { value: 'trash', ...labeled(msg('Trash {0}', cardName(p))) },
  ], p, 'mode'),
  function* ({ g, p }, trash): Flow {
    if (trash) return yield* g.trash(p)
    return yield* useVirus(g, p, 1)
  })

const targeted = (definition: Definition, target: NonNullable<Definition['breaker']>['target']): Definition =>
  ({ breaker: { ...definition.breaker!, target } })
const runPump = (definition: Definition): Definition => ({ breaker: { ...definition.breaker!, pumpRun: true } })
const fracter = (price = 1, count = 1, fee = 1, boost = 1) => breaker('barrier', price, count, fee, boost)
const decoder = (price = 1, count = 1, fee = 1, boost = 1) => breaker('code gate', price, count, fee, boost)
const killer = (price = 1, count = 1, fee = 1, boost = 1) => breaker('sentry', price, count, fee, boost)
const ai = () => breaker('all', 1, 1, 1, 1)

export const breakers: Record<string, Definition> = {
  ...breakersLater, ...breakersSanSan, ...breakersMumbad, ...breakersFlashpoint, ...breakersSand, ...breakersKitara, ...breakersReverie, ...breakersLunar,
  corroder: fracter(),
  mimic: killer(1, 1, 0, 0),
  wyrm: {
    ...targeted(breaker('all', 3, 1, 1, 1), 'zero'),
    abilities: activated({
      terms: weaken.terms,
      need: (g, p, _side, phase) => needIce(g, phase) ?? needStrength(g, p) ?? needPayment(g, 'runner', 1, 'ability', p),
    }, (g, p) => [{ kind: 'ability', ...weaken, pickVerb: 'Weaken', creditCost: 1,
      exec: () => wyrmWeaken.resolve({ g, p }, g.fund('runner', 1, { purpose: 'ability', target: p })),
    }]),
  },
  yog_0: decoder(0, 1, 0, 0),
  aurora: fracter(2, 1, 2, 3),
  femme_fatale: {
    declineRest: { timing: 'encounter', since: 6 },
    ...killer(1, 1, 2),
    install: (g, p) => femmeTarget({ g, p }),
    choice: (g, p) => {
      const card = defenses(g).find(ice => femmeChosen(p, ice))
      return card && { card, effect: msg('Bypass') }
    },
    when: { encounter: (g, p, ice) => !!ice && !g.mod('noBypass', ice) && !def(ice).noBypass && femmeChosen(p, ice) },
    on: { encounter: function* (g, p) {
      const amount = g.subs(g.run!.ice!).length
      if (amount <= g.money('runner', 'ability', p)) return yield* femmeBypass({ g, p, amount })
    } },
  },
  ninja: killer(1, 1, 3, 5),
  battering_ram: runPump(fracter(2, 2)),
  gordian_blade: runPump(decoder()),
  pipeline: runPump(killer(1, 1, 2)),
  crypsis: {
    ...ai(),
    abilities: spendClick({ effect: msg('Place 1 virus counter here.') }, undefined, function* (g, p) { addCounters(g, p, 'virus') }),
    when: { encounterEnd: broke },
    on: { encounterEnd: function* (g, p) {
      if (!viruses(g, p)) return yield* g.trash(p)
      return yield* crypsisChoice({ g, p })
    } },
  },
  zu_13_key_master: { ...decoder(), memoryWaived: g => link(g) >= 2 },
  deus_x: {
    abilities: customBreak('ap', 999, () => undefined, trashSelf.cost, trashSelf.pay),
    paidPrevention: true,
    when: { beforeDamage: g => g.flags['damage:net'] > 0 },
    on: { beforeDamage: (g, p) => deusPrevent({ g, p }) },
  },
  creeper: { ...killer(2), memoryWaived: g => link(g) >= 2 },
  darwin: {
    ...breaker('all', 2, 1, 0, 0),
    strength: (g, p) => viruses(g, p),
    when: { turnStart: g => g.active === 'runner' },
    on: { turnStart: function* (g, p) {
      if (g.money('runner', 'ability', p)) return yield* darwinGrow({ g, p })
    } },
  },
  atman: {
    ...targeted(breaker('all', 1, 1, 0, 0), 'equal'),
    install: buyPower('atman', 'runner'),
    strength: (_g, p) => p.counters.power || 0,
  },
  morning_star: fracter(1, 999, 0, 0),
  peacock: decoder(2, 1, 2, 3),
  snowball: { breaker: { ...fracter().breaker!, onBreak: function* (g, p) {
    if (!duringRun(g)) return
    const key = 'strength:' + p.uid
    g.run!.flags[key] = (g.run!.flags[key] || 0) + 1
  } } },
  force_of_nature: decoder(2, 2),
  faerie: { ...killer(0), when: { encounterEnd: broke }, on: { encounterEnd: selfTrash } },
  inti: runPump(fracter(1, 1, 2)),
  leviathan: decoder(3, 3, 3, 5),
  torch: decoder(),
  garrote: killer(),
  alpha: targeted(ai(), 'outermost'),
  omega: targeted(ai(), 'innermost'),
  alias: targeted(killer(1, 1, 2, 3), 'central'),
  breach: targeted(fracter(2, 3, 2, 4), 'central'),
  gingerbread: breaker('tracer', 1, 1, 2, 3),
  passport: targeted(decoder(1, 1, 2, 2), 'central'),
  maven: { ...breaker('all', 2, 1, 0, 0), strength: g => g.installed('runner').filter(p => p.card.type === 'program').length },
  cradle: { ...decoder(2, 999, 0, 0), strength: g => -g.runner.hand.length },
}
