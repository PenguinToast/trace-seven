import { hostedCredits } from '../shared/hostedCredits.ts'
import { choosePrints, type CardContext, type Definition, type Effect, type Flow, type Game, type Piece, type Site } from '../../api.ts'
import { cardPool } from '../../cardPool.ts'
import { ask, cardRule } from '../../effects.ts'
import { counter } from '../../logMessages.ts'
import { labeled, msg, joinMessages } from '../../messages.ts'
import { central, centralIds } from '../../state.ts'
import { addCounters } from '../shared/counters.ts'
import { placeOnDeck } from '../shared/deck.ts'
import { source } from '../shared/gateway.ts'
import { runAt, runOn } from '../shared/runs.ts'
import { pickGroup, selectCards } from '../shared/selection.ts'
import { stackSearch } from '../shared/stackSearch.ts'
import { flip } from './flip.ts'

const R = 'runner', C = 'corp'
const main = (s: Site) => s.id === 'hq' || s.id === 'rd'
const success = (g: Game, p: Piece) => source(g, p) && !!g.run?.successful
const rdAccesses = (g: Game) => g.run?.flags.rdAccessed ?? 0
const inHeap = (g: Game, p: Piece) => p.zone === 'discard' && !g.mod('lockHeap')
const toGrip: Effect = function* (g, p) {
  if (p.zone === 'discard') g.move(p, 'hand')
}
const onScore = (d: Definition): Definition => ({
  ...d, discardTriggers: ['score'],
  when: { ...d.when, score: inHeap },
  on: { ...d.on, score: toGrip },
})
const createThree = (id: string): Definition => ({
  ai: { createEvents: { id, copies: 3 } },
  play: function* (g) {
    for (let i = 0; i < 3; i++) g.createEvent(id)
  },
})
const oneLoss: Effect = function* (g, p) {
  if (g.corp.credits) g.gain(C, -1, p)
}
const dots = cardRule('reboot_connect_the_dots', ({ g, p }: CardContext) => g.makeRun('rd', p), child => child.draw)
const truth = cardRule('reboot_moment_of_truth', function* ({ g, p }: CardContext) {
  g.gain(R, 7, p)
}, child => child.trash)
const repurpose = selectCards('reboot_repurpose', ({ g, p }: CardContext) => ({
  side: R, focus: p, pieces: g.installed(R), count: 3,
  prompt: msg('Trash {0} installed cards', 3), verb: 'Trash', purpose: 'trash',
}), ({ g }, selected) => g.trashCosts(selected))

const attach = cardRule('reboot_cloudburst', function* ({ g, p, t }: CardContext & { t: Piece }) {
  if (t.zone === 'installed') g.host(t, p)
}, child => child.install)
function searchInstall(id: string, cloud: boolean) {
  const pick = stackSearch(id, ask({ card: id, choose: 'stack-install' },
    ({ g, p, n }: CardContext & { n: number }) => g.pick(R, msg('Choose a card to install'),
      g.runner.deck.filter(t => (cloud ? g.subtype(t, 'cloud') && g.subtype(t, 'icebreaker') :
        t.card.type === 'hardware') && g.canInstall(t, n)), true, p, {
        installDiscount: n, declineLabel: 'Shuffle only',
      }),
    function* ({ g, p, n }, t) {
      if (t) g.move(t, 'other')
      g.shuffle(R)
      if (!t) return
      const install = g.install(t, undefined, n)
      if (cloud) return yield* attach.resolve({ g, p, t }, install)
      return yield* install
    }))
  return (g: Game, p: Piece) => pick({ g, p, n: cloud ? 0 : rdAccesses(g) })
}

const mixerSelect = selectCards('reboot_company_mixer', ({ g, p }: CardContext) => ({
  side: R, focus: p, pieces: g.runner.hand, count: g.runner.hand.length,
  optional: true, verb: 'Bottom', prompt: msg('Bottom of stack'), purpose: 'order',
}), function* ({ g }, selected) {
  for (const t of selected) placeOnDeck(g, t, 'bottom')
  if (selected.length) return yield* g.draw(R, selected.length)
})
const mixer = cardRule('reboot_company_mixer', mixerSelect, child => child.draw)
const discountInstall = ask({ card: 'reboot_multitasking', choose: 'install' },
  ({ g, p }: CardContext & { second?: true }) =>
    g.pick(R, msg('Choose a card to install'), g.runner.hand.filter(t =>
      (t.card.type === 'hardware' || t.card.type === 'resource') && g.canInstall(t, 2)),
    true, p, { installDiscount: 2 }),
  function* ({ g, p, second }, t): Flow {
    if (!t) return
    const install = g.install(t, undefined, 2)
    if (second) return yield* install
    return yield* multitask.resolve({ g, p }, install)
  })
const multitask = cardRule('reboot_multitasking',
  (data: CardContext) => discountInstall({ ...data, second: true }), child => child.install)

const badSeed = ask({ card: 'reboot_bad_seed', choose: 'virus' },
  ({ g, p }: CardContext) => g.pick(R, msg('Place 1 virus counter here.'), g.installed(C), false, p),
  function* ({ g, p }, target) {
    if (target) addCounters(g, target, 'virus', 1, p)
  })

// Only the five revealed copies qualify. Keep them in the stack until
// chosen, and recheck eligibility after any intervening payment reaction.
type Revealed = CardContext & { remaining: Piece[] }
const stakeoutPay = cardRule('reboot_stakeout', function* ({ g, p, remaining, t }: Revealed & { t: Piece }): Flow {
  if (t.zone === 'deck') g.move(t, 'hand')
  return yield* stakeoutNext({ g, p, remaining })
}, (child, { p }) => child.pays(R, p, 1, 'ability'))
const stakeoutPick = ask({ card: 'reboot_stakeout', choose: 'grip' },
  ({ g, p, remaining }: Revealed) =>
    g.pick(R, joinMessages([msg('Pay {0}₡', 1), msg('Add to grip')]), remaining, true, p),
  function* ({ g, p, remaining }, t): Flow {
    if (!t) return g.shuffle(R)
    return yield* stakeoutPay.resolve({ g, p, t, remaining: remaining.filter(q => q !== t) },
      g.fund(R, 1, { purpose: 'ability', target: p }))
  })
function* stakeoutNext({ g, p, remaining }: Revealed): Flow {
  remaining = remaining.filter(q => q.zone === 'deck')
  if (remaining.length && g.money(R, 'ability', p) > 0) return yield* stakeoutPick({ g, p, remaining })
  g.shuffle(R)
}

const popularRun = runOn('reboot_by_popular_demand')
const popular = cardRule('reboot_by_popular_demand', function* ({ g, p, left }: CardContext & { left: number }): Flow {
  if (left === 0) return
  return yield* popular.resolve({ g, p, left: left - 1 }, popularRun(g, p))
}, {
  // Keep the count even on the last run. A save with a missing owner
  // cannot silently turn an earlier run into the final one.
  owns: child => child.running || child.choice === 'run-server',
  allows: (child, { left }) => [0, 1, 2, 3].includes(left) && (child.running || child.choice === 'run-server'),
})

const mako = 'reboot_mako_shuusei_black_sheep'
const sabotages = (g: Game, p: Piece) => {
  const used = new Set(g.hosted(p).map(t => t.id))
  return cardPool(g).all.filter(c => c.type === 'event' && c.subtypes.includes('sabotage') && !used.has(c.id))
}
const hostSabotage = ask({ card: mako, choose: 'create' },
  (ctx: CardContext) => {
    const { g, p } = ctx
    const remaining = sabotages(g, p)
    const picked = g.hosted(p).map(t => t.uid)
    return choosePrints(R, msg('Choose different sabotage events to host facedown.'), remaining, p, undefined, {
      group: pickGroup(ctx, 'Host', true),
      progress: { limit: Math.min(5, picked.length + remaining.length), picked },
    })
  },
  function* (ctx, index): Flow {
    const { g, p } = ctx
    g.createEvent(sabotages(g, p)[index].id, p)
    if (g.hosted(p).length < 5 && sabotages(g, p).length) return yield* hostSabotage(ctx)
  })
const playSabotage = ask({ card: mako, choose: 'play' },
  ({ g, p }: CardContext) =>
    g.pick(R, msg('Play an event'), g.hosted(p).filter(t => g.canPlay(t)), true, p, { hint: msg('−{0}', counter(p.counters.virus, 'virus')) }),
  function* ({ g, p }, t) {
    if (!t) return
    addCounters(g, p, 'virus', -p.counters.virus)
    return yield* g.play(t)
  })

export const runnerEvents: Record<string, Definition> = {
  reboot_on_the_trail: {
    ai: { chargeOnCentralSuccess: 3 },
    when: { success: g => central(g.run?.server) && centralIds.reduce((n, s) => n + (g.flags['success:' + s] || 0), 0) === 1 },
    on: { success: (g, p) => hostedCredits(g, p, { kind: 'trail', follow: () => flip(g, p, 'reboot_moment_of_truth') }) },
  },
  reboot_moment_of_truth: {
    ai: { stealBonus: { credits: 7, draw: 0 } },
    front: 'reboot_on_the_trail',
    on: { steal: (g, p) => truth.resolve({ g, p }, g.trash(p)) },
  },
  reboot_connect_the_dots: onScore({
    ai: { runLane: 'rd', drawBeforeRun: 1, runIncome: { perAccess: 1 } },
    play: Object.assign((g: Game, p: Piece) => dots.resolve({ g, p }, g.draw(R, 1)), { runQuote: runAt('rd').runQuote }),
    when: { runEnd: source }, on: { runEnd: function* (g, p) { g.gain(R, rdAccesses(g), p) } },
  }),
  reboot_for_the_laughs: onScore({
    ai: { runLane: 'hq', freeAccessTrash: 'firstHQ' },
    play: runAt('hq'),
    when: { access: (g, p, t) => source(g, p) && t?.zone === 'hand' },
    on: { access: function* (_g, p) { p.marks.hqAccessed = (p.marks.hqAccessed || 0) + 1 } },
    accessAbilities: (g, p, t) => source(g, p) && t.zone === 'hand' && p.marks.hqAccessed === 1 ? [{
      kind: 'choice', ...labeled(msg('Trash this card')), pickVerb: 'Trash', exec: () => g.trash(t, true),
    }] : [],
  }),
  reboot_futureproofing: {
    ai: { runLane: 'main', breakerBankOnSuccess: 7 },
    play: runOn('reboot_futureproofing', main), when: { runEnd: success },
    on: { runEnd: function* (g, p) {
      flip(g, p, 'reboot_epiph4ny')
      if (!g.canInstall(p, Infinity)) return
      delete p.marks.resolving
      return yield* g.install(p, undefined, Infinity)
    } },
  },
  reboot_epiph4ny: {
    ai: { runCredit: 'breaker' },
    front: 'reboot_futureproofing',
    install: function* (g, p) { g.store(p, 7, 'install') },
    creditFor: (g, _p, purpose, t) => (purpose === 'install' || purpose === 'ability') && !!t && g.subtype(t, 'icebreaker'),
  },
  reboot_repurpose: {
    ai: { drawBySacrifice: { cards: 3, draw: 7 } },
    payExtraRestriction: g => g.installed(R).length < 3 ? msg('Trash {0} installed cards', 3) : undefined,
    payExtra: (g, p) => repurpose({ g, p }), play: g => g.draw(R, 7),
  },
  reboot_cloudburst: {
    ai: { stackBreakerSubtype: 'cloud' },
    play: searchInstall('reboot_cloudburst', true),
    hostedCondition: true, mod: { strength: (_g, p, t) => +(!!t && p.host === t) },
  },
  reboot_stolen_contacts: createThree('easy_mark'),
  reboot_smashing_spree: createThree('reboot_demolition_run'),
  reboot_fuzzing: createThree('tinkering'),
  reboot_reverse_engineering: {
    ai: { runLane: 'rd', runInstall: { from: 'stack', types: ['hardware'], count: 1, discount: 'accesses' } },
    play: runAt('rd'), when: { runEnd: success },
    on: { runEnd: searchInstall('reboot_reverse_engineering', false) },
  },
  reboot_company_mixer: onScore({ ai: { cycleGrip: true }, play: (g, p) => mixer.resolve({ g, p }, g.draw(R, 1)) }),
  reboot_multitasking: {
    ai: { runLane: 'main', runInstall: { from: 'grip', types: ['hardware', 'resource'], count: 2, discount: 2 } },
    play: runOn('reboot_multitasking', main), when: { runEnd: success },
    on: { runEnd: (g, p) => discountInstall({ g, p }) },
  },
  [mako]: {
    ai: { centralSabotage: true },
    when: { openingStack: (_g, p, t) => p === t, runEnd: g => !!g.run?.successful && central(g.run.server) },
    on: {
      openingStack: (g, p) => hostSabotage({ g, p }),
      runEnd: function* (g, p) {
        if (addCounters(g, p, 'virus') >= 4 && g.hosted(p).some(t => g.canPlay(t)))
          return yield* playSabotage({ g, p })
      },
    },
  },
  reboot_market_disruption: {
    ai: { refill: { credits: 2 }, drainCorp: 2 },
    play: function* (g, p) { g.gain(R, 2, p); g.gain(C, -Math.min(2, g.corp.credits), p) },
  },
  reboot_downsizing: { ai: { drainOnAdvance: 1 }, on: { advance: oneLoss, purge: oneLoss } },
  reboot_bad_seed: { ai: { refill: { credits: 4 }, virusTarget: 'corp' }, play: function* (g, p) {
    g.gain(R, 4, p)
    return yield* badSeed({ g, p })
  } },
  reboot_blue_monday: {
    ai: { setCredits: 3 },
    play: function* (g, p) { g.gain(R, -g.runner.credits, p); g.gain(R, 3, p) },
    discardTriggers: ['turnStart'],
    when: { turnStart: (g, p) => g.active === R && !g.runner.credits && inHeap(g, p) },
    on: { turnStart: toGrip },
  },
  reboot_stakeout: { ai: { selectFromStack: { look: 5, take: 5, cost: 1, freeSubtype: 'run' } }, play: function* (g, p) {
    const remaining = g.runner.deck.slice(0, 5)
    g.revealCards(R, remaining, { by: p })
    for (const t of remaining) if (t.card.type === 'event' && g.subtype(t, 'run')) g.move(t, 'hand')
    return yield* stakeoutNext({ g, p, remaining })
  } },
  reboot_by_popular_demand: {
    ai: { runsInSequence: 4 },
    play: Object.assign((g: Game, p: Piece) => popular.resolve({ g, p, left: 3 }, popularRun(g, p)),
      { runQuote: popularRun.runQuote }),
  },
}
