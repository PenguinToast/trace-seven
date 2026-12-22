import { boardCosts } from '../../actionTerms.ts'
import { suggestAmount } from '../shared/amountSuggestions.ts'
import { cardTypeLabels, chooseCardType } from '../shared/typeChoices.ts'
import { type CardContext, type Definition, type Flow, type Piece, type Game, type Effect } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { optionalQuestion } from '../../publicQuestion.ts'
import { cardName, labeled, msg, joinMessages } from '../../messages.ts'
import { counter, corp, runner } from '../../logMessages.ts'
import { C, R, ability, adv, advancementTransfer, atStart } from '../shared/assets.ts'
import { addCounters } from '../shared/counters.ts'
import { needCounter, needUnused } from '../../activated.ts'
import { canAdvance } from '../../pieces.ts'
import { canInstallAt, defineInstall, searchAndInstall, needFirstAction, resolveTrace, amounts } from '../shared/events.ts'
import { source } from '../shared/gateway.ts'
import { expose } from '../shared/expose.ts'
import { mayGain } from '../shared/optionalRewards.ts'
import { click } from '../shared/rig.ts'
import { corpLossPreview, runAt, replaceBreach } from '../shared/runs.ts'
import { selectCards } from '../shared/selection.ts'
import { central } from '../../state.ts'
import type { Match } from '../../match.ts'

type Target = CardContext & { t: Piece }
const noCard = msg('No eligible card'),
  trash = msg('Trash this card')
const tag = (g: Game, p: Piece) => g.tag(1, false, p)
const core = (g: Game, p: Piece) => g.damage(1, 'core', p)
const hurt = msg('Do 1 core damage')
const firstCorpInstall = (g: Game, _p: Piece, t?: Piece) =>
  t?.owner === C &&
  ['agenda', 'asset', 'ice', 'upgrade'].reduce((sum, type) => sum + (g.flags['install:' + type] || 0), 0) === 1
const asa = defineInstall('asa_group_security_through_vigilance', C, ({ g, p, t }: Target) => ({
  source: p,
  server: t.server,
  cards: t.server ? g.corp.hand.filter(q => q.card.type !== 'agenda') : [],
  optional: true,
}))
const jinjaDiscount = 4
const jinja = optionalQuestion<Target>({ card: 'jinja_city_grid', choose: 'install' }, {
  data: (g, p, t) => ({ g, p, t: t! }),
  ready: ({ g, p, t }) => t.zone === 'hand' && !!p.server && canInstallAt(g, t, p.server, jinjaDiscount),
  offer: ({ g, p, t }) => g.yes(C, msg('Install {0}?', cardName(t)), p),
  resolve: function* ({ g, p, t }, yes) {
    if (yes) {
      g.revealCards(C, [t], { by: p })
      return yield* g.install(t, p.server, jinjaDiscount)
    }
  },
})
const scam = ask(
  { card: '419_amoral_scammer', choose: 'pay' },
  ({ g, p, t }: Target) => g.yes(C, msg('Pay {0}₡', 1), t),
  function* ({ g, p, t }, yes) {
    if (yes) return yield* g.fund(C, 1)
    return yield* expose(g, p, t)
  },
)
const seek = ask(
  { card: '419_amoral_scammer', choose: 'expose' },
  ({ g, p, t }: Target) => g.yes(R, msg('Expose'), t),
  function* (d, yes) {
    if (yes) return yield* d.g.money(C) ? scam(d) : expose(d.g, d.p, d.t)
  },
)
const award = ask(
  { card: 'reconstruction_contract', choose: 'gain' },
  ({ g, p }: CardContext) => g.yes(C, msg('Place 1 advancement counter'), p),
  function* ({ g, p }, yes) {
    if (yes) g.placeAdvancement(p, 1, p)
  },
)
// CR 9.5.5–7: set aside the advancement counters while paying the
// trash cost. Ob can install a new destination before the transfer.
type Transfer = CardContext & { counters?: number }
const redistribute = cardRule(
  'reconstruction_contract',
  function* ({ g, p, t, n }: CardContext & { t?: Piece; n: number }): Flow {
    if (t) g.placeAdvancement(t, n, p) // Older matches picked before paying.
    else if (n) return yield* contract({ g, p, counters: n })
  },
  child => child.trash,
)
const quantity = ask(
  { card: 'reconstruction_contract', choose: 'amount' },
  ({ g, p, counters }: Transfer & { t: Piece }) => {
    const max = counters ?? adv(p)
    return g.choose(C, msg('Advancement counters'), suggestAmount(amounts(max), max, n => counter(n, 'advancement')), p)
  },
  function* (d, n): Flow {
    if (d.counters !== undefined) {
      d.g.placeAdvancement(d.t, n, d.p)
      return
    }
    return yield* redistribute.resolve({ ...d, n }, d.g.trashCosts([d.p]))
  },
)
const destinations = (g: Game, p: Piece) => g.installed(C).filter(t => t !== p && canAdvance(t))
const contract = ask(
  { card: 'reconstruction_contract', choose: 'advance' },
  ({ g, p }: Transfer) =>
    g.pick(C, msg('Place advancement counters'), destinations(g, p), false, p),
  function* (d, t): Flow {
    if (t) return yield* quantity({ ...d, t })
  },
)
const transferCounters = ability(
  { effect: msg('Place advancement counters'), cost: trash },
  msg('Advance'),
  0,
  (g, p) => g.cardPoolVersion < 7 ? contract({ g, p })
    : redistribute.resolve({ g, p, n: adv(p) }, g.trashCosts([p])),
  (g, p) => g.cardPoolVersion < 7 ? needCounter(p, 'advancement') : undefined,
)
const sso = ask(
  { card: 'sso_industries_fueling_innovation', choose: 'advance' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Place advancement counters'),
      g.servers.flatMap(s => s.ice.filter(t => !adv(t))),
      true,
      p,
    ),
  function* ({ g, p }, t) {
    if (t) g.placeAdvancement(t, ssoPoints(g), p)
  },
)
const ssoPoints = (g: Game) =>
  g
    .installed(C)
    .filter(t => t.card.type === 'agenda' && t.faceup)
    .reduce((sum, t) => sum + (t.card.points || 0), 0)
const takeHQ = selectCards(
  'white_hat',
  ({ g, p }: CardContext) => ({
    side: R,
    prompt: msg('Shuffle up to {0} from HQ into R&D', 2),
    pieces: g.corp.hand,
    count: 2,
    optional: true,
    verb: 'Shuffle',
    focus: p,
  }),
  function* ({ g }, list) {
    for (const t of list) g.move(t, 'deck')
    g.shuffle(C)
  },
)
const needCentral = (g: Game) =>
  ['hq', 'rd', 'archives'].some(s => g.flags['success:' + s])
    ? undefined
    : msg('Requires a successful run on a central server this turn.')
const kite = defineInstall('credit_kiting', R, ({ g, p }: CardContext) => ({
  optional: g.cardPoolVersion < 6,
  source: p,
  cards: g.runner.hand,
  discount: 8,
}))
const kiting = cardRule('credit_kiting', ({ g, p }: CardContext) => tag(g, p), {
  owns: child => child.choice === 'install-card' || child.install,
})
const equipment = (t: Piece) => t.card.type === 'program' || t.card.type === 'hardware'
const emergent = searchAndInstall('emergent_creativity', ({ g, p, n }: CardContext & { n: number }) => ({
  source: p,
  cards: g.runner.deck.filter(equipment),
  discount: n,
}))
const create = cardRule(
  'emergent_creativity',
  ({ g, p, n }: CardContext & { n: number }) => emergent({ g, p, n }),
  child => child.trash,
)
const materials = selectCards(
  'emergent_creativity',
  ({ g, p }: CardContext) => ({
    side: R,
    prompt: msg('Trash'),
    pieces: g.runner.hand.filter(equipment),
    count: Infinity,
    optional: true,
    verb: 'Trash',
    focus: p,
  }),
  function* ({ g, p }, list) {
    const n = list.reduce((sum, t) => sum + (t.card.cost || 0), 0)
    return yield* create.resolve({ g, p, n }, g.trashMany(list, R))
  },
)
const cryptSearch = searchAndInstall('crypt', ({ g, p }: CardContext) => ({
  source: p,
  cards: g.runner.deck.filter(t => t.card.type === 'program' && g.subtype(t, 'virus')),
}))
const crypt = cardRule('crypt', cryptSearch, child => child.trash)
const fromHeap = defineInstall('reclaim', R, ({ g, p }: CardContext) => ({
  optional: g.cardPoolVersion < 6, // CR 1.15.2e and 1.16.4b. This is not a deck search.
  source: p,
  cards: g.runner.discard.filter(t => equipment(t) || (t.card.type === 'resource' && g.subtype(t, 'virtual'))),
}))
const reclaim = cardRule('reclaim', fromHeap, child => child.trash)
const reclaimPay = ask(
  { card: 'reclaim', choose: 'trash-grip' },
  ({ g, p }: CardContext) => g.pick(R, msg('Trash a card from the grip'), g.runner.hand, false, p),
  function* ({ g, p }, t) {
    if (t) return yield* reclaim.resolve({ g, p }, g.trashCosts([t, p]))
  },
)
const k4 = cardRule(
  'kuwinda_k4h1u3',
  ({ g, p }: CardContext) => g.trash(p),
  child => child.damage,
)
const traceK = resolveTrace({ print: 'kuwinda_k4h1u3' }, (_g, p) => p.counters.power || 0)
const kuwinda = ask(
  { card: 'kuwinda_k4h1u3', choose: 'trace' },
  ({ g, p }: CardContext) => g.yes(C, msg('Trace'), p),
  function* ({ g, p }, yes) {
    if (yes) return yield* traceK(g, p)
  },
)
const bounce = ask(
  { card: 'amani_senai', choose: 'grip' },
  ({ g, p }: CardContext) => g.pick(C, msg('Return an installed card to the grip'), g.rig, false, p),
  function* ({ g }, t) {
    if (t) return yield* g.uninstall(t, 'hand')
  },
)
const amani = ask(
  { card: 'amani_senai', choose: 'trace' },
  ({ g, p }: Target) => g.yes(C, msg('Trace'), p),
  function* ({ g, p, t }, yes) {
    if (yes) return yield* resolveTrace({ print: 'amani_senai' }, (g as Match).advancement(t))(g, p)
  },
)
const agendaTrace: Effect = (g, p, t) => amani({ g, p, t: t! })
const switchTrace = resolveTrace({ print: 'kill_switch' }, 3)
const tempus = ask(
  { card: 'tempus', choose: 'damage' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      cardName(p),
      [
        { value: 'lose', ...labeled(msg('Lose {0} clicks', 2)) },
        { value: 'damage', ...labeled(msg('Suffer 1 core damage')) },
      ],
      p,
    ),
  function* ({ g, p }, i) {
    if (i) return yield* core(g, p)
    g.changeClicks(R, -2, p)
  },
)
const horse = ask(
  { card: 'trojan_horse', choose: 'program' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Trash 1 installed program'),
      g.rig.filter(t => t.faceup && t.card.type === 'program' && (t.card.cost || 0) <= g.flags.traceMargin),
      false,
      p,
    ),
  function* ({ g }, t) {
    if (t) return yield* g.trashMany([t], C)
  },
)
// Preserve stored type indexes and the four choices on Embezzle.
const types = ['asset', 'ice', 'operation', 'upgrade', 'agenda', 'event', 'program', 'hardware', 'resource', 'identity'] as const
const typeLabels = types.map(type => cardTypeLabels[type])
const nameOptions = (from: number, to: number) =>
  typeLabels.slice(from, to).map((label, i) => ({ value: types[i + from], ...labeled(label) }))
const azmariOptions = (g: Game) => [
  ...nameOptions(5, 9),
  ...(g.cardPoolVersion >= 6 ? [...nameOptions(0, 5), ...nameOptions(9, 10)] : []),
]
const azmari = ask(
  { card: 'azmari_edtech_shaping_the_future', choose: 'type' },
  ({ g, p }: CardContext) =>
    g.choose(C, chooseCardType, [...azmariOptions(g), { value: 'decline', ...labeled(msg('Decline')) }], p),
  function* ({ g, p }, i) {
    const selected = azmariOptions(g)[i]
    if (selected) {
      p.marks.namedType = types.indexOf(selected.value)
      g.log(corp(selected.labelMessage))
    }
  },
)
const named = (g: Game, p: Piece, t?: Piece) =>
  t?.owner === R && t.faceup && t.card.type === types[p.marks.namedType] && !needUnused(g, p)
const paidName: Effect = function* (g, p) {
  p.marks.used = g.serial
  g.gain(C, 2, p)
}
const forged = cardRule(
  'falsified_credentials',
  function* ({ g, p, t, n }: Target & { n: number }) {
    if (g.flags['exposedBy:' + t.uid] === g.serial && t.card.type === types[n]) g.gain(R, 5, p)
  },
  child => child.mechanic === 'expose' || child.event === 'expose',
)
const credentials = ask(
  { card: 'falsified_credentials', choose: 'expose' },
  ({ g, p }: CardContext & { n: number }) =>
    g.pick(
      R,
      msg('Expose'),
      g.servers.filter(s => !central(s.id)).flatMap(s => s.root.filter(t => !t.rezzed && !t.faceup)),
      false,
      p,
    ),
  function* ({ g, p, n }, t) {
    if (t) {
      delete g.flags['exposedBy:' + t.uid]
      return yield* forged.resolve({ g, p, t, n }, expose(g, p, t))
    }
  },
)
const forge = ask(
  { card: 'falsified_credentials', choose: 'type' },
  ({ g, p }: CardContext) => g.choose(R, chooseCardType, nameOptions(0, g.cardPoolVersion >= 6 ? types.length : 5), p),
  function* ({ g, p }, n) {
    g.log(runner(typeLabels[n]))
    return yield* credentials({ g, p, n })
  },
)
export function randomHQ(g: Game, n: number) {
  const bag = g.corp.hand.slice(),
    picked = []
  while (bag.length && picked.length < n) picked.push(...bag.splice(g.random(bag.length), 1))
  return picked
}
const payout = cardRule(
  'embezzle',
  function* ({ g, p, n }: CardContext & { n: number }) {
    g.gain(R, 4 * n, p)
  },
  child => child.trash,
)
const embezzle = ask(
  { card: 'embezzle', choose: 'type' },
  ({ g, p }: CardContext) => g.choose(R, msg('Choose a card type'), nameOptions(0, 4), p),
  function* ({ g, p }, n) {
    const cards = randomHQ(g, 2)
    g.revealCards(C, cards, { by: p })
    const hits = cards.filter(t => t.card.type === types[n])
    return yield* payout.resolve({ g, p, n: hits.length }, g.trashMany(hits, R))
  },
)
const glut = selectCards(
  'glut_cipher',
  ({ g, p }: CardContext) => ({
    side: C,
    prompt: msg('HQ'),
    pieces: g.corp.discard,
    count: 5,
    verb: 'Return',
    focus: p,
  }),
  function* ({ g }, list) {
    for (const t of list) g.move(t, 'hand')
    return yield* g.trashMany(randomHQ(g, 5), C)
  },
)
const divert = ask(
  { card: 'diversion_of_funds', choose: 'credits' },
  ({ g, p }: CardContext) => {
    const max = Math.min(5, g.corp.credits)
    return g.choose(R, cardName(p), [
      ...amounts(max).map(o => ({
        ...o,
        amountOffer: {
          value: o.mode, preferred: o.mode === max, replaces: true,
          preview: joinMessages([corpLossPreview(g, o.mode), msg('Gain {0}₡', o.mode)]),
        },
      })),
      { value: 'decline', ...labeled(msg('Decline')) },
    ], p)
  },
  function* ({ g, p }, n) {
    if (n > Math.min(5, g.corp.credits)) return
    replaceBreach(g, p)
    g.gain(C, -n, p)
    g.gain(R, n, p)
  },
)
const replaceRun = (server: string, effect: Effect): Definition => ({
  play: runAt(server),
  when: { replaceBreach: (g, p) => source(g, p) && g.run!.server === server && !g.run!.flags.noBreach },
  on: {
    replaceBreach: function* (g, p) {
      if (!g.run!.flags.noBreach) return yield* effect(g, p)
    },
  },
})
const byAny = cardRule(
  'by_any_means',
  ({ g, p }: CardContext) => g.damage(1, 'meat', p),
  child => child.trash,
)
const homeChoice = ask(
  { card: 'no_one_home', choose: 'effect' },
  ({ g, p }: CardContext) => g.yes(R, {
    prompt: cardName(p),
    yes: msg('Prevent 1 tag'),
    no: msg('Prevent {0}', msg('{0} net damage', g.flags.pendingNetDamage)),
  }, p),
  function* ({ g }, tags) {
    if (tags) g.flags.incomingTags = 0
    else g.flags.pendingNetDamage = 0
  },
)
const vacant = cardRule(
  'no_one_home',
  ({ g, p }: CardContext) => resolveTrace({ print: 'no_one_home' }, 0)(g, p),
  child => child.trash,
)
const home = ask(
  { card: 'no_one_home', choose: 'prevent' },
  ({ g, p }: CardContext) =>
    g.yes(
      R,
      {
        prompt: cardName(p),
        yesTerms: {
          cost: trash,
          effect: msg('Trace'),
          detail: joinMessages([
            msg('Trace unsuccessful'),
            g.flags.pendingNetDamage ? msg('Prevent') : msg('Prevent {0}', g.flags.attemptTags ? g.flags.incomingTags : g.flags['damage:net']),
          ]),
        },
      },
      p,
    ),
  function* ({ g, p }, yes) {
    if (yes) return yield* vacant.resolve({ g, p }, g.trashCosts([p]))
  },
)
const noEffect: Effect = function* () {}
export const kitaraEffects: Record<string, Definition> = {
  by_any_means: {
    playRestriction: needFirstAction,
    discardTriggers: ['access'],
    play: function* (g, p) {
      g.flags['byAny:' + p.uid] = 1
    },
    when: { access: (g, p, t) => !!g.flags['byAny:' + p.uid] && t?.zone !== 'discard' },
    on: { access: (g, p, t) => byAny.resolve({ g, p }, g.trashMany([t!], R, 'faceup')) },
  },
  asa_group_security_through_vigilance: {
    when: { install: firstCorpInstall },
    on: {
      install: function* (g, p, t) {
        if (t?.server) return yield* asa({ g, p, t })
      },
    },
  },
  reconstruction_contract: {
    when: { damage: g => !g.flags.netDamage && !g.flags.coreDamage },
    on: { damage: (g, p) => award({ g, p }) },
    abilities: advancementTransfer(transferCounters, destinations),
  },
  credit_kiting: { playRestriction: needCentral, play: (g, p) => kiting.resolve({ g, p }, kite({ g, p })) },
  emergent_creativity: { play: (g, p) => materials({ g, p }) },
  jinja_city_grid: {
    when: { cardDrawn: (_g, _p, t) => t?.card.type === 'ice' },
    on: { cardDrawn: jinja },
  },
  crypt: {
    when: { success: g => g.run?.server === 'archives' },
    on: { success: mayGain('virus') },
    abilities: click(
      { effect: msg('Install'), ...boardCosts.trashAndCounter(3, 'virus') },
      undefined,
      function* (g, p) {
        addCounters(g, p, 'virus', -3)
        return yield* crypt.resolve({ g, p }, g.trashCosts([p]))
      },
      (_g, p) => needCounter(p, 'virus', 3),
    ),
  },
  no_one_home: {
    firstDamage: 'net',
    when: {
      beforeTag: g => g.flags.attemptTags === 1 && !g.flags['attempt:net'] && (g.flags.incomingTags > 0 || g.flags.pendingNetDamage > 0),
      beforeDamage: g => g.flags['attempt:net'] === 1 && !g.flags.attemptTags && g.flags['damage:net'] > 0,
    },
    on: { beforeTag: (g, p) => home({ g, p }), beforeDamage: (g, p) => home({ g, p }) },
    traces: {
      play: {
        consequenceMessage: msg('Prevent'),
        success: noEffect,
        failure: function* (g, p) {
          if (g.flags.pendingNetDamage) {
            if (g.flags.incomingTags > 0) return yield* homeChoice({ g, p })
            g.flags.pendingNetDamage = 0
            return
          }
          if (g.flags.attemptTags) g.flags.incomingTags = 0
          else g.flags['damage:net'] = 0
        },
      },
    },
  },
  white_hat: {
    playRestriction: needCentral,
    play: resolveTrace({ print: 'white_hat' }, 3),
    traces: {
      play: {
        consequenceMessage: msg('Prevent'),
        success: noEffect,
        failure: function* (g, p) {
          g.revealCards(C, g.corp.hand, { by: p })
          return yield* takeHQ({ g, p })
        },
      },
    },
  },
  kuwinda_k4h1u3: {
    ...atStart((g, p) => kuwinda({ g, p })),
    traces: {
      play: {
        consequenceMessage: hurt,
        success: (g, p) => k4.resolve({ g, p }, core(g, p)),
        failure: function* (g, p) {
          addCounters(g, p, 'power')
        },
      },
    },
  },
  azmari_edtech_shaping_the_future: {
    choice: (_g, p) => {
      const value = typeLabels[p.marks.namedType]
      if (value) return { value, effect: msg('Gain {0}₡', 2) }
    },
    when: { turnEnd: g => g.active === C, install: named, played: named },
    on: { turnEnd: (g, p) => azmari({ g, p }), install: paidName, played: paidName },
  },
  trojan_horse: {
    playRestriction: g => (g.flags.lastAccess ? undefined : msg('Requires an access last turn.')),
    play: resolveTrace({ print: 'trojan_horse' }, 4),
    traces: {
      play: { margin: true, consequenceMessage: msg('Trash 1 installed program'), success: (g, p) => horse({ g, p }) },
    },
  },
  glut_cipher: replaceRun('archives', function* (g, p) {
    replaceBreach(g, p)
    if (g.corp.discard.length >= 5) return yield* glut({ g, p })
  }),
  '419_amoral_scammer': { when: { install: firstCorpInstall }, on: { install: (g, p, t) => seek({ g, p, t: t! }) } },
  falsified_credentials: {
    runnerPayoff: { credits: true },
    play: (g, p) => forge({ g, p }),
  },
  kill_switch: {
    when: { access: (_g, _p, t) => t?.card.type === 'agenda' },
    on: {
      access: function* (g, p, t) {
        if (t!.zone === 'deck') g.revealCards(C, [t!], { by: p })
        return yield* switchTrace(g, p)
      },
      score: switchTrace,
    },
    traces: { play: { consequenceMessage: hurt, success: core } },
  },
  tempus: {
    revealFromRD: true,
    when: { access: (_g, p) => p.zone !== 'discard' },
    access: resolveTrace({ print: 'tempus' }, 3),
    traces: {
      play: { consequenceMessage: hurt, success: (g, p) => (g.runner.clicks >= 2 ? tempus({ g, p }) : core(g, p)) },
    },
  },
  amani_senai: {
    on: { score: agendaTrace, steal: agendaTrace },
    traces: {
      play: { consequenceMessage: msg('Return an installed card to the grip'), success: (g, p) => bounce({ g, p }) },
    },
  },
  sso_industries_fueling_innovation: {
    when: { turnEnd: g => g.active === C && ssoPoints(g) > 0 },
    on: { turnEnd: (g, p) => sso({ g, p }) },
  },
  embezzle: {
    runnerPayoff: { credits: true },
    ...replaceRun('hq', function* (g, p) {
      replaceBreach(g, p)
      return yield* embezzle({ g, p })
    }),
  },
  diversion_of_funds: {
    runnerPayoff: { credits: true },
    ...replaceRun('hq', (g, p) => divert({ g, p })),
  },
  reclaim: {
    abilities: click(
      { effect: msg('Install'), ...boardCosts.trashAndGrip },
      undefined,
      (g, p) => reclaimPay({ g, p }),
      g => (g.runner.hand.length ? undefined : noCard),
    ),
  },
  black_hat: {
    play: resolveTrace({ print: 'black_hat' }, 4),
    traces: {
      play: {
        consequenceMessage: msg('Prevent'),
        success: noEffect,
        failure: function* (g) {
          for (const key of ['access:hq', 'access:rd']) g.flags[key] = (g.flags[key] ?? 0) + 2
        },
      },
    },
  },
}
