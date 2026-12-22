import { creditFund, depositCredits } from '../shared/creditFunds.ts'
import { type CardContext, type Definition, type Flow, type Game, type Piece, duringRun } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { boardCosts, preventDamage } from '../../actionTerms.ts'
import { activated, needCounter, needUnused } from '../../activated.ts'
import { cardName, labeled, msg, serverName, joinMessages } from '../../messages.ts'
import { def, printed } from '../../pieces.ts'
import { isTagged, needPayment } from '../../requirements.ts'
import {
  R,
  C,
  amounts,
  defineInstall,
  defineModes,
  needFirstAction,
  needAllCentrals,
  resolveTrace,
} from '../shared/events.ts'
import { click, gain, ice, ownerTurn, source, take } from '../shared/gateway.ts'
import { money, paid, pay, place, turn } from '../shared/rig.ts'
import { replaceBreach, runAt, runOn } from '../shared/runs.ts'
import { abilityDisplay, publicQuote } from '../shared/abilityDisplay.ts'
import { addCounters } from '../shared/counters.ts'
import { expose } from '../shared/expose.ts'
import { tags } from '../../logMessages.ts'
import { suggestAmount } from '../shared/amountSuggestions.ts'

type Target = CardContext & { t: Piece }
const trash = msg('Trash this card')
const paidTwo = (g: Game, p: Piece) => needPayment(g, R, 2, 'ability', p)
const mark = (g: Game, p: Piece) => {
  p.marks.used = g.serial
}
const damage = (g: Game) => ['net', 'meat', 'core'].map(k => 'damage:' + k).find(k => g.flags[k] > 0)
const weaken = ask(
  { card: 'null_whistleblower', choose: 'weaken' },
  ({ g, p }: Target) => g.pick(R, msg('Trash a card from the grip'), g.runner.hand, true, p, { purpose: 'trash' }),
  function* ({ g, p, t }, card) {
    if (card) {
      mark(g, p)
      const k = 'strength:' + t.uid
      g.run!.flags[k] = (g.run!.flags[k] || 0) - 2
      return yield* g.trashAsCost(card)
    }
  },
)
const tap = cardRule(
  'gpi_net_tap',
  function* ({ g, p, jack }: CardContext & { jack: boolean }): Flow {
    if (jack) return yield* g.jackOut()
    if (p.zone === 'installed') return yield* unhook({ g, p })
  },
  (child, data) => (data.jack ? child.trash : child.mechanic === 'expose' || child.event === 'expose'),
)
const unhook = ask(
  { card: 'gpi_net_tap', choose: 'jack-out' },
  ({ g, p }: CardContext) => g.yes(R, msg('Trash {0} to jack out?', cardName(p)), p),
  function* ({ g, p }, yes): Flow {
    if (yes) return yield* tap.resolve({ g, p, jack: true }, g.trashAsCost(p))
  },
)
const tapLook = ask(
  { card: 'gpi_net_tap', choose: 'expose' },
  ({ g, p }: Target) => g.yes(R, msg('Expose'), p),
  function* ({ g, p, t }, yes) {
    if (yes) return yield* tap.resolve({ g, p, jack: false }, expose(g, p, t))
    return yield* unhook({ g, p })
  },
)
const recurring = (g: Game) =>
  [...g.activeCards(R), ...g.activeCards(C)].filter(q =>
    // A growing allowance (Pheromones) is not itself a spent credit.
    (!def(q).recurringAmount || q.marks.spentRecurring > 0) &&
    (q.counters.credit || 0) < (def(q).recurringAmount?.(g, q) ?? def(q).recurring ?? 0))
const mirror = ask(
  { card: 'mirror', choose: 'restore' },
  ({ g, p }: CardContext) => g.pick(R, msg('Refill 1 recurring credit'), recurring(g), true, p),
  function* ({ g }, t) {
    if (t) {
      if (t.marks.spentRecurring) t.marks.spentRecurring--
      g.store(t, 1)
    }
  },
)
const wildRun = runOn('deuces_wild')
const wild = cardRule(
  'deuces_wild',
  ({ g, p }: CardContext) => wildRun(g, p),
  child => child.mechanic === 'expose' || child.event === 'expose',
)
const wildTarget = ask(
  { card: 'deuces_wild', choose: 'ice' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      msg('Choose ice'),
      ice(g).filter(t => !t.rezzed && !g.mod('noExpose', t)),
      false,
      p,
    ),
  function* ({ g, p }, t) {
    if (t) return yield* wild.resolve({ g, p }, expose(g, p, t))
    return yield* wildRun(g, p)
  },
)
const wildModes = defineModes('deuces_wild', 'play', () => ({
  gain: { ...labeled(msg('Gain {0}₡', 3)), effect: gain(3) },
  draw: { ...labeled(msg('Draw 2 cards')), effect: g => g.draw(R, 2), during: child => child.draw },
  tag: {
    ...labeled(msg('Remove 1 tag')),
    effect: (g, p) => g.removeTags(1, p),
    during: child => child.event === 'removeTag',
  },
  run: {
    ...labeled(joinMessages([msg('Expose'), msg('Make a run')])),
    effect: (g, p) => wildTarget({ g, p }),
    during: child =>
      child.card === 'deuces_wild' || child.running || child.choice === 'ice' || child.choice === 'run-server',
  },
}))
const boostRun = runOn('injection_attack')
const inject = ask(
  { card: 'injection_attack', choose: 'breaker' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      msg('Choose an icebreaker'),
      g.rig.filter(t => g.subtype(t, 'icebreaker')),
      false,
      p,
    ),
  function* ({ g, p }, t) {
    if (t) p.marks['boost:' + t.uid] = 1
    return yield* boostRun(g, p)
  },
)
const crash = ask(
  { card: 'credit_crash', choose: 'protect' },
  ({ g, p, t }: Target) =>
    g.yes(
      C,
      { prompt: cardName(p), yesTerms: { effect: msg('Prevent trash'), cost: msg('{0}₡', t.card.cost || 0) } },
      p,
    ),
  ({ g, t }, yes) => (yes ? g.fund(C, t.card.cost || 0) : g.trashMany([t], R, 'faceup')),
)
const contract = ask(
  { card: 'temujin_contract', choose: 'server' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      msg('Choose a server'),
      g.servers.map(s => ({ value: s.id, mode: s.id, ...labeled(serverName(s.label)) })),
      p,
    ),
  function* ({ g, p }, i) {
    p.marks['pay:' + g.servers[i].id] = 1
    g.store(p, 20, 'install')
  },
)
const khan = defineInstall('khan_savvy_skiptracer', R, ({ g, p }: CardContext) => ({
  cards: g.runner.hand.filter(t => g.subtype(t, 'icebreaker')),
  discount: 1,
  source: p,
}))
const again = ask(
  { card: 'data_breach', choose: 'again' },
  ({ g, p }: CardContext) => g.yes(R, msg('Run R&D again?'), p),
  function* ({ g, p }, yes) {
    if (yes) {
      p.marks.again = 1
      return yield* g.makeRun('rd', p)
    }
  },
)
const invest = ask(
  { card: 'algo_trading', choose: 'invest' },
  ({ g, p }: CardContext) => g.choose(R, cardName(p), amounts(Math.min(g.runner.credits, 3), '₡'), p),
  depositCredits,
)
const trading = cardRule(
  'algo_trading',
  function* ({ g, p, n }: CardContext & { n: number }) {
    g.gain(R, n, p)
  },
  child => child.trash,
)
const redirect = ask(
  { card: 'omar_keung_conspiracy_theorist', choose: 'server' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      msg('Choose a server'),
      [
        { value: 'hq', ...labeled(msg('HQ')) },
        { value: 'rd', ...labeled(msg('R&D')) },
      ],
      p,
    ),
  function* ({ g }, i) {
    g.run!.flags[i ? 'successRD' : 'successHQ'] = 1
  },
)
const mercur = ask(
  { card: 'net_mercur', choose: 'reward' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      cardName(p),
      [
        { value: 'credit', ...labeled(msg('Place 1₡')) },
        { value: 'draw', ...labeled(msg('Draw 1 card')) },
      ],
      p,
    ),
  function* ({ g, p }, i) {
    if (i) return yield* g.draw(R, 1)
    g.store(p, 1)
  },
)
const aid = cardRule(
  'first_responders',
  ({ g }: CardContext) => g.draw(R, 1),
  child => child.paying,
)
const pass = ask(
  { card: 'en_passant', choose: 'ice' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      msg('Choose ice'),
      ice(g).filter(t => !t.rezzed && g.flags['passedRun:' + t.uid] === g.flags.runs),
      false,
      p,
    ),
  function* ({ g }, t) {
    if (t) return yield* g.trash(t)
  },
)
type Top = CardContext & { cards: Piece[] }
const rest = (g: Game, cards: Piece[]) =>
  g.trashMany(
    cards.filter(q => q.zone === 'deck'),
    R,
  )
const code = cardRule(
  'frantic_coding',
  // A stack shuffle changes each hidden card’s handle. A search while
  // installing (Paige Piper) therefore ends the effect on those cards.
  ({ g, p, cards }: Top) => rest(g, g.legacyChoices ? cards : cards.filter(t => p.marks['coding:' + t.uid])),
  child => child.install,
)
const coding = ask(
  { card: 'frantic_coding', choose: 'program' },
  ({ g, p, cards }: Top) =>
    g.pick(
      R,
      msg('Choose a card to install'),
      cards.filter(t => t.card.type === 'program' && g.canInstall(t, 5)),
      true,
      p,
      { installDiscount: 5, fromTop: cards },
    ),
  ({ g, p, cards }, t) => (t ? code.resolve({ g, p, cards }, g.install(t, undefined, 5)) : rest(g, cards)),
)
const shuffle = ask(
  { card: 'blockade_runner', choose: 'return' },
  ({ g, p }: CardContext) => g.pick(R, msg('Shuffle'), g.runner.hand, false, p),
  function* ({ g }, card) {
    if (card) {
      g.move(card, 'deck')
      g.shuffle(R)
    }
  },
)
const blockade = cardRule('blockade_runner', shuffle, child => child.draw)
const block = abilityDisplay({ effect: joinMessages([msg('Draw {0} cards', 3), msg('Shuffle')]) }, 2)
const top = ask(
  { card: 'top_hat', choose: 'position' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      cardName(p),
      [
        { value: 'decline', ...labeled(msg('Decline')) },
        ...g.corp.deck.slice(0, 5).map((_t, i) => ({ value: i + 1, ...labeled(msg('Position {0}', i + 1)) })),
      ],
      p,
    ),
  function* ({ g, p }, i) {
    if (i) {
      replaceBreach(g, p)
      return yield* g.access(g.corp.deck[i - 1])
    }
  },
)
const citadel = ask(
  { card: 'citadel_sanctuary', choose: 'prevent-meat' },
  ({ g, p }: CardContext) =>
    g.yes(
      R,
      {
        prompt: cardName(p),
        yesTerms: preventDamage(g.flags['damage:meat'], { cost: joinMessages([trash, msg('Trash your grip')]) }),
      },
      p,
      'preventDamage',
    ),
  function* ({ g, p }, yes) {
    if (yes) {
      g.flags['damage:meat'] = 0
      return yield* g.trashCosts([p, ...g.runner.hand])
    }
  },
)
const lamHost = ask(
  { card: 'on_the_lam', choose: 'host' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      msg('Choose a resource'),
      g.rig.filter(t => printed(t)?.type === 'resource'),
      false,
      p,
    ),
  function* ({ g, p }, t) {
    if (t) g.host(t, p)
  },
)
const lam = ask(
  { card: 'on_the_lam', choose: 'reduce' },
  ({ g, p, key }: CardContext & { key: string }) =>
    g.choose(
      R,
      cardName(p),
      Array.from({ length: Math.min(g.flags[key], 3) + 1 }, (_, value) => ({
        value,
        ...labeled(value ? msg('Prevent {0}', value) : msg('Decline')),
        ...(value && key !== 'incomingTags' ? { terms: preventDamage(value, { cost: trash }) } : {}),
      })),
      p,
      key === 'incomingTags' ? undefined : 'preventDamage',
    ),
  function* ({ g, p, key }, i) {
    if (i) {
      g.flags[key] -= i
      return yield* g.trashAsCost(p)
    }
  },
)
const read = runOn('cold_read')
const kill = ask(
  { card: 'cold_read', choose: 'used-program' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      msg('Trash'),
      g.rig.filter(t => printed(t)?.type === 'program' && g.run!.flags['used:' + t.uid]),
      false,
      p,
      { purpose: 'trash' },
    ),
  function* ({ g }, t) {
    if (t) return yield* g.trashCosts([t])
  },
)
const compel = ask(
  { card: 'equivocation', choose: 'draw' },
  ({ g, p }: CardContext) => g.yes(R, msg('Have the Corp draw 1 card?'), p),
  function* ({ g }, yes) {
    if (yes) return yield* g.draw(C, 1)
  },
)
const reveal = ask(
  { card: 'equivocation', choose: 'reveal' },
  ({ g, p }: CardContext) => g.yes(R, msg('Reveal the top card of R&D?'), p),
  function* ({ g, p }, yes) {
    if (yes && g.corp.deck.length) {
      g.revealCards(C, [g.corp.deck[0]], { by: p })
      return yield* compel({ g, p })
    }
  },
)
type Amount = CardContext & { n: number }
const strip = cardRule(
  'misdirection',
  ({ g, p, n }: Amount) => g.removeTags(n, p),
  child => child.paying,
)
const direct = ask(
  { card: 'misdirection', choose: 'tags' },
  ({ g, p }: CardContext) => {
    const max = Math.min(money(g, p), g.runner.tags)
    const offers = suggestAmount(amounts(max, '₡'), max, n =>
      joinMessages([msg('Pay {0}₡', n), msg('Remove {0}', tags(n))]))
    return g.choose(R, cardName(p), offers, p)
  },
  ({ g, p }, n) => strip.resolve({ g, p, n }, pay(g, p, n)),
)
const stripTerms = abilityDisplay({ effect: msg('Remove tags'), cost: msg('1₡ per tag') }, 2)
const zero = ask(
  { card: 'sifr', choose: 'zero' },
  ({ g, p }: Target) => g.yes(R, msg('Reduce this ice to 0 strength?'), p),
  function* ({ g, p, t }, yes) {
    if (yes) {
      mark(g, p)
      g.flags.handSizePenaltyUntilRunnerTurn = (g.flags.handSizePenaltyUntilRunnerTurn || 0) + 1
      g.run!.boosts['zero:' + t.uid] = 1
      g.run!.boosts[t.uid] = (g.run!.boosts[t.uid] || 0) + g.mod("strength", t) - g.strength(t)
    }
  },
)
const drone = cardRule(
  'recon_drone',
  ({ g, p }: CardContext) => g.trashAsCost(p),
  child => child.paying,
)
const recon = ask(
  { card: 'recon_drone', choose: 'prevent-access' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      cardName(p),
      Array.from({ length: Math.min(money(g, p), g.flags[damage(g)!]) + 1 }, (_, value) => ({
        value,
        ...labeled(value ? msg('Prevent {0}', value) : msg('Decline')),
        ...(value > 0 && { terms: preventDamage(value, { cost: joinMessages([trash, msg('{0}₡', value)]) }) }),
      })),
      p,
      'preventDamage',
    ),
  function* ({ g, p }, n) {
    if (n) {
      g.flags[damage(g)!] -= n
      return yield* drone.resolve({ g, p }, pay(g, p, n))
    }
  },
)
const tracked = (g: Game, p: Piece) => g.servers.find(s => p.marks['target:' + s.id] === g.serial)
const track = ask(
  { card: 'tracker', choose: 'server' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      msg('Choose a server'),
      [
        { value: 'skip', ...labeled(msg('Decline')) },
        ...g.servers.map(s => ({ value: s.id, ...labeled(serverName(s.label)) })),
      ],
      p,
    ),
  function* ({ g, p }, i) {
    if (i) p.marks['target:' + g.servers[i - 1].id] = g.serial
  },
)
const trackRun = cardRule(
  'tracker',
  function* ({ g, p }: CardContext) {
    const t = tracked(g, p)
    if (t) return yield* g.makeRun(t.id, p, { flags: { blockFirstSub: 1 } })
  },
  child => child.paying,
)
const aaron = cardRule(
  'aaron_marron',
  ({ g }: CardContext) => g.draw(R, 1),
  child => child.event === 'removeTag',
)
const qualifies = (g: Game) => ['rd', 'hq'].includes(g.run!.server) && g.run!.successful
const uncaught = (g: Game, p: Piece) => source(g, p) && !g.run!.flags.crashed
export const flashpointRunner: Record<string, Definition> = {
  system_outage: {
    when: { draw: (g, _p, t) => t?.owner === C && g.flags['draw:corp'] > 1 },
    on: {
      draw: function* (g, p) {
        g.gain(C, -1, p)
      },
    },
  },
  null_whistleblower: {
    when: { encounter: (g, p) => !!g.runner.hand.length && !needUnused(g, p) },
    on: { encounter: (g, p, t) => weaken({ g, p, t: t! }) },
  },
  gpi_net_tap: { on: { approachIce: (g, p, t) => (t?.rezzed ? unhook({ g, p }) : tapLook({ g, p, t: t! })) } },
  hernando_cortez: {
    mod: {
      additionalRezCredits: (g, _p, t) => (t?.card.type === 'ice' && g.corp.credits >= 10 ? g.subs(t).length : 0),
    },
  },
  mirror: {
    mod: { mu: () => 2 },
    when: { success: g => g.run!.server === 'rd' && !!recurring(g).length },
    on: { success: (g, p) => mirror({ g, p }) },
  },
  another_day_another_paycheck: {
    on: { steal: resolveTrace({ print: 'another_day_another_paycheck' }, 0) },
    traces: {
      play: {
        consequenceMessage: msg('No effect'),
        success: function* () {},
        failure: function* (g, p) {
          g.gain(R, g.runner.points + g.corp.points, p)
        },
      },
    },
  },
  deuces_wild: {
    runnerPayoff: { draw: true, credits: true },
    modes: wildModes, play: (g, p) => wildModes(g, p, 2),
  },
  injection_attack: {
    play: (g, p) => inject({ g, p }),
    mod: { strength: (g, p, t) => (source(g, p) && t && p.marks['boost:' + t.uid] ? 2 : 0) },
  },
  credit_crash: {
    play: runOn('credit_crash'),
    when: { access: (g, p, t) => uncaught(g, p) && t?.card.type !== 'agenda' },
    on: {
      access: function* (g, p, t) {
        g.run!.flags.crashed = 1
        if (t?.zone === 'deck') g.revealCards(C, [t], { by: p })
        if (t?.zone === 'discard') return
        if (g.money(C) >= (t!.card.cost || 0)) return yield* crash({ g, p, t: t! })
        return yield* g.trashMany([t!], R, 'faceup')
      },
    },
  },
  rumor_mill: { blanksUniqueRoot: true },
  temujin_contract: {
    runnerPayoff: { credits: true },
    install: (g, p) => contract({ g, p }),
    when: { success: (g, p) => !!p.marks['pay:' + g.run!.server] },
    on: { success: take(4, true) },
  },
  khan_savvy_skiptracer: {
    firstTrigger: 'passIce',
    when: { passIce: (g, p) => !needUnused(g, p) },
    on: {
      passIce: function* (g, p) {
        mark(g, p)
        return yield* khan({ g, p })
      },
    },
  },
  data_breach: {
    play: runAt('rd'),
    when: { runEnd: (g, p) => source(g, p) && g.run!.server === 'rd' && g.run!.successful && !p.marks.again },
    on: { runEnd: (g, p) => again({ g, p }) },
  },
  algo_trading: {
    runnerPayoff: { credits: true },
    ...creditFund(invest),
    abilities: click(
      publicQuote((_g, p) => ({ effect: msg('Take {0}₡', p.counters.credit || 0), ...boardCosts.trash })),
      undefined,
      (g, p) => trading.resolve({ g, p, n: p.counters.credit || 0 }, g.trashAsCost(p)),
    ),
  },
  beth_kilrain_chang: {
    runnerPayoff: { draw: true, credits: true },
    ...turn(function* (g, p) {
      const n = g.corp.credits
      if (n >= 15) g.changeClicks(R, 1, p)
      else if (n >= 10) return yield* g.draw(R, 1)
      else if (n >= 5) g.gain(R, 1, p)
    }),
  },
  obelus: {
    runnerPayoff: { draw: true },
    mod: { mu: () => 1, handSize: g => g.runner.tags + g.mod('additionalTags') },
    when: { runEnd: g => qualifies(g) && (g.flags['success:hq'] || 0) + (g.flags['success:rd'] || 0) === 1 },
    on: { runEnd: g => g.draw(R, g.run!.accessed) },
  },
  omar_keung_conspiracy_theorist: {
    abilities: click(msg('Run Archives'), undefined, runAt('archives'), needUnused),
    when: { approachServer: (g, p) => source(g, p) && g.run!.server === 'archives' && !g.run!.flags.noSuccess && !g.mod('noSuccess') },
    on: { approachServer: (g, p) => redirect({ g, p }) },
  },
  net_mercur: {
    runnerPayoff: { draw: true, credits: true },
    creditFor: () => true,
    when: { spendStealth: g => duringRun(g) && g.run!.flags.stealthSpends === 1 },
    on: { spendStealth: (g, p) => mercur({ g, p }) },
  },
  first_responders: {
    runnerPayoff: { draw: true },
    tracksCorpDamage: true,
    abilities: paid(
      { effect: msg('Draw 1 card'), cost: msg('{0}₡', 2) },
      (g, p) => aid.resolve({ g, p }, pay(g, p, 2)),
      (g, p) => (g.flags.corpDamaged ? paidTwo(g, p) : msg('Requires damage from a Corp card')),
    ),
  },
  en_passant: {
    tracksPassedIce: true,
    playRestriction: g => (g.flags.success ? undefined : msg('Successful run')),
    play: (g, p) => pass({ g, p }),
  },
  frantic_coding: {
    play: function* (g, p) {
      const cards = g.runner.deck.slice(0, 10)
      if (!g.legacyChoices) for (const t of cards) p.marks['coding:' + t.uid] = 1
      g.lookAtTop(R, cards, { publicCount: true })
      return yield* coding({ g, p, cards })
    },
  },
  the_gauntlet: {
    tracksBrokenIce: true,
    mod: {
      mu: () => 2,
      access: g =>
        duringRun(g) && g.run!.server === 'hq'
          ? ice(g).filter(t => t.server === 'hq' && g.run!.flags['broken:' + t.uid]).length
          : 0,
    },
  },
  blockade_runner: {
    runnerPayoff: { draw: true },
    abilities: activated(block.action, (g, p) => [
      {
        kind: 'ability',
        ...block.offer(g, p),
        exec: function* () {
          g.spendClicks(R, 2, p)
          return yield* blockade.resolve({ g, p }, g.draw(R, 3))
        },
      },
    ]),
  },
  ele_smoke_scovak_cynosure_of_the_net: {
    recurring: 1,
    creditFor: (g, _p, k, t) => ['ability', 'stealth'].includes(k) && !!t && g.subtype(t, 'icebreaker'),
  },
  top_hat: {
    when: { replaceBreach: g => g.run!.server === 'rd' && !g.run!.flags.noBreach && !!g.corp.deck.length },
    on: { replaceBreach: (g, p) => top({ g, p }) },
  },
  government_investigations: { mod: { noSecretTwo: () => 1 } },
  citadel_sanctuary: {
    paidPrevention: true,
    when: { turnEnd: g => g.active === R && isTagged(g), beforeDamage: g => g.flags['damage:meat'] > 0 },
    on: { turnEnd: resolveTrace({ print: 'citadel_sanctuary' }, 1), beforeDamage: (g, p) => citadel({ g, p }) },
    traces: {
      play: { consequenceMessage: msg('No effect'), success: function* () {}, failure: (g, p) => g.removeTags(1, p) },
    },
  },
  on_the_lam: {
    hostedCondition: true,
    play: (g, p) => lamHost({ g, p }),
    paidPrevention: true,
    when: {
      beforeTag: (g, p) => !!p.host && g.flags.incomingTags > 0,
      beforeDamage: (g, p) => !!p.host && !!damage(g),
    },
    on: {
      beforeTag: (g, p) => lam({ g, p, key: 'incomingTags' }),
      beforeDamage: (g, p) => lam({ g, p, key: damage(g)! }),
    },
  },
  cold_read: {
    tracksProgramUse: true,
    creditFor: (g, p) => source(g, p) && duringRun(g),
    play: function* (g, p) {
      g.store(p, 4, 'play')
      return yield* read(g, p)
    },
    when: { runEnd: source },
    on: { runEnd: (g, p) => kill({ g, p }) },
  },
  equivocation: {
    when: { success: g => g.run!.server === 'rd' && !!g.corp.deck.length },
    on: { success: (g, p) => reveal({ g, p }) },
  },
  misdirection: {
    abilities: activated(stripTerms.action, (g, p) => [
      {
        kind: 'ability',
        ...stripTerms.offer(g, p),
        exec: function* () {
          g.spendClicks(R, 2, p)
          return yield* direct({ g, p })
        },
      },
    ]),
  },
  reaver: {
    runnerPayoff: { draw: true },
    tracksRigTrash: true,
    when: {
      trash: (g, p, t) => !!t?.marks.fromInstalled && t.marks.trashBatch === g.flags.firstRigTrash && !needUnused(g, p),
    },
    on: {
      trash: function* (g, p) {
        if (!needUnused(g, p)) {
          mark(g, p)
          return yield* g.draw(R, 1)
        }
      },
    },
  },
  interdiction: { mod: { noRezRoot: g => +(g.active === R) } },
  sifr: {
    mod: { mu: () => 2 },
    when: { encounter: (g, p, t) => !!t && !needUnused(g, p) && !def(t).cannotLower && g.strength(t) > 0 },
    on: { encounter: (g, p, t) => zero({ g, p, t: t! }) },
  },
  recon_drone: {
    paidPrevention: true,
    when: { beforeDamage: g => g.accessDamage() },
    on: { beforeDamage: (g, p) => recon({ g, p }) },
  },
  tapwrm: {
    runnerPayoff: { credits: true },
    playRestriction: g =>
      ['hq', 'rd', 'archives'].some(s => g.flags['success:' + s]) ? undefined : msg('Successful run'),
    when: { turnStart: ownerTurn },
    on: {
      turnStart: function* (g, p) {
        g.gain(R, Math.floor(g.corp.credits / 5), p)
      },
      purge: (g, p) => g.trash(p),
    },
  },
  tracker: {
    ...turn((g, p) => track({ g, p })),
    abilities: click(
      { effect: msg('Make a run'), ...boardCosts.credits(2) },
      msg('Run'),
      (g, p) => trackRun.resolve({ g, p }, pay(g, p, 2)),
      (g, p) => (tracked(g, p) ? paidTwo(g, p) : msg('Choose a server')),
    ),
  },
  aaron_marron: {
    runnerPayoff: { draw: true },
    on: { score: place(2), steal: place(2) },
    abilities: paid(
      { cost: msg('{0} power', 1), effect: joinMessages([msg('Remove 1 tag'), msg('Draw 1 card')]) },
      function* (g, p) {
        addCounters(g, p, 'power', -1)
        return yield* aaron.resolve({ g, p }, g.removeTags(1, p))
      },
      (_g, p) => needCounter(p, 'power'),
    ),
  },
  encore: {
    playRestriction: needAllCentrals,
    play: function* (g, p) {
      g.flags.additionalRunnerTurns = 1 + (g.flags.additionalRunnerTurns || 0)
      g.removeFromGame(p)
    },
  },
  peace_in_our_time: {
    runnerPayoff: { credits: true },
    ai: { firstAction: true },
    remembersScore: true,
    playRestriction: g => needFirstAction(g) ?? (g.flags.corpLastScore ? msg('Corp scored last turn') : undefined),
    play: function* (g, p) {
      g.gain(R, 10, p)
      g.gain(C, 5, p)
      g.flags.noMoreRuns = 1
    },
  },
}
