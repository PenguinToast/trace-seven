import { hostedCredits } from '../shared/hostedCredits.ts'
import { boardCosts } from '../../actionTerms.ts'
import { cards } from '../../../catalog.ts'
import { duringRun, type CardContext, type Definition, type Game, type Piece, type Flow } from '../../api.ts'
import { nameCard } from '../../cardPool.ts'
import { ask, cardRule, offer } from '../../effects.ts'
import { activated, needUnused, needCounter } from '../../activated.ts'
import { msg, named, cardName, joinMessages, labeled } from '../../messages.ts'
import * as L from '../../logMessages.ts'
import { canHostOnIce } from '../../installPlan.ts'
import { unusedMemory } from '../../memory.ts'
import { pointTotal } from '../../playerStats.ts'
import { rezCost } from '../../rez.ts'
import type { Match } from '../../match.ts'
import { addCounters } from '../shared/counters.ts'
import { placeOnDeck } from '../shared/deck.ts'
import { abilityDisplay, publicQuote } from '../shared/abilityDisplay.ts'
import { central, click, own, turn, earn, oneCard, place } from '../shared/rig.ts'
import { breachMain } from '../shared/resources.ts'
import { corpLossPreview, runOn, grantAccess } from '../shared/runs.ts'
import { flip } from './flip.ts'
import { runnerBreakers } from './runnerBreakers.ts'
import { runnerEvents } from './runnerEvents.ts'

const R = 'runner',
  C = 'corp'
const cash = (n: number) => msg('Gain {0} credits', n)
const draw = (n: number) => msg('Draw {0} cards', n)
const trash = msg('Trash this card')
const mu = () => 1
const ice = (_g: Game, _p: Piece, t?: Piece) => t?.card.type === 'ice'
const meat = (g: Game, p: Piece) => g.damage(1, 'meat', p)
const rig = (g: Game, p: Piece) => g.rig.filter(t => t !== p)
const HQ = ask(
  { card: 'reboot_human_rights_riot', choose: 'hq' },
  ({ g, p }: CardContext) => g.pick(C, msg('Trash from HQ'), g.corp.hand, false, p, { purpose: 'trash' }),
  function* ({ g }, t) {
    if (t) return yield* g.trashMany([t], C)
  },
)

const claim = cardRule(
  'reboot_furnace',
  function* ({ g }: CardContext) {
    grantAccess(g)
  },
  child => child.trash,
)
const furnace = ask(
  { card: 'reboot_furnace', choose: 'trash' },
  ({ g, p }: CardContext) =>
    g.pick(R, msg('Trash one installed card'), rig(g, p), true, p, {
      purpose: 'trash',
      hint: msg('Access 1 additional card this breach?'),
    }),
  function* (ctx, t) {
    if (t) return yield* claim.resolve(ctx, ctx.g.trashAsCost(t))
  },
)
const recycle = cardRule(
  'reboot_karim_hamdan',
  function* (d: CardContext & { drawn?: true }): Flow {
    if (!d.drawn) return yield* recycle.resolve({ ...d, drawn: true }, d.g.draw(R, 1))
    d.g.gain(R, 1, d.p)
  },
  child => child.trash || child.draw,
)
const karim = ask(
  { card: 'reboot_karim_hamdan', choose: 'trash' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      msg('Trash a card from the grip'),
      g.runner.hand.filter(t => ['program', 'hardware'].includes(t.card.type)),
      true,
      p,
      { purpose: 'trash', hint: joinMessages([draw(1), cash(1)]) },
    ),
  function* (d, t) {
    if (t) return yield* recycle.resolve(d, d.g.trashAsCost(t))
  },
)

const nameAgent = ask(
  { card: 'reboot_neutralizing_agent', choose: 'name' },
  ({ g, p }: CardContext) =>
    offer(
      () => nameCard(g, p, 'archives', { historical: true }),
      (i, d) => d.options[i].id!,
    ),
  function* ({ g, p }, id) {
    p.marks['name:' + id] = 1
    g.log(L.runner(L.text('Runner names {card}', { card: L.card(cards[id]) }), L.card(p)))
  },
)
const neutral = cardRule(
  'reboot_neutralizing_agent',
  function* ({ g, p, before }: CardContext & { before: number }) {
    // A trash still counts if its destination changes, as with Marilyn Campaign.
    if (g.flags.runnerTrash > before && p.zone === 'installed') addCounters(g, p, 'power')
  },
  { owns: child => child.trash },
)
const trashAccess = (g: Game, _p: Piece, t: Piece) => [
  {
    kind: 'choice',
    ...labeled(trash),
    pickVerb: 'Trash',
    exec: () => g.trash(t, true),
  },
]
const termite = (g: Game, _p: Piece, t: Piece) =>
  duringRun(g) && t.zone === 'deck' && g.run!.flags.rdAccessed === 1
const hordeId = 'reboot_the_horde_defiant_disenfrancistos'
const hordeTrash = (g: Game, _p: Piece, t?: Piece) =>
  !!g.run && g.run.flags.hordeTrash === g.run.accessed && !!t && t.zone !== 'discard' && !g.mod('cannotTrash', t)
const afterHorde = cardRule(
  hordeId,
  function* ({ g, p, n, reset }: CardContext & { n: number; reset: boolean }) {
    if (n === 3) g.changeClicks(R, 1, p)
    if (reset) addCounters(g, p, 'power', -p.counters.power)
  },
  child => child.draw || child.damage,
)
function* horde(d: CardContext, n: number, reset = false): Flow {
  const { g, p } = d
  if (n === 1) g.gain(R, 2, p)
  if (n === 2 || n === 3)
    return yield* afterHorde.resolve({ ...d, n, reset }, n === 2 ? g.draw(R, 1) : g.damage(1, 'net', p))
  if (n === 4 && g.corp.credits) g.gain(C, -1, p)
  if (n === 5) g.run!.flags.hordeTrash = g.run!.accessed + 1
  if (reset) addCounters(g, p, 'power', -p.counters.power)
}
const chooseHorde = ask(
  { card: hordeId, choose: 'effect' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      msg('Choose one effect, then remove all power counters.'),
      [
        cash(2),
        msg('Draw 1 card'),
        joinMessages([msg('Suffer 1 net damage'), msg('Gain 1 click')]),
        corpLossPreview(g, 1),
        msg('Trash the next card accessed this run'),
      ].map((label, i) => ({ value: i + 1, ...labeled(label) })),
      p,
    ),
  (d, i) => horde(d, i + 1, true),
)
function* survey({ g, p, n }: CardContext & { n: number }): Flow {
  if (n > 0) {
    if (g.runner.credits) g.gain(R, -1, p)
    return yield* cartographer.resolve({ g, p, n: n - 1 }, g.draw(R, 1))
  }
  if (p.zone === 'installed' && !addCounters(g, p, 'power', -1)) return yield* g.trash(p)
}
const cartographer = cardRule('reboot_cartographer', survey, child => child.draw)
const cartoDisplay = abilityDisplay(
  publicQuote((_g, p) => {
    const power = p.counters.power ?? 0
    return { effect: joinMessages([cash(6 - power), draw(power)]) }
  }),
  3,
)
const hype = cardRule(
  'reboot_hype',
  function* (d: CardContext & { drawn?: true }): Flow {
    if (!d.drawn) return yield* hype.resolve({ ...d, drawn: true }, d.g.draw(R, 3))
    d.g.gain(R, 5, d.p)
  },
  child => child.trash || child.draw,
)
const p4 = cardRule(
  'reboot_p4inappl3',
  function* ({ g, p, ice, suffered }: CardContext & { ice?: Piece; suffered?: true }): Flow {
    if (ice && !suffered) return yield* p4.resolve({ g, p, ice, suffered: true }, g.damage(1, 'core', p))
    if (ice?.zone === 'installed') return yield* p4.resolve({ g, p }, g.trash(ice, true))
    if (duringRun(g)) return yield* g.jackOut()
  },
  (child, d) => child.damage && d.ice ? { suffered: true } : child.trash && !d.suffered,
)
const refragment = cardRule(
  'reboot_refragmenter',
  ({ g }: CardContext) => g.draw(R, 2),
  child => child.trash,
)
const aside = ask(
  { card: 'reboot_refragmenter', choose: 'aside' },
  ({ g, p, t }: CardContext & { t: Piece }) =>
    g.yes(R, { prompt: cardName(t), yesTerms: { effect: msg('Bottom of R&D'), cost: msg('{0} power', 1) } }, p),
  function* ({ g, p, t }, yes) {
    if (!yes || t.zone !== 'deck') return
    const remaining = addCounters(g, p, 'power', -1)
    if (duringRun(g)) {
      g.move(t, 'other')
      t.faceup = false
      ;(g.run!.deferred ??= []).push(p.snapshot({ marks: { ['bottom:' + t.uid]: 1 } }))
    } else placeOnDeck(g, t, 'bottom', R)
    if (!remaining) return yield* refragment.resolve({ g, p }, g.trash(p))
  },
)
const pickServer = ask(
  { card: 'reboot_calling_card', choose: 'server' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      msg('Choose a server'),
      g.servers.map(s => ({ value: s.id, ...labeled(L.server(s)) })),
      p,
      'targetServer',
    ),
  function* ({ g, p }, i) {
    p.marks['server:' + g.servers[i].id] = 1
  },
)
const call = cardRule(
  'reboot_calling_card',
  function* ({ g, p, server }: CardContext & { server: string }) {
    if (g.servers.some(s => s.id === server))
      return yield* g.makeRun(server, p, { deferred: [p.snapshot({ marks: { calling: 1 } })] })
  },
  child => child.trash,
)
const stim = cardRule(
  'reboot_stim_graft',
  function* ({ g, p }: CardContext) {
    const live = g.rig.find(t => t.uid === p.uid && t.marks === p.marks)
    if (live) {
      addCounters(g, live, 'power', -1)
      g.store(live, -(live.counters.credit || 0))
    }
  },
  child => child.damage,
)
const fromHeap = (t?: Piece) =>
  t?.owner === R && (t.zone === 'discard' || (t.zone === 'installing' && !!t.marks.heapInstall))
const discount = (_g: Game, _p: Piece, t?: Piece) => (fromHeap(t) ? -1 : 0)

export const rebootRunner: Record<string, Definition> = {
  ...runnerBreakers,
  ...runnerEvents,
  reboot_molotov: {
    ai: { rezTax: 2 },
    mod: { rezCost: (g, p, t) => (ice(g, p, t) ? 2 : 0) },
    when: { rez: ice },
    on: {
      rez: function* (g, p, t) {
        if (t?.zone === 'installed' && canHostOnIce(t, p)) g.rehost(t, p)
        flip(g, p, 'reboot_blaze')
        g.store(p, 1)
      },
    },
  },
  reboot_blaze: {
    ai: { hostStrengthLoss: 1, runCredit: 'hostBreaker' },
    front: 'reboot_molotov',
    recurring: 1,
    mod: { strength: (_g, p, t) => (p.host === t ? -1 : 0) },
    creditFor: (g, p, why, t) =>
      why === 'ability' &&
      g.run?.phase === 'encounter-ice' &&
      g.run.ice === p.host &&
      !!t &&
      g.subtype(t, 'icebreaker'),
  },
  reboot_subsidized_processor: {
    ai: { programDiscount: 1 },
    mod: { installCost: (_g, _p, t) => (t?.card.type === 'program' && t.zone !== 'installed' ? -1 : 0) },
    staticTrigger: 'memoryFull',
    when: { memoryFull: g => unusedMemory(g) <= 0 },
    on: {
      memoryFull: function* (g, p) {
        flip(g, p, 'reboot_borrowed_storage')
      },
    },
  },
  reboot_borrowed_storage: { front: 'reboot_subsidized_processor', mod: { mu: () => 3 } },
  reboot_human_rights_riot: {
    ai: { trashCentralIncome: 1 },
    tracksCentralTrash: true,
    when: {
      trash: (g, _p, t) =>
        !!t?.marks.accessTrash && !!t.marks.runnerTrash && t.marks.trashBatch === g.flags.firstCentralAccessTrash,
    },
    on: {
      trash: function* (g, p) {
        g.gain(R, 1, p)
        if (g.corp.hand.length) return yield* HQ({ g, p })
      },
    },
  },
  [hordeId]: {
    ai: { centralCycle: true },
    when: {
      access: hordeTrash,
      success: g =>
        ['hq', 'rd'].includes(g.run!.server) && (g.flags['success:hq'] || 0) + (g.flags['success:rd'] || 0) === 1,
    },
    on: {
      access: (g, _p, t) => g.trashMany([t!], R, 'faceup'),
      success: function* (g, p) {
        const n = addCounters(g, p, 'power')
        return yield* n === 6 ? chooseHorde({ g, p }) : horde({ g, p }, n)
      },
    },
  },
  reboot_p4inappl3: {
    ai: { cheapIceDemolition: 3 },
    when: { rez: (g, p, t) => duringRun(g) && central(g) && ice(g, p, t) && rezCost(g as Match, t!) <= 3 },
    on: { rez: (g, p, t) => p4.resolve({ g, p, ice: t! }, g.trash(p)) },
  },
  reboot_stim_graft: {
    ai: { powerRun: 1, runCredit: 'any' },
    install: place(6),
    creditFor: duringRun,
    abilities: click(
      { effect: msg('Make a run'), detail: msg('Suffer 1 core damage') },
      msg('Run'),
      runOn('reboot_stim_graft'),
    ),
    when: { runStart: (g, p) => g.run!.source === p, runEnd: (g, p) => !!g.run?.deferred?.includes(p) },
    on: {
      runStart: function* (g, p) {
        g.store(p, p.counters.power || 0, 'runStart')
        ;(g.run!.deferred ??= []).push(p.snapshot())
      },
      runEnd: (g, p) => stim.resolve({ g, p }, g.damage(1, 'core', p)),
    },
  },
  reboot_glee: {
    ai: { trashCentralIncome: 1 },
    mod: { mu },
    when: { trash: (g, _p, t) => duringRun(g) && central(g) && t?.owner === C },
    on: { trash: earn(1) },
  },
  reboot_termite: {
    ai: { trashFirstRD: true },
    accessAbilities: (g, p, t) => (termite(g, p, t) ? trashAccess(g, p, t) : []),
    requiresFreeAccessTrash: termite,
    on: { purge: (g, p) => g.trash(p) },
  },
  reboot_synaptic_remodulator: {
    ai: { selfMeat: 1, runClickIncome: 1 },
    install: meat,
    tracksRunClickLoss: true,
    when: { runEnd: g => g.run!.successful && !!g.run!.flags.clickLost },
    on: {
      runEnd: function* (g, p) {
        g.gain(R, g.run!.flags.clickLost, p)
      },
    },
  },
  reboot_trojan_stable: {
    ai: { counterPayout: { credits: 3, counter: 'virus' } },
    install: place(3, 'virus'),
    when: { turnStart: (g, p) => own(g) && p.counters.virus > 0 },
    on: {
      turnStart: function* (g, p) {
        if (p.counters.virus) {
          addCounters(g, p, 'virus', -1)
          g.gain(R, 3, p)
        }
      },
    },
  },
  reboot_dionysus_bagbiter_luxe_larcenist: {
    ai: { access: { cards: 1 }, stealDrainsPool: true },
    mod: {
      blockInstall: (g, _p, t) => +(!!t && (g.subtype(t, 'job') || g.subtype(t, 'connection'))),
      access: g => +breachMain(g),
    },
    on: {
      steal: function* (g, p) {
        g.gain(R, -g.runner.credits, p)
      },
    },
  },
  reboot_elysium: {
    ai: { runCredit: 'any' },
    mod: { mu: () => 2 },
    recurringAmount: g => Math.max(0, Math.floor(pointTotal(g, g.runner) / 2)),
    creditFor: duringRun,
  },
  reboot_zdnet_access: {
    ai: { economyAction: { clicks: 1, credits: 3, fromCounters: true } },
    install: function* (g, p) {
      g.store(p, 15, 'install')
    },
    abilities: click(
      { effect: cash(3) },
      undefined,
      (g, p) => hostedCredits(g, p, { kind: 'installment', amount: 3 }),
      (g, p) =>
        needUnused(g, p) ??
        (['hq', 'rd', 'archives'].some(id => g.flags['success:' + id]) ? undefined : msg('Successful run')),
      { markUsed: true },
    ),
  },
  reboot_sonia_nahar_steadfast_salvager: {
    ai: { installHeapFaction: 'shaper' },
    mod: {
      heapAsHand: (g, _p, t) => +(t?.card.faction === 'shaper' && t.card.type === 'program' && !g.mod('lockHeap')),
      additionalInstallCost: (_g, p, t) => (fromHeap(t) ? p.counters.power || 0 : 0),
    },
    tracksHeapInstall: true,
    when: { install: (_g, _p, t) => !!t?.marks.heapInstall },
    on: { install: place(1) },
  },
  reboot_chronicle: { ai: { heapDiscount: 1 }, tracksHeapInstall: true, mod: { mu, totalInstallCost: discount, playCost: discount } },
  reboot_refragmenter: {
    ai: { bottomAccess: true },
    install: place(3),
    couldReact: { accessEnd: (_g, _p, t) => !t || t.zone === 'deck' },
    when: {
      accessEnd: (_g, p, t) => p.counters.power > 0 && t?.zone === 'deck',
      runEnd: (_g, p) => Object.keys(p.marks).some(k => k.startsWith('bottom:')),
    },
    on: {
      accessEnd: (g, p, t) => aside({ g, p, t: t! }),
      runEnd: function* (g, p) {
        const t = g.corp.other.find(t => p.marks['bottom:' + t.uid])
        if (t) placeOnDeck(g, t, 'bottom', R)
      },
    },
  },
  reboot_cartographer: {
    ai: { economyAction: { clicks: 3, credits: 6, drawPerPower: true } },
    install: place(4),
    abilities: activated(cartoDisplay.action, (g, p) => [
      {
        kind: 'ability',
        ...cartoDisplay.offer(g, p),
        exec: function* () {
          g.spendClicks(R, 3, p)
          g.gain(R, 6, p)
          return yield* survey({ g, p, n: p.counters.power ?? 0 })
        },
      },
    ]),
  },
  reboot_hype: {
    ai: { stealBonus: { credits: 5, draw: 3, fromHeap: 'reboot_hope' } },
    tracksHeapInstall: true,
    install: function* (g, p) {
      if (p.marks.heapInstall) flip(g, p, 'reboot_hope')
    },
    on: { steal: (g, p) => hype.resolve({ g, p }, g.trash(p)) },
  },
  reboot_hope: {
    ai: { access: { cards: 1, server: 'rd' } },
    front: 'reboot_hype',
    mod: { access: g => +!!g.run?.flags['breaching:rd'] },
    on: { steal: (g, p) => g.trash(p) },
  },
  reboot_karim_hamdan: { ai: { cycleHand: true }, ...turn((g, p) => karim({ g, p })) },
  reboot_furnace: {
    ai: { trashInstalledForAccess: true },
    when: { breach: (g, p) => breachMain(g) && rig(g, p).length > 0 },
    on: { breach: (g, p) => furnace({ g, p }) },
  },
  reboot_gyrodrive_soles: {
    ai: { selfMeat: 1, firstRunTrashDiscount: 2 },
    install: meat,
    mod: {
      trashCost: g =>
        duringRun(g) && (g as Match).actionInProgress && !g.flags.actions && !g.flags.spentBeforeActions ? -2 : 0,
    },
  },
  reboot_neutralizing_agent: {
    ai: { scoreWithPower: 3, nameAccessTrash: true },
    install: (g, p) => nameAgent({ g, p }),
    choice: (_g, p) => {
      const id = Object.keys(p.marks)
        .find(k => k.startsWith('name:'))
        ?.slice(5)
      return id ? { value: cardName(cards[id]), effect: trash } : undefined
    },
    accessAbilities: (g, p, t) =>
      p.marks['name:' + t.id] && t.server !== 'archives' && !g.accessedInArchives(t)
        ? [
            {
              kind: 'choice',
              ...labeled(trash),
              pickVerb: 'Trash',
              exec: () => neutral.resolve({ g, p, before: g.flags.runnerTrash || 0 }, g.trash(t, true)),
            },
          ]
        : [],
    abilities: click(
      { effect: named('{n} agenda point', { n: 1 }), ...boardCosts.counter(3, 'power'), cost: msg('{0} power', 3) },
      undefined,
      function* (g, p) {
        addCounters(g, p, 'power', -3)
        g.addToScore(p, R, 1)
      },
      (_g, p) => needCounter(p, 'power', 3),
    ),
  },
  reboot_snikr: { runnerPayoff: { draw: true }, when: { turnEnd: g => own(g) && !!g.flags.runnerTrash }, on: { turnEnd: oneCard } },
  reboot_negative_space: { ai: { utilityMemory: 2 }, mod: { utilityMemory: () => 2 } },
  reboot_lab_rat: {
    ai: { counterPayout: { credits: 2, counter: 'power', handPenalty: 5 } },
    install: place(5),
    mod: { handSize: (_g, p) => -(p.counters.power || 0) },
    ...turn(function* (g, p) {
      const n = addCounters(g, p, 'power', -1)
      g.gain(R, 2, p)
      if (!n) return yield* g.trash(p)
    }),
  },
  reboot_calling_card: {
    ai: { delayedRunReward: 6 },
    install: function* (g, p) {
      addCounters(g, p, 'power', 3)
      return yield* pickServer({ g, p })
    },
    choice: (g, p) => {
      const site = g.servers.find(s => p.marks['server:' + s.id])
      return site ? { server: site.id, effect: cash(6) } : undefined
    },
    when: { turnStart: own, runEnd: (g, p) => !!p.marks.calling && g.run!.successful },
    on: {
      turnStart: function* (g, p) {
        if (addCounters(g, p, 'power', -1)) return
        const server =
          Object.keys(p.marks)
            .find(k => k.startsWith('server:'))
            ?.slice(7) || ''
        return yield* call.resolve({ g, p, server }, g.trash(p))
      },
      runEnd: earn(6),
    },
  },
}
