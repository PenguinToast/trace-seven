import { type CardContext, type Definition, type Game, type Piece, type Flow, duringRun } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { boardCosts, preventDamage } from '../../actionTerms.ts'
import { activated, needUnused } from '../../activated.ts'
import { cardName, joinMessages, msg } from '../../messages.ts'
import { needPayment } from '../../requirements.ts'
import { forfeit } from '../../agenda.ts'
import { playReason, playQuote } from '../../playPlan.ts'
import type { Match } from '../../match.ts'
import { R, C, needFirstAction } from '../shared/events.ts'
import { central, click, ice, source } from '../shared/gateway.ts'
import { money, paid, pay, turn, derez } from '../shared/rig.ts'
import { bypass, grantAccess, runAt, runOn } from '../shared/runs.ts'
import { abilityDisplay } from '../shared/abilityDisplay.ts'
import { runnerRezAmount } from '../shared/amountSuggestions.ts'
import { selectCards } from '../shared/selection.ts'

const one = () => 1
const trash = msg('Trash this card')
type Target = CardContext & { t: Piece }
type Cards = CardContext & { cards: Piece[] }
const remove = ask(
  { card: 'steve_cambridge_master_grifter', choose: 'remove' },
  ({ g, p, cards }: Cards) => g.pick(C, msg('Remove from game'), cards, false, p),
  function* ({ g, cards }, t) {
    if (t) {
      g.removeFromGame(t)
      g.move(cards.find(q => q !== t)!, 'hand')
    }
  },
)
const steve = selectCards(
  'steve_cambridge_master_grifter',
  ({ g, p }: CardContext) => ({
    side: R,
    count: 2,
    pieces: g.runner.discard,
    optional: true,
    verb: 'Select',
    focus: p,
    prompt: msg('Choose 2 cards'),
  }),
  function* (data, cards) {
    if (cards.length === 2) return yield* remove({ g: data.g, p: data.p, cards })
  },
)
const brute = ask(
  { card: 'brute_force_hack', choose: 'ice' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      msg('Derez'),
      ice(g).filter(t => t.rezzed && (t.card.cost || 0) <= p.marks.x),
      false,
      p,
    ),
  function* ({ g, p }, t) {
    if (t) return yield* derez(g, t, p)
  },
)
const discard = selectCards(
  'syn_attack',
  ({ g, p }: CardContext) => ({
    side: C,
    focus: p,
    pieces: g.corp.hand,
    count: 2,
    prompt: msg('Discard'),
    verb: 'Discard',
  }),
  function* ({ g }, cards) {
    for (const t of cards) {
      g.move(t, 'discard')
      g.turnFace(t, false)
    }
  },
)
const syn = ask(
  { card: 'syn_attack', choose: 'draw' },
  ({ g, p }: CardContext) =>
    g.yes(C, { prompt: cardName(p), yes: msg('Draw {0} cards', 4), no: msg('Discard {0} cards', 2) }, p),
  (data, yes) => (yes ? data.g.draw(C, 4) : discard(data)),
)
const read = cardRule('polyhistor', ({ g }: CardContext) => g.draw(C, 1), { owns: child => child.draw })
const polyhistor = ask(
  { card: 'polyhistor', choose: 'draw' },
  ({ g, p }: CardContext) => g.yes(R, msg('Draw {0} card?', 1), p),
  function* (data, yes) {
    if (yes) return yield* read.resolve(data, data.g.draw(R, 1))
  },
)
const run = runOn('charlatan')
const double = abilityDisplay(msg('Make a run'), 2)
const charlatan = ask(
  { card: 'charlatan', choose: 'pay' },
  ({ g, p, t }: Target) =>
    g.yes(
      R,
      { prompt: cardName(t), yesTerms: { effect: msg('Bypass'), cost: msg('{0}₡', Math.max(0, g.strength(t))) } },
      p,
    ),
  function* ({ g, p, t }, yes) {
    if (yes) {
      g.run!.flags['passing:' + t.uid] = 1
      return yield* pay(g, p, Math.max(0, g.strength(t)))
    }
  },
)
const remote = (t: Piece) => !!t.server && !central(t.server)
const targets = (g: Game) => ice(g).filter(t => t.rezzed && remote(t))
const maxwell = cardRule('maxwell_james', ({ g, p, t }: Target) => derez(g, t, p), { owns: child => child.trash })
const james = ask(
  { card: 'maxwell_james', choose: 'ice' },
  ({ g, p }: CardContext) => g.pick(R, msg('Derez'), targets(g), false, p),
  function* ({ g, p }, t) {
    if (t) return yield* maxwell.resolve({ g, p, t }, g.trashAsCost(p))
  },
)
const ayla = selectCards(
  'ayla_bios_rahim_simulant_specialist',
  ({ g, p }: CardContext) => ({
    side: R,
    focus: p,
    pieces: g.hosted(p),
    count: 2,
    prompt: msg('Shuffle into stack'),
    verb: 'Shuffle',
  }),
  function* ({ g }, cards) {
    for (const t of cards) g.move(t, 'deck')
    g.shuffle(R)
  },
)
const collect = ask(
  { card: 'ayla_bios_rahim_simulant_specialist', choose: 'retrieve' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      msg('Add to grip'),
      g.hosted(p).filter(t => !t.faceup),
      false,
      p,
    ),
  function* ({ g }, t) {
    if (t) g.move(t, 'hand')
  },
)
const plan = ask(
  { card: 'careful_planning', choose: 'card' },
  ({ g, p }: CardContext) => g.pick(R, msg('Cannot rez'), g.installed(C).filter(remote), false, p),
  function* ({ g }, t) {
    if (t) t.marks.noRezThrough = g.serial
  },
)
const egret = (_g: Game, p: Piece, t?: Piece) => +(!!t && p.host === t)
const hosts = (g: Game, p: Piece, t: Piece) => t.card.type === 'program' && g.hosted(p).every(q => q === t)
const bottom = selectCards(
  'levy_advanced_research_lab',
  ({ p, cards }: Cards) => ({
    side: R,
    focus: p,
    pieces: cards,
    count: cards.length,
    prompt: msg('Apply order'),
    verb: 'Apply order',
    purpose: 'order',
    fromTop: cards,
  }),
  function* ({ g }, cards) {
    const deck = g.runner.deck
    deck.splice(0, deck.length, ...deck.filter(q => !cards.includes(q)), ...cards)
  },
  'order-stack',
)
const lab = ask(
  { card: 'levy_advanced_research_lab', choose: 'program' },
  ({ g, p, cards }: Cards) =>
    g.pick(
      R,
      msg('Add to grip'),
      cards.filter(t => t.card.type === 'program'),
      true,
      p,
      { fromTop: cards },
    ),
  function* ({ g, p, cards }, t) {
    if (t) g.move(t, 'hand')
    return yield* bottom({ g, p, cards: cards.filter(q => q !== t) })
  },
)
const frank = cardRule<CardContext & { spent?: true }, void>(
  'officer_frank',
  function* ({ g, p, spent }: CardContext & { spent?: true }): Flow {
    if (!spent) return yield* frank.resolve({ g, p, spent: true }, g.trashAsCost(p))
    const choices = g.corp.hand.slice(),
      cards = []
    while (choices.length && cards.length < 2) cards.push(choices.splice(g.random(choices.length), 1)[0])
    return yield* g.trashMany(cards, C)
  },
  { owns: child => child.trash || child.paying, allows: (child, s) => (s.spent ? child.trash : child.paying) },
)
const breakers = (g: Game) => g.rig.filter(t => g.subtype(t, 'icebreaker'))
const lister = cardRule(
  'dean_lister',
  function* ({ g, t }: Target) {
    if (!duringRun(g)) return
    const key = 'gripBoost:' + t.uid
    g.run!.flags[key] = 1 + (g.run!.flags[key] || 0)
  },
  { owns: child => child.trash },
)
const dean = ask(
  { card: 'dean_lister', choose: 'breaker' },
  ({ g, p }: CardContext) => g.pick(R, msg('Choose an icebreaker'), breakers(g), false, p),
  function* ({ g, p }, t) {
    if (t) return yield* lister.resolve({ g, p, t }, g.trashAsCost(p))
  },
)
const wound = (g: Game) => ['damage:meat', 'damage:net', 'damage:core'].find(k => g.flags[k] > 0)
const bio = ask(
  { card: 'biometric_spoofing', choose: 'prevent' },
  ({ g, p }: CardContext) =>
    g.yes(
      R,
      { prompt: cardName(p), yesTerms: preventDamage(Math.min(g.flags[wound(g)!], 2), { cost: trash }) },
      p,
      'preventDamage',
    ),
  function* ({ g, p }, yes) {
    if (yes) {
      const k = wound(g)!
      g.flags[k] = Math.max(0, g.flags[k] - 2)
      return yield* g.trashAsCost(p)
    }
  },
)
const events = (g: Game) =>
  g.runner.discard.filter(
    t =>
      t.card.type === 'event' &&
      !g.subtype(t, 'priority') &&
      !(g as Match).heapLocked(t) &&
      !playReason(g, t, { ...playQuote(g, t, 0), cost: 0, clicks: 0 }, true),
  )
const replay = ask(
  { card: 'the_shadow_net', choose: 'event' },
  ({ g, p }: CardContext) => g.pick(R, msg('Play an event'), events(g), false, p),
  function* ({ g }, t) {
    if (t) return yield* (g as Match).operation(t, 0, false, true)
  },
)
const shadow = cardRule('the_shadow_net', replay, { owns: child => child.event === 'runnerForfeit' })
const sacrifice = ask(
  { card: 'the_shadow_net', choose: 'forfeit' },
  ({ g, p }: CardContext) => g.pick(R, msg('Forfeit an agenda'), g.runner.scored, false, p, { purpose: 'forfeit' }),
  function* (data, t) {
    if (t) return yield* shadow.resolve(data, forfeit(data.g, t))
  },
)
export const terminalRunner: Record<string, Definition> = {
  steve_cambridge_master_grifter: {
    when: {
      success: g =>
        g.run!.server === 'hq' &&
        g.flags['success:hq'] === 1 &&
        g.runner.discard.length >= 2 &&
        !(g as Match).heapLocked(g.runner.discard[0]),
    },
    on: { success: (g, p) => steve({ g, p }) },
  },
  brute_force_hack: {
    variableCost: (g, p, mod, waiveAdditional) => {
      const cost = Math.min(...ice(g).filter(t => t.rezzed).map(t => t.card.cost || 0))
      return runnerRezAmount(g, p, mod, waiveAdditional, cost)
    },
    play: (g, p) => brute({ g, p }),
  },
  spear_phishing: {
    play: runOn('spear_phishing'),
    when: { encounter: (g, p, t) => source(g, p) && g.servers.find(s => s.id === g.run!.server)?.ice[0] === t },
    on: {
      encounter: function* (g, p) {
        bypass(g, p)
      },
    },
  },
  syn_attack: { play: (g, p) => (g.corp.hand.length >= 2 ? syn({ g, p }) : g.draw(C, 4)) },
  polyhistor: {
    runnerPayoff: { draw: true },
    mod: { mu: one, link: one },
    when: { approachServer: (g, p) => g.run!.server === 'hq' && !needUnused(g, p) },
    on: {
      approachServer: function* (g, p) {
        p.marks.used = g.serial
        if (g.runner.deck.length) return yield* polyhistor({ g, p })
      },
    },
  },
  charlatan: {
    abilities: activated(double.action, (g, p) => [
      {
        kind: 'ability',
        ...double.offer(g, p),
        exec: function* () {
          g.spendClicks(R, 2, p)
          return yield* run(g, p)
        },
      },
    ]),
    when: {
      approachIce: (g, p, t) => source(g, p) && !!t?.rezzed && !g.run!.flags.passing,
      encounter: (g, p, t) => source(g, p) && !!g.run!.flags['passing:' + t!.uid],
    },
    on: {
      approachIce: function* (g, p, t) {
        g.run!.flags.passing = 1
        if (money(g, p) >= g.strength(t!)) return yield* charlatan({ g, p, t: t! })
      },
      encounter: function* (g, p, t) {
        delete g.run!.flags['passing:' + t!.uid]
        bypass(g, p)
      },
    },
  },
  maxwell_james: {
    mod: { link: one },
    when: { runEnd: g => g.run!.successful && g.run!.server === 'hq' },
    on: {
      runEnd: function* (g) {
        g.flags.hqWindow = 1
      },
    },
    abilities: paid(
      { cost: trash, effect: msg('Derez') },
      (g, p) => james({ g, p }),
      g =>
        !duringRun(g) && g.flags.hqWindow && targets(g).length
          ? undefined
          : msg('Requires a successful run on HQ this turn.'),
    ),
  },
  ayla_bios_rahim_simulant_specialist: {
    hosts: { side: R, installed: false, face: 'down', limit: 6 },
    when: { openingStack: (_g, p, t) => p === t },
    on: {
      openingStack: function* (g, p) {
        for (const t of g.runner.deck.slice(0, 6)) g.host(p, t, false)
        return yield* ayla({ g, p })
      },
    },
    abilities: click(
      msg('Add to grip'),
      msg('Hand'),
      (g, p) => collect({ g, p }),
      (g, p) => (g.hosted(p).some(t => !t.faceup) ? undefined : msg('No hosted cards')),
    ),
  },
  careful_planning: { playRestriction: needFirstAction, play: (g, p) => plan({ g, p }) },
  deep_data_mining: {
    play: runAt('rd'),
    when: { accessCount: (g, p) => source(g, p) && g.run!.server === 'rd' },
    on: {
      accessCount: function* (g) {
        grantAccess(g, Math.max(0, Math.min(4, g.maxMemory() - g.memory())))
      },
    },
  },
  llds_memory_diamond: { mod: { mu: one, link: one, handSize: one } },
  ubax: { runnerPayoff: { draw: true }, mod: { mu: one }, ...turn(g => g.draw(R, 1)) },
  egret: {
    hostIce: true,
    hostRezzedIce: true,
    mod: { 'subtype:barrier': egret, 'subtype:code gate': egret, 'subtype:sentry': egret },
  },
  dhegdheer: { programHost: hosts, freeHostedMemory: true, hostDiscount: (g, p, t) => +hosts(g, p, t) },
  levy_advanced_research_lab: {
    abilities: click(msg('Reveal'), undefined, function* (g, p) {
      const cards = g.runner.deck.slice(0, 4)
      g.revealCards(R, cards, { by: p })
      return yield* lab({ g, p, cards })
    }),
  },
  laguna_velasco_district: { mod: { basicDraw: one } },
  process_automation: {
    play: function* (g, p) {
      g.gain(R, 2, p)
      return yield* g.draw(R, 1)
    },
  },
  officer_frank: {
    tracksMeatDamage: true,
    abilities: paid(
      { effect: msg('Trash {0} from HQ', 2), cost: joinMessages([msg('Pay {0}₡', 1), trash]) },
      (g, p) => frank.resolve({ g, p }, pay(g, p, 1)),
      (g, p) => (g.flags.sufferedMeat ? needPayment(g, R, 1, 'ability', p) : msg('Only after suffering damage')),
    ),
  },
  dean_lister: {
    abilities: paid(
      { effect: msg('Choose an icebreaker'), cost: trash },
      (g, p) => dean({ g, p }),
      g => (breakers(g).length ? undefined : msg('No eligible installed card')),
    ),
  },
  biometric_spoofing: {
    paidPrevention: true,
    when: { beforeDamage: g => !!wound(g) },
    on: { beforeDamage: (g, p) => bio({ g, p }) },
  },
  the_shadow_net: {
    abilities: click(
      { ...boardCosts.forfeit, effect: msg('Play an event') },
      msg('Play'),
      (g, p) => sacrifice({ g, p }),
      g => (g.runner.scored.length && events(g).length ? undefined : msg('No eligible cards')),
    ),
  },
}
