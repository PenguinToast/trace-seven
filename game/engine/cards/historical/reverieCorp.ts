import { canDerez } from '../../pieces.ts'
import {
  type CardContext,
  type Definition,
  type Game,
  type Piece,
  type Effect,
  type Flow,
  duringRun,
} from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { optionalQuestion } from '../../publicQuestion.ts'
import { abilityCost } from '../shared/abilityRules.ts'
import { needCounter } from '../../activated.ts'
import { cardName, msg, labeled, joinMessages } from '../../messages.ts'
import { counter } from '../../logMessages.ts'
import { needPayment } from '../../requirements.ts'
import { central } from '../../state.ts'
import { canRez } from '../../rez.ts'
import type { Match } from '../../match.ts'
import { C, R, adv, ability, atStart, gain, power } from '../shared/assets.ts'
import { addCounters } from '../shared/counters.ts'
import { derez } from '../shared/extras.ts'
import { resolveTrace } from '../shared/events.ts'
import { drawAmounts } from '../shared/amountSuggestions.ts'
import { selectCards } from '../shared/selection.ts'
import { fits, swapRoots } from './iceKitara.ts'

type Target = CardContext & { t: Piece }
const trash = msg('Trash this card'),
  install = msg('Install'),
  end = msg('End the run'),
  noCard = msg('No eligible card')
const agendas = (g: Game) => [...g.corp.hand, ...g.corp.discard].filter(p => p.card.type === 'agenda')
const sports = ask(
  { card: 'sportsmetal_go_big_or_go_home', choose: 'reward' },
  ({ g, p }: CardContext) =>
    g.choose(
      C,
      cardName(p),
      [
        { value: 'gain', ...labeled(msg('Gain {0} credits', 2)) },
        { value: 'draw', ...labeled(msg('Draw {0} cards', 2)) },
      ],
      p,
    ),
  function* ({ g, p }, n) {
    if (n) return yield* g.draw(C, 2)
    g.gain(C, 2, p)
  },
)
const sportsPay: Effect = (g, p) => sports({ g, p })
type Power = CardContext & { list: Piece[]; n: number }
const transfer = ask(
  { card: 'divert_power', choose: 'rez' },
  ({ g, p, n }: Power) =>
    g.pick(
      C,
      joinMessages([msg('Rez'), msg('−{0}', msg('{0}₡', n))]),
      g.installed(C).filter(t => canRez(g as Match, t, n)),
      true,
      p,
    ),
  function* ({ g, n }, t) {
    if (t) return yield* g.rez(t, n)
  },
)
function* powerShift(data: Power): Flow {
  const t = data.list.shift()
  if (!t) return yield* transfer(data)
  if (!t.rezzed) return yield* powerShift(data)
  data.n += 3
  return yield* shift.resolve(data, derez(data.g, t, data.p))
}
const shift = cardRule('divert_power', powerShift, child => child.event === 'derez')
const divert = selectCards(
  'divert_power',
  ({ g, p }: CardContext) => ({
    side: C,
    prompt: msg('Derez'),
    pieces: g.installed(C).filter(canDerez),
    count: Infinity,
    optional: true,
    verb: 'Derez',
    focus: p,
  }),
  function* ({ g, p }, list) {
    return yield* powerShift({ g, p, list, n: 0 })
  },
)
const remoteSites = (g: Game, t: Piece) => g.installServers(t).filter(s => !central(s.id))
type Fast = CardContext & { n: number; t?: Piece }
const fast = cardRule(
  'fast_break',
  function* (d: Fast): Flow {
    if (d.n && (!d.t || d.t.server)) return yield* fastPick(d)
  },
  child => child.draw || child.install,
)
const fastDestination = ask(
  { card: 'fast_break', choose: 'remote' },
  ({ g, t }: Fast) => g.installDestination(t!, msg('Choose a remote'), remoteSites(g, t!)),
  function* (d, id): Flow {
    if (id) return yield* fast.resolve(d, d.g.install(d.t!, id))
  },
)
const fastPick = ask(
  { card: 'fast_break', choose: 'install' },
  ({ g, p, t }: Fast) =>
    g.pick(
      C,
      install,
      g.corp.hand.filter(q => g.canInstall(q) && remoteSites(g, q).some(s => !t || s.id === t.server)),
      true,
      p,
      { installDiscount: 0 },
    ),
  function* ({ g, p, n, t }, q): Flow {
    if (q) {
      const data = { g, p, n: n - 1, t: q }
      return yield* t ? fast.resolve(data, g.install(q, t.server)) : fastDestination(data)
    }
  },
)
const fastDraw = ask(
  { card: 'fast_break', choose: 'draw' },
  ({ g, p, n }: Fast) => g.choose(C, msg('Draw'), drawAmounts(g, n), p),
  function* (d, n) {
    return yield* fast.resolve(d, d.g.draw(C, n))
  },
)
const memorial = ask(
  { card: 'giordano_memorial_field', choose: 'pay' },
  ({ g, p }: CardContext) => g.yes(R, msg('Pay {0}₡', 2 * g.runner.scored.length), p),
  function* ({ g }, yes) {
    if (yes) return yield* g.fund(R, 2 * g.runner.scored.length)
    g.endRun()
  },
)
const rootCard = (t: Piece) => ['asset', 'upgrade', 'agenda'].includes(t.card.type)
const remoteCards = (g: Game) => g.corp.hand.filter(t => rootCard(t) && remoteSites(g, t).length && g.canInstall(t))
type SInstall = CardContext & { t?: Piece }
const saraswati = cardRule(
  'saraswati_mnemonics_endless_exploration',
  function* (d: SInstall): Flow {
    if (!d.t) return yield* saraswatiPick(d)
    if (d.t.zone === 'installed') {
      if (d.g.legacyChoices) {
        d.t.marks.noScore = d.g.serial
        d.t.marks.noRezThrough = d.g.serial + 1
      } else d.t.marks.lockUntilCorpTurn = 1
      d.g.placeAdvancement(d.t, 1, d.p)
    }
  },
  child => child.paying || child.install,
)
const where = ask(
  { card: 'saraswati_mnemonics_endless_exploration', choose: 'server' },
  ({ g, t }: Target) => g.installDestination(t, msg('Choose a remote'), remoteSites(g, t)),
  function* (d, id): Flow {
    if (id) return yield* saraswati.resolve(d, d.g.install(d.t, id))
  },
)
const saraswatiPick = ask(
  { card: 'saraswati_mnemonics_endless_exploration', choose: 'install' },
  ({ g, p }: CardContext) => g.pick(C, install, remoteCards(g), false, p),
  function* ({ g, p }, t): Flow {
    if (t) return yield* where({ g, p, t })
  },
)
const isobel = ask(
  { card: 'api_s_keeper_isobel', choose: 'counter' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Gain {0} credits', 3),
      g.installed(C).filter(t => adv(t) > 0),
      true,
      p,
    ),
  function* ({ g, p }, t) {
    if (t) {
      addCounters(g, t, 'advancement', -1, p)
      g.gain(C, 3, p)
    }
  },
)
type Neuro = CardContext & { list?: Piece[] }
function* removeNext(d: Neuro): Flow {
  if (!d.list) return yield* neuroPick(d)
  const t = d.list.shift()
  if (t) return yield* neuroRule.resolve(d, d.g.uninstall(t, 'deck'))
  d.g.shuffle(R)
}
const neuroRule = cardRule('neurostasis', removeNext, child => child.paying || child.uninstall)
const depth = (p: Piece): number => (p.host ? 1 + depth(p.host) : 0)
const neuroPick = selectCards(
  'neurostasis',
  ({ g, p }: CardContext) => ({
    side: C,
    prompt: msg('Shuffle into stack'),
    pieces: g.rig,
    count: adv(p),
    verb: 'Shuffle',
    focus: p,
  }),
  function* ({ g, p }, list): Flow {
    return yield* removeNext({ g, p, list: list.sort((t, q) => depth(q) - depth(t)) })
  },
)
const neuroCost = abilityCost(3)
const neuro = optionalQuestion({ card: 'neurostasis', choose: 'pay' }, {
  ready: d => adv(d.p) > 0 && neuroCost.ready(d),
  offer: ({ g, p }) => g.yes(C, neuroCost.cost, p),
  resolve: function* (d, yes) {
    if (yes) return yield* neuroRule.resolve(d, neuroCost.pay(d))
  },
})
const hangekiRule = cardRule(
  'hangeki',
  function* ({ g, p }: CardContext) {
    g.removeFromGame(p)
  },
  { owns: child => child.mechanic === 'access-card' || child.mechanic === 'access' || child.choice === 'access-card' },
)
const hangekiAccess = ask(
  { card: 'hangeki', choose: 'access' },
  ({ g, p, t }: Target) => g.yes(R, { prompt: cardName(p), yes: msg('Access'), no: msg('−1 agenda point') }, t),
  function* ({ g, p, t }, yes) {
    if (yes) return yield* hangekiRule.resolve({ g, p }, g.access(t))
    g.addToScore(p, R, -1)
  },
)
const hangeki = ask(
  { card: 'hangeki', choose: 'card' },
  ({ g, p }: CardContext) => g.pick(C, msg('Access'), g.installed(C), false, p),
  function* ({ g, p }, t) {
    if (t) return yield* hangekiAccess({ g, p, t })
  },
)
type Daruma = CardContext & { server: string; swapped?: true }
const candidates = (g: Game, t: Piece) => [
  ...g.corp.hand.filter(q => rootCard(q) && fits(g, q, t)),
  ...g.servers.filter(s => s.id !== t.server).flatMap(s => s.root.filter(q => fits(g, q, t) && fits(g, t, q))),
]
const jack = ask(
  { card: 'daruma', choose: 'jack-out' },
  ({ g, p }: CardContext) => g.yes(R, msg('Jack out'), p),
  function* ({ g }, yes) {
    if (yes) return yield* g.jackOut()
  },
)
const darumaRule = cardRule(
  'daruma',
  function* (d: Daruma): Flow {
    return yield* d.swapped ? jack({ g: d.g, p: d.p }) : swapPick(d)
  },
  child => child.trash || child.install,
)
const swapOther = ask(
  { card: 'daruma', choose: 'other' },
  ({ g, p, t }: Target) => g.pick(C, msg('Swap'), candidates(g, t), false, p),
  function* ({ g, p, t }, q): Flow {
    if (!q) return
    if (q.zone === 'hand')
      return yield* darumaRule.resolve({ g, p, server: t.server!, swapped: true }, g.swapCorpCard(t, q, 'hq'))
    swapRoots(g, t, q)
    return yield* jack({ g, p })
  },
)
const swapPick = ask(
  { card: 'daruma', choose: 'root' },
  ({ g, p, server }: Daruma) =>
    g.pick(
      C,
      msg('Swap'),
      g.servers.find(s => s.id === server)?.root.filter(t => candidates(g, t).length) || [],
      false,
      p,
    ),
  function* ({ g, p }, t): Flow {
    if (t) return yield* swapOther({ g, p, t })
  },
)
const daruma = ask(
  { card: 'daruma', choose: 'swap' },
  ({ g, p }: CardContext) => g.yes(C, { prompt: cardName(p), yesTerms: { effect: msg('Swap'), cost: trash } }, p),
  function* ({ g, p }, yes) {
    if (yes) return yield* darumaRule.resolve({ g, p, server: p.server! }, g.trashCosts([p]))
  },
)
const giveTag = { play: { consequenceMessage: msg('Give 1 tag'), success: (g: Game, p: Piece) => g.tag(1, false, p) } }
const siu = cardRule(
  'siu',
  ({ g, p }: CardContext) => resolveTrace({ print: 'siu' }, 3)(g, p),
  child => child.trash,
)
const trace = ask(
  { card: 'siu', choose: 'trace' },
  ({ g, p }: CardContext) => g.yes(C, { prompt: cardName(p), yesTerms: { cost: trash, effect: msg('Trace') } }, p),
  function* (d, yes) {
    if (yes) return yield* siu.resolve(d, d.g.trashCosts([d.p]))
  },
)
const ears = ask(
  { card: 'eavesdrop', choose: 'ice' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Choose ice'),
      g.servers.flatMap(s => s.ice),
      false,
      p,
    ),
  function* ({ g, p }, t) {
    if (t) g.host(t, p)
  },
)
function recycle(g: Game, p: Piece, list: Piece[], n: number) {
  g.revealCards(C, list, { by: p })
  g.gain(C, n, p)
  for (const t of list) g.move(t, 'deck')
  g.shuffle(C)
}
const attitude = selectCards(
  'attitude_adjustment',
  ({ g, p }: CardContext) => ({
    side: C,
    prompt: msg('Reveal'),
    pieces: agendas(g),
    count: 2,
    optional: true,
    verb: 'Reveal',
    focus: p,
  }),
  function* ({ g, p }, list) {
    recycle(g, p, list, list.length * 2)
  },
)
const adjustment = cardRule('attitude_adjustment', attitude, child => child.draw)
const arellaRule = cardRule(
  'arella_salvatore',
  function* ({ g, p, t }: Target) {
    if (t.zone === 'installed') g.placeAdvancement(t, 1, p)
  },
  { owns: child => child.install },
)
const arella = ask(
  { card: 'arella_salvatore', choose: 'install' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      install,
      g.corp.hand.filter(t => g.canInstall(t, Infinity)),
      true,
      p,
      { installDiscount: Infinity },
    ),
  function* ({ g, p }, t) {
    if (t) return yield* arellaRule.resolve({ g, p, t }, g.install(t, undefined, Infinity))
  },
)
const drudge = ask(
  { card: 'drudge_work', choose: 'reveal' },
  ({ g, p }: CardContext) => g.pick(C, msg('Reveal'), agendas(g), false, p),
  function* ({ g, p }, t) {
    if (!t) return
    addCounters(g, p, 'power', -1)
    recycle(g, p, [t], t.card.points || 0)
    if (!p.counters.power) return yield* g.trash(p)
  },
)
const blocksRule = cardRule(
  'building_blocks',
  function* ({ g, t }: Target) {
    if (t.zone === 'installed') return yield* g.rez(t, Infinity)
  },
  { owns: child => child.install },
)
const blocks = ask(
  { card: 'building_blocks', choose: 'barrier' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Barrier'),
      g.corp.hand.filter(t => g.subtype(t, 'barrier') && g.canInstall(t, Infinity)),
      false,
      p,
    ),
  function* ({ g, p }, t) {
    if (t) {
      g.revealCards(C, [t], { by: p })
      return yield* blocksRule.resolve({ g, p, t }, g.install(t, undefined, Infinity))
    }
  },
)
const busRule = cardRule(
  'under_the_bus',
  ({ g }: CardContext) => g.badPublicity(1),
  child => child.trash,
)
const bus = ask(
  { card: 'under_the_bus', choose: 'connection' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Trash a connection'),
      g.rig.filter(t => t.faceup && t.card.type === 'resource' && g.subtype(t, 'connection')),
      false,
      p,
    ),
  function* (d, t) {
    if (t) return yield* busRule.resolve(d, d.g.trashMany([t], C))
    return yield* d.g.badPublicity(1)
  },
)
const available = (g: Game, p: Piece) =>
  g.corp.hand.filter(t => t.card.type === 'agenda' && t.card.points === (p.counters.power || 0))
const liberty = ask(
  { card: 'lady_liberty', choose: 'agenda' },
  ({ g, p }: CardContext) => g.pick(C, msg('Score'), available(g, p), false, p),
  function* ({ g }, t) {
    if (t) g.addToScore(t, C)
  },
)
const embolus = cardRule(
  'embolus',
  ({ g, p }: CardContext) => power(g, p),
  child => child.paying,
)
const chargeCost = abilityCost(1)
const charge = optionalQuestion({ card: 'embolus', choose: 'counter' }, {
  ready: chargeCost.ready,
  offer: ({ g, p }) => g.yes(C, {
    prompt: cardName(p), yesTerms: { cost: chargeCost.cost, effect: msg('+{0}', counter(1, 'power')) },
  }, p),
  resolve: function* (d, yes) {
    if (yes) return yield* embolus.resolve(d, chargeCost.pay(d))
  },
})
const needsAgenda = (g: Game, p: Piece, s: string) => p.server === s && !g.flags['success:hq']
export const reverieCorp: Record<string, Definition> = {
  sportsmetal_go_big_or_go_home: { on: { score: sportsPay, steal: sportsPay } },
  divert_power: { play: (g, p) => divert({ g, p }) },
  fast_break: {
    play: function* (g, p) {
      const n = g.runner.scored.length
      g.gain(C, n, p)
      if (n) return yield* fastDraw({ g, p, n })
    },
  },
  game_changer: {
    ai: { gainClicks: 'stolenAgendas' },
    removeAfterPlay: true,
    play: function* (g, p) {
      g.changeClicks(C, g.runner.scored.length, p)
    },
  },
  giordano_memorial_field: {
    when: { success: (g, p) => p.server === g.run?.server && g.runner.scored.length > 0 },
    on: {
      success: function* (g, p) {
        if (g.money(R) >= 2 * g.runner.scored.length) return yield* memorial({ g, p })
        g.endRun()
      },
    },
  },
  saraswati_mnemonics_endless_exploration: {
    abilities: ability(
      { effect: joinMessages([install, msg('Place 1 advancement counter')]), cost: msg('Pay {0}₡', 1) },
      install,
      1,
      (g, p) => saraswati.resolve({ g, p }, g.fund(C, 1, { target: p, purpose: 'ability' })),
      (g, p) => needPayment(g, C, 1, 'ability', p) ?? (remoteCards(g).length ? undefined : noCard),
    ),
  },
  api_s_keeper_isobel: atStart((g, p) => isobel({ g, p })),
  neurostasis: {
    advanceable: true,
    when: { access: (_g, p) => adv(p) > 0 },
    access: neuro,
  },
  hangeki: {
    playRestriction: g =>
      !g.flags.lastTrash
        ? msg('The Runner must have trashed a Corp card last turn.')
        : !g.installed(C).length
          ? noCard
          : undefined,
    play: (g, p) => hangeki({ g, p }),
  },
  daruma: {
    when: { approachServer: (g, p) => p.server === g.run?.server },
    on: { approachServer: (g, p) => daruma({ g, p }) },
  },
  acme_consulting_the_truth_you_need: {
    mod: {
      additionalTags: g =>
        +(g.run?.phase === 'encounter-ice' && !!g.run.ice && g.servers.some(s => s.ice.at(-1) === g.run!.ice)),
    },
  },
  siu: { ...atStart((g, p) => trace({ g, p })), traces: giveTag },
  eavesdrop: {
    hostedCondition: true,
    play: (g, p) => ears({ g, p }),
    when: { encounter: (_g, p, t) => p.host === t },
    on: { encounter: resolveTrace({ print: 'eavesdrop' }, 3) },
    traces: giveTag,
  },
  attitude_adjustment: { play: (g, p) => adjustment.resolve({ g, p }, g.draw(C, 2)) },
  arella_salvatore: {
    when: { score: (_g, p, t) => !!t?.marks['from:' + p.server] },
    on: { score: (g, p) => arella({ g, p }) },
  },
  the_outfit_family_owned_and_operated: { on: { badPub: gain(3) } },
  drudge_work: {
    rez: function* (g, p) {
      addCounters(g, p, 'power', 3)
    },
    abilities: ability(
      { cost: counter(1, 'power'), effect: msg('Reveal') },
      msg('Reveal'),
      1,
      (g, p) => drudge({ g, p }),
      (g, p) => needCounter(p, 'power') ?? (agendas(g).length ? undefined : noCard),
    ),
  },
  building_blocks: { play: (g, p) => blocks({ g, p }) },
  too_big_to_fail: {
    playRestriction: g => (g.corp.credits < 10 ? undefined : msg('Requires fewer than 10 credits.')),
    play: function* (g, p) {
      g.gain(C, 7, p)
      return yield* g.badPublicity(1)
    },
  },
  under_the_bus: {
    playRestriction: g => (g.flags.lastAccess ? undefined : msg('Requires an access last turn.')),
    play: (g, p) => bus({ g, p }),
  },
  lady_liberty: {
    ...atStart(power),
    abilities: ability(
      { effect: msg('Score') },
      msg('Score'),
      3,
      (g, p) => liberty({ g, p }),
      (g, p) => (available(g, p).length ? undefined : noCard),
    ),
  },
  embolus: {
    when: {
      turnStart: g => g.active === C,
      success: (_g, p) => p.counters.power > 0,
    },
    on: {
      turnStart: charge,
      success: function* (g, p) {
        addCounters(g, p, 'power', -1)
      },
    },
    abilities: ability(
      { cost: counter(1, 'power'), effect: end },
      end,
      0,
      function* (g, p) {
        addCounters(g, p, 'power', -1)
        g.endRun()
      },
      (g, p) =>
        !duringRun(g) || p.server !== g.run?.server
          ? msg('Only during a run on this server.')
          : needCounter(p, 'power'),
    ),
  },
  hired_help: {
    agendaToll: needsAgenda,
    runRestriction: (g, p, s) =>
      needsAgenda(g, p, s) && !g.runner.scored.length ? msg('Trash an agenda from your score area') : undefined,
  },
}
