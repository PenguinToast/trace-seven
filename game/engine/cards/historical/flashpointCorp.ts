import { suggestAmount } from '../shared/amountSuggestions.ts'
import { creditFund, depositCredits } from '../shared/creditFunds.ts'
import { namedSub, stampPrefix } from '../../encounterSubs.ts'
import { nameCard } from '../../cardPool.ts'
import { cards } from '../../../catalog.ts'
import {
  type CardContext,
  type Decision,
  type Definition,
  type Effect,
  type Flow,
  type Game,
  type Piece,
  type TraceRule,
} from '../../api.ts'
import { ask, cardRule, domainQuestion, reply } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import type { Match } from '../../match.ts'
import { cardName, joinMessages, labeled, msg, opaque } from '../../messages.ts'
import { def, printed } from '../../pieces.ts'
import { needPayment, tagCount } from '../../requirements.ts'
import { canRez } from '../../rez.ts'
import { ability, C, cashOut, firstInstalledCorpTrash, gain, ice, paidTrap, R } from '../shared/assets.ts'
import { first } from '../shared/characters.ts'
import { threatened } from '../shared/corpTiming.ts'
import { addCounters } from '../shared/counters.ts'
import { amounts, central, needTag, resolveTrace } from '../shared/events.ts'
import { adv, core } from '../shared/ice.ts'
import { moveGrid } from '../shared/resources.ts'
import { selectCards, shuffleIntoRD } from '../shared/selection.ts'

type Target = CardContext & { t: Piece }
type Count = CardContext & { n: number }
const trash = msg('Trash this card'),
  payTwo = msg('Pay {0}₡', 2),
  spend = msg('spend how many credits?')
const attacked = (g: Game, p: Piece) => g.run?.server === p.server
const paidMove = cardRule('georgia_emelyov', ({ g, p }: CardContext) => moveGrid(g, p), { owns: child => child.paying })
const trace = (print: string, base: number, result: TraceRule): Definition => ({
  traces: { play: result },
  play: resolveTrace({ print }, base),
})
const ctm = ask(
  { card: 'nbn_controlling_the_message', choose: 'trace' },
  ({ g, p }: CardContext) => g.yes(C, msg('Trace {0}', 4), p, 'optional'),
  function* ({ g, p }, yes): Flow {
    if (yes) return yield* resolveTrace({ print: 'nbn_controlling_the_message' }, 4)(g, p)
  },
)
const outOfFaction = (g: Game, t: Piece) =>
  !printed(t) || t.card.faction.startsWith('neutral') || t.card.faction !== g.runner.identity.card.faction
const target = (card: string, filter: (g: Game, t: Piece) => boolean, bounce = false, corp = false): Effect => {
  const choose = ask(
    { card, choose: 'target' },
    ({ g, p }: CardContext) =>
      g.pick(
        C,
        bounce ? msg('Return a card to the grip') : msg('Trash'),
        [...g.rig, ...(corp ? g.installed(C) : [])].filter(t => filter(g, t)),
        false,
        p,
        { purpose: bounce ? 'recover' : 'trash' },
      ),
    function* ({ g }, t): Flow {
      if (t) return yield* bounce ? g.uninstall(t, 'hand') : g.trashMany([t], C)
    },
  )
  return (g, p) => choose({ g, p })
}
const report = selectCards(
  'special_report',
  ({ g, p }: CardContext) => ({
    side: C,
    focus: p,
    verb: 'Shuffle',
    pieces: g.corp.hand,
    prompt: msg('Shuffle up to {0} from HQ into R&D', g.corp.hand.length),
    count: Infinity,
    optional: true,
  }),
  function* ({ g }, targets): Flow {
    for (const t of targets) g.move(t, 'deck', C, 'shuffle')
    g.shuffle(C, { from: 'hand', count: targets.length })
    return yield* g.draw(C, targets.length)
  },
)
const ciStart = ask(
  { card: 'c_i_fund', choose: 'deposit' },
  ({ g, p }: CardContext) => g.choose(C, spend, amounts(Math.min(3, g.corp.credits)), p),
  depositCredits,
)
const ciCash = cardRule(
  'c_i_fund',
  function* ({ g, p, cash }: CardContext & { cash?: number }): Flow {
    if (cash !== undefined) {
      g.gain(C, cash, p)
      return
    }
    return yield* ciCash.resolve({ g, p, cash: p.counters.credit || 0 }, g.trashAsCost(p))
  },
  { owns: child => child.paying || child.trash },
)
const liquidCash = cardRule('liquidation', ({ g, p, n }: Count) => g.gainFrom(p, n * 3), { owns: child => child.trash })
const liquid = selectCards(
  'liquidation',
  ({ g, p }: CardContext) => ({
    side: C,
    focus: p,
    verb: 'Trash',
    pieces: g.installed(C).filter(t => t.rezzed && !def(t).noUninstall),
    prompt: msg('Trash'),
    count: Infinity,
    optional: true,
    purpose: 'trash',
    gain: 3,
  }),
  ({ g, p }, targets) => liquidCash.resolve({ g, p, n: targets.length }, g.trashMany(targets, C)),
)
const resources = (g: Game) => g.rig.filter(t => printed(t)?.type === 'resource')
const prevention = cardRule(
  'financial_collapse',
  function* ({ g, p, t }: Target): Flow {
    // Older checkpoints may already have opened a Fall Guy prevention window.
    if (t.zone === 'installed') g.gain(R, -2 * resources(g).length, p)
  },
  { owns: child => child.trash },
)
const collapse = ask(
  { card: 'financial_collapse', choose: 'prevent' },
  ({ g, p }: CardContext) =>
    g.pick(R, msg('Trash a resource'), resources(g), true, p, {
      purpose: 'trash',
      declineLabel: msg('Lose {0}₡', resources(g).length * 2),
    }),
  function* ({ g, p }, t): Flow {
    if (t) return yield* prevention.resolve({ g, p, t }, g.trashMany([t], R, g.legacyChoices ? undefined : 'cost'))
    g.gain(R, -2 * resources(g).length, p)
  },
)
const prisecHit = cardRule('prisec', ({ g, p }: CardContext) => g.damage(1, 'meat', p), { owns: child => child.tag })
const lock = domainQuestion(
  { card: 'ark_lockdown', choose: 'name' },
  ({ g, p }: CardContext) =>
    nameCard(g, p, 'heap', { historical: true }),
  reply(function* ({ g }: CardContext, { decision, index }: { decision: Decision; index: number }): Flow {
    const id = decision.options[index].id!
    g.log(L.corp(L.text('Corp names {card}', { card: L.card(cards[id]) })))
    for (const t of g.runner.discard.filter(q => q.id === id)) g.removeFromGame(t)
  }),
  true,
)
const beta = selectCards(
  'hellion_beta_test',
  ({ g, p }: CardContext) => ({
    side: C,
    focus: p,
    prompt: msg('Trash'),
    verb: 'Trash',
    count: 2,
    pieces: [...g.rig, ...g.installed(C)].filter(t => printed(t)?.type !== 'program'),
  }),
  ({ g }, qs) => g.trashMany(qs, C),
)
const alexa = cardRule(
  'alexa_belsky',
  function* ({ g, p, n }: CardContext & { n?: number }): Flow {
    if (n === undefined) return yield* preventShuffle({ g, p })
    const shuffle = g.corp.hand.slice()
    for (let i = 0; i < Math.floor(n / 2) && shuffle.length; i++) shuffle.splice(g.random(shuffle.length), 1)
    for (const t of shuffle) g.move(t, 'deck', C, 'shuffle')
    g.shuffle(C, { from: 'hand', count: shuffle.length })
  },
  { owns: child => child.trash || child.paying },
)
const preventShuffle = ask(
  { card: 'alexa_belsky', choose: 'prevent' },
  ({ g, p }: CardContext) => {
    const max = g.money(R)
    const keep = (n: number) => Math.min(g.corp.hand.length, Math.floor(n / 2))
    const offers = suggestAmount(amounts(max), 2 * keep(max), n =>
      joinMessages([msg('Pay {0}₡', n), msg('HQ'), msg('Keep {0}', keep(n))]))
    return g.choose(R, spend, offers, p)
  },
  ({ g, p }, n) => alexa.resolve({ g, p, n }, g.fund(R, n)),
)
const poor = (g: Game) => (g.runner.credits < 6 ? undefined : msg('Runner needs fewer than 6₡.'))
const wetwork = ask(
  { card: 'wetwork_refit', choose: 'bioroid' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Choose ice'),
      ice(g).filter(t => t.rezzed && g.subtype(t, 'bioroid')),
      false,
      p,
    ),
  function* ({ g, p }, t): Flow {
    if (t) {
      g.host(t, p)
      stampPrefix(g, p)
    }
  },
)
const architects = ask(
  { card: 'haas_bioroid_architects_of_tomorrow', choose: 'rez' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Rez'),
      g.installed(C).filter(t => g.subtype(t, 'bioroid') && canRez(g as Match, t, 4)),
      true,
      p,
    ),
  function* ({ g }, t): Flow {
    if (t) return yield* g.rez(t, 4)
  },
)
const relocate = selectCards(
  'hasty_relocation',
  ({ g, p }: CardContext) => ({
    side: C,
    prompt: msg('Top of R&D'),
    verb: 'Top',
    count: 3,
    pieces: g.corp.hand,
    focus: p,
  }),
  function* ({ g }, qs): Flow {
    for (const q of qs.reverse()) g.move(q, 'deck')
  },
)
const hasty = cardRule('hasty_relocation', (data: CardContext) => relocate(data), { owns: child => child.draw })
const preempt = shuffleIntoRD('preemptive_action', 'discard', (_data: CardContext) => ({ count: 3 }))
const friends = cardRule(
  'friends_in_high_places',
  function* (data: Count): Flow {
    if (data.n) return yield* friend(data)
  },
  { owns: child => child.install },
)
const friend = ask(
  { card: 'friends_in_high_places', choose: 'install' },
  ({ g, p }: Count) =>
    g.pick(
      C,
      msg('Choose a card to install'),
      g.corp.discard.filter(t => g.canInstall(t)),
      true,
      p,
    ),
  function* ({ g, p, n }, t): Flow {
    if (t) return yield* friends.resolve({ g, p, n: n - 1 }, g.install(t))
  },
)
const hand = ask(
  { card: 'nihongai_grid', choose: 'hq' },
  ({ g, p, t }: Target) => g.pick(C, msg('Swap with {0}', cardName(t)), g.corp.hand, false, p),
  function* ({ g, t }, q): Flow {
    if (q) {
      const index = g.corp.deck.indexOf(t)
      g.move(t, 'hand', C, 'privateSwap')
      g.move(q, 'deck', C, 'privateSwap')
      g.corp.deck.splice(0, 1)
      g.corp.deck.splice(index, 0, q)
    }
  },
)
const top = ask(
  { card: 'nihongai_grid', choose: 'rd' },
  ({ g, p }: CardContext) =>
    g.pick(C, msg('Swap'), g.corp.deck.slice(0, 5), true, p, { fromTop: g.corp.deck.slice(0, 5) }),
  function* (data, t): Flow {
    if (t) return yield* hand({ ...data, t })
  },
)
const nihongai = ask(
  { card: 'nihongai_grid', choose: 'look' },
  ({ g, p }: CardContext) => g.yes(C, msg('Top of R&D'), p, 'optional'),
  function* (data, yes): Flow {
    if (yes) {
      data.g.lookAtTop(C, data.g.corp.deck.slice(0, 5))
      return yield* top(data)
    }
  },
)
const anson = ask(
  { card: 'anson_rose', choose: 'amount' },
  ({ g, p, t }: Target) => {
    const max = adv(p)
    const ice = def(t)
    const limit = ice.maxPrintedBreak
    const threshold = typeof limit === 'object' ? limit.advancement : undefined
    const first = !adv(t) && g.activeCards(C).some(q => def(q).boostsAdvancedIce?.(q, t))
    // Meet a known threshold, otherwise conserve counters for future rezzes.
    // A rez discount alone is too late to improve this rez.
    const useful = threshold !== undefined ? Math.max(0, threshold - adv(t, g)) : Number(!!ice.advanceable && !ice.cost)
    const preferred = Math.min(max, Math.max(Number(first), useful))
    return g.choose(C, msg('Move advancement counters'),
      suggestAmount(amounts(max), preferred, n => L.counter(n, 'advancement')), p)
  },
  function* ({ g, p, t }, n): Flow {
    if (n) g.moveAdvancement(p, t, n)
  },
)
const remotes = (g: Game, t: Piece) =>
  g.destinations(t).filter(s => !central.includes(s.id) && !s.id.startsWith('host/'))
const remote = ask(
  { card: 'psychokinesis', choose: 'remote' },
  ({ g, t }: Target) => g.installDestination(t, msg('Choose a server'), remotes(g, t)),
  ({ g, t }, server) => g.install(t, server),
)
const psycho = ask(
  { card: 'psychokinesis', choose: 'card' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Choose a card to install'),
      g.corp.deck.slice(0, 5).filter(q => q.card.type !== 'ice' && g.canInstall(q) && remotes(g, q).length),
      true,
      p,
      { fromTop: g.corp.deck.slice(0, 5) },
    ),
  function* (data, t): Flow {
    if (t) return yield* remote({ ...data, t })
  },
)
const bryan = ask(
  { card: 'bryan_stinson', choose: 'transaction' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Choose a card to play.'),
      g.corp.discard.filter(
        t => t.card.type === 'operation' && g.subtype(t, 'transaction') && !def(t).playRestriction?.(g, t),
      ),
      false,
      p,
    ),
  function* ({ g }, t): Flow {
    if (t) return yield* (g as Match).operation(t, 0, true, true)
  },
)
const nasx = ask(
  { card: 'nasx', choose: 'amount' },
  ({ g, p }: CardContext) => g.choose(C, spend, amounts(Math.min(2, g.corp.credits)), p),
  function* ({ g, p }, n): Flow {
    if (n) {
      g.gain(C, -n, p)
      addCounters(g, p, 'power', n)
    }
  },
)

const failedRunNet = 1
const firstRunCredits = 1
export const flashpointCorp: Record<string, Definition> = {
  hyoubu_research_facility: {
    when: { secretBid: g => g.flags.psiGames === 1 },
    on: {
      secretBid: function* (g, p) {
        g.gain(C, g.flags.secretCorp, p)
      },
    },
  },
  georgia_emelyov: {
    ai: { failedRunNet },
    when: { runEnd: (g, p) => attacked(g, p) && !g.run!.successful },
    on: { runEnd: (g, p) => g.damage(failedRunNet, 'net', p) },
    abilities: ability(
      { cost: payTwo, effect: msg('Move') },
      msg('Move'),
      0,
      (g, p) => paidMove.resolve({ g, p }, g.fund(C, 2)),
      g => needPayment(g, C, 2),
    ),
  },
  watchdog: { mod: { rezCost: (g, _p, t) => (t?.card.type === 'ice' && !g.flags.iceRezzed ? -tagCount(g) : 0) } },
  hard_hitting_news: {
    remembersRuns: true,
    playRestriction: g => (g.flags.lastRuns ? undefined : msg('Runner must have made a run last turn.')),
    ...trace('hard_hitting_news', 4, {
      consequenceMessage: msg('Give {0} tags', 4),
      success: (g, p) => g.tag(4, false, p),
    }),
  },
  nbn_controlling_the_message: {
    oncePerTrash: true,
    when: { trash: firstInstalledCorpTrash },
    on: { trash: (g, p) => ctm({ g, p }) },
    traces: { play: { consequenceMessage: msg('Give {0} tag', 1), success: (g, p) => g.tag(1, true, p) } },
  },
  stock_buy_back: { play: (g, p) => g.gainFrom(p, g.runner.scored.length * 3) },
  sandburg: {
    mod: {
      strength: (g, _p, t) => (t?.card.type === 'ice' && g.corp.credits >= 10 ? Math.floor(g.corp.credits / 5) : 0),
    },
  },
  enforcing_loyalty: trace('enforcing_loyalty', 3, {
    consequenceMessage: msg('Trash'),
    success: target('enforcing_loyalty', outOfFaction, false, true),
  }),
  hatchet_job: trace('hatchet_job', 5, {
    consequenceMessage: msg('Return a card to the grip'),
    success: target('hatchet_job', (g, t) => !g.subtype(t, 'virtual'), true),
  }),
  special_report: { play: (g, p) => report({ g, p }) },
  c_i_fund: {
    ...creditFund(ciStart),
    abilities: ability(
      { cost: joinMessages([payTwo, trash]), effect: msg('Take {0}₡', opaque('X')) },
      msg('Trash'),
      0,
      (g, p) => ciCash.resolve({ g, p }, g.fund(C, 2)),
      g => needPayment(g, C, 2),
    ),
  },
  liquidation: { play: (g, p) => liquid({ g, p }) },
  weyland_consortium_builder_of_nations: first(
    'Meat damage',
    'encounterEnd',
    (g, p) => g.damage(1, 'meat', p),
    (g, _p, t) => !!t && (adv(t, g) > 0 || !!g.run?.boosts.advancedBeforeUninstall),
  ),
  financial_collapse: {
    playRestriction: g => (g.runner.credits < 6 ? msg('Runner needs at least 6₡.') : undefined),
    play: (g, p) => collapse({ g, p }),
  },
  prisec: {
    access: function* (g, p) {
      if (p.zone === 'installed') return yield* spring(g, p)
    },
    ambush: (g, p) => prisecHit.resolve({ g, p }, g.tag(1, false, p)),
  },
  ark_lockdown: { play: (g, p) => lock({ g, p }) },
  hellion_beta_test: {
    playRestriction: g => (g.flags.lastAccessTrash ? undefined : msg('Requires an access trash last turn.')),
    ...trace('hellion_beta_test', 2, {
      consequenceMessage: msg('Trash'),
      success: (g, p) => beta({ g, p }),
      failure: g => g.badPublicity(1),
    }),
  },
  jinteki_potential_unleashed: {
    ai: { millOnNetDamage: 1 },
    when: { damage: g => !!g.flags.netDamage },
    on: { damage: g => g.trashMany(g.runner.deck.slice(0, 1), C) },
  },
  alexa_belsky: {
    abilities: ability({ cost: trash, effect: msg('Shuffle') }, msg('Trash'), 0, (g, p) =>
      alexa.resolve({ g, p }, g.trashAsCost(p)),
    ),
  },
  observe_and_destroy: {
    playRestriction: poor,
    payExtraRestriction: g => g.runner.tags ? undefined : msg('Remove 1 tag'),
    payExtra: (g, p) => g.removeTags(1, p),
    play: target('observe_and_destroy', () => true, false, true),
  },
  service_outage: { ai: { firstRunCredits }, runCost: g => g.active === R && !g.flags.runs ? firstRunCredits : 0 },
  boom: {
    playRestriction: g => (tagCount(g) >= 2 ? undefined : msg('Requires 2 tags.')),
    play: (g, p) => g.damage(7, 'meat', p),
    ai: { tagDamage: { max: 7, minimum: 2, type: 'meat' } },
  },
  door_to_door: {
    when: { turnStart: g => g.active === R },
    on: { turnStart: resolveTrace({ print: 'door_to_door' }, 1) },
    traces: {
      play: {
        consequenceMessage: joinMessages([msg('Give {0} tag', 1), msg('{0} meat damage', 1)], ' / '),
        success: (g, p) => (needTag(g) ? g.tag(1, false, p) : g.damage(1, 'meat', p)),
      },
    },
  },
  scarcity_of_resources: { mod: { installCost: (_g, _p, t) => (t?.card.type === 'resource' ? 2 : 0) } },
  wetwork_refit: {
    hostedCondition: true,
    play: (g, p) => wetwork({ g, p }),
    encounterGrantedSub: namedSub(["granted", "wetwork"], { origin: 'before', ...labeled(msg('{0} core damage', 1)), effect: core() }),
  },
  haas_bioroid_architects_of_tomorrow: first(
    'Rez',
    'passIce',
    (g, p) => architects({ g, p }),
    // A bypassed ice was rezzed when passed, even if Capybara
    // has since resolved its bypass reaction and derezzed it.
    (g, _p, t) => !!t && (t.rezzed || !!(g.run?.pastIce?.bypassed && g.run.pastIce.uid === t.uid)) &&
      g.subtype(t, 'bioroid'),
  ),
  fumiko_yamamori: {
    when: { secretBid: g => g.flags.secretCorp !== g.flags.secretRunner },
    on: { secretBid: (g, p) => g.damage(1, 'meat', p) },
  },
  hasty_relocation: {
    payExtraRestriction: g => (g.corp.deck.length ? undefined : msg('No eligible card')),
    payExtra: g => g.trashAsCost(g.corp.deck[0]),
    play: (g, p) => hasty.resolve({ g, p }, g.draw(C, 3)),
  },
  drone_screen: {
    when: { runStart: (g, p) => attacked(g, p) && !needTag(g) },
    on: { runStart: resolveTrace({ print: 'drone_screen' }, 3) },
    traces: {
      play: {
        consequenceMessage: msg('{0} meat damage', 1),
        success: (g, p) => (g as Match).damage(1, 'meat', p, false, false),
      },
    },
  },
  chief_slee: {
    on: {
      encounterEnd: function* (g, p) {
        addCounters(g, p, 'power', g.run!.subs.filter(s => !s.broken).length)
      },
    },
    abilities: ability(
      { cost: msg('{0} power counters', 5), effect: msg('{0} meat damage', 5) },
      msg('{0} meat damage', 5),
      1,
      function* (g, p) {
        addCounters(g, p, 'power', -5)
        return yield* g.damage(5, 'meat', p)
      },
      (_g, p) => (p.counters.power >= 5 ? undefined : msg('{0} power counters', 5)),
    ),
  },
  best_defense: { play: target('best_defense', (g, t) => !!printed(t) && (t.card.cost ?? 0) <= tagCount(g)) },
  preemptive_action: {
    play: function* (g, p) {
      g.removeFromGame(p)
      yield* preempt({ g, p })
    },
  },
  friends_in_high_places: { play: (g, p) => friend({ g, p, n: 2 }) },
  manta_grid: {
    smartRez: threatened,
    when: { runEnd: (g, p) => attacked(g, p) && g.run!.successful && (!g.runner.clicks || g.runner.credits < 6) },
    on: {
      runEnd: function* (g) {
        g.flags.nextClicks = (g.flags.nextClicks || 0) + 1
      },
    },
  },
  nihongai_grid: {
    smartRez: threatened,
    when: { success: (g, p) => attacked(g, p) && (g.runner.credits < 6 || g.runner.hand.length < 2) },
    on: { success: (g, p) => nihongai({ g, p }) },
  },
  anson_rose: {
    when: { turnStart: g => g.active === C, rez: (_g, p, t) => t?.card.type === 'ice' && adv(p) > 0 },
    on: {
      turnStart: function* (g, p) {
        g.placeAdvancement(p, 1, p)
      },
      rez: (g, p, t) => anson({ g, p, t: t! }),
    },
  },
  enforced_curfew: { mod: { opposingHandSize: () => -1 } },
  violet_level_clearance: {
    play: function* (g, p) {
      g.gain(C, 8, p)
      return yield* g.draw(C, 4)
    },
  },
  psychokinesis: {
    play: function* (g, p) {
      g.lookAtTop(C, g.corp.deck.slice(0, 5))
      return yield* psycho({ g, p })
    },
  },
  bryan_stinson: {
    abilities: ability({ effect: msg('Choose a card to play.') }, msg('Play'), 1, (g, p) => bryan({ g, p }), poor),
  },
  nasx: {
    when: { turnStart: g => g.active === C },
    on: { turnStart: gain(1), cardIncome: (g, p) => nasx({ g, p }) },
    abilities: cashOut(1, p => 2 * (p.counters.power || 0)),
  },
}
const spring = paidTrap('prisec', 2)
