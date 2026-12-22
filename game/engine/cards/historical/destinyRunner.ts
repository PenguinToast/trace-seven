import { cards, historicalFormat } from '../../../catalog.ts'
import { cardPool } from '../../cardPool.ts'
import { type CardContext, type Definition, type Game, type Piece, duringRun, choosePrints } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { optionalQuestion } from '../../publicQuestion.ts'
import { boardCosts, preventDamage } from '../../actionTerms.ts'
import { needUnused } from '../../activated.ts'
import { cardName, msg } from '../../messages.ts'
import { needClicks } from '../../requirements.ts'
import { toolBreak } from '../../breakers.ts'
import { R, C, link, needAllCentrals, resolveTrace } from '../shared/events.ts'
import { click, ownerTurn, source } from '../shared/gateway.ts'
import { paid, turn } from '../shared/rig.ts'
import { bypass, runOn } from '../shared/runs.ts'
import { publicQuote } from '../shared/abilityDisplay.ts'
import { selectCards } from '../shared/selection.ts'
import { encounterAbility } from '../../pieces.ts'
import { access } from './access.ts'

const trash = msg('Trash this card')
const apex = ask(
  { card: 'apex_invasive_predator', choose: 'install-facedown' },
  ({ g, p }: CardContext) => g.pick(R, msg('Install facedown'), g.runner.hand, true, p),
  function* ({ g, p }, t) {
    if (t) return yield* g.installFacedown([t], p)
  },
)
const apocalypse = cardRule(
  'apocalypse',
  function* ({ g }: CardContext) {
    for (const t of g.rig) {
      t.faceup = false
      // A server selected by an install ability ceases to apply.
      for (const key of Object.keys(t.marks)) if (key.startsWith('server:')) delete t.marks[key]
    }
  },
  child => child.trash,
)
type Target = CardContext & { t: Piece }
const eaten = cardRule(
  'prey',
  function* ({ g, t }: Target) {
    if (t.zone === 'installed') return yield* g.trash(t)
  },
  { owns: child => child.trash },
)
const meal = selectCards(
  'prey',
  ({ g, p, t }: Target) => ({
    side: R,
    prompt: msg('Trash'),
    pieces: g.rig,
    count: Math.max(0, g.strength(t)),
    verb: 'Trash',
    focus: p,
  }),
  function* (data, chosen) {
    data.g.run!.flags.hunted = 1
    return yield* eaten.resolve({ g: data.g, p: data.p, t: data.t }, data.g.trashCosts(chosen))
  },
)
const hunt = ask(
  { card: 'prey', choose: 'eat-ice' },
  ({ g, p, t }: Target) =>
    g.yes(
      R,
      {
        prompt: cardName(t),
        yesTerms: {
          effect: msg('Trash {0}', cardName(t)),
          cost: msg('Trash {0} installed cards', Math.max(0, g.strength(t))),
        },
      },
      p,
    ),
  function* (data, yes) {
    if (yes) return yield* meal(data)
  },
)
const damage = (g: Game) => ['meat', 'net', 'core'].map(k => 'damage:' + k).find(k => g.flags[k] > 0)
const shield = ask(
  { card: 'heartbeat', choose: 'trash-card' },
  ({ g, p }: CardContext) => g.pick(R, msg('Trash'), g.rig, false, p, { purpose: 'trash' }),
  function* ({ g }, t) {
    if (t && damage(g)) {
      g.flags[damage(g)!]--
      return yield* g.trashAsCost(t)
    }
  },
)
const beat = ask(
  { card: 'heartbeat', choose: 'prevent' },
  ({ g, p }: CardContext) =>
    g.yes(
      R,
      { prompt: cardName(p), yesTerms: preventDamage(1, { cost: msg('Trash {0} installed cards', 1) }) },
      p,
      'preventDamage',
    ),
  function* (data, yes) {
    if (yes) return yield* shield(data)
  },
)
const grounds = ask(
  { card: 'hunting_grounds', choose: 'prevent-encounter' },
  ({ g, p }: CardContext) => g.yes(R, msg('Prevent encounter ability?'), p),
  function* ({ g, p }, yes) {
    if (yes) {
      p.marks.used = g.serial
      g.run!.flags.preventEncounter = 1
    }
  },
)
const feed = cardRule(
  'hunting_grounds',
  ({ g, p }: CardContext) => g.installFacedown(g.runner.deck.slice(0, 3), p),
  child => child.trash,
)
const directives = ['always_be_running', 'neutralize_all_threats', 'safety_first', 'find_the_truth']
const installDirectives = ({g, p}: CardContext, omitted: number) => {
  delete p.marks.omitDirective
  for (const id of directives.filter((_id, n) => n !== omitted)) g.startWithCard(id, R)
}
const adam = ask(
  { card: 'adam_compulsive_hacker', choose: 'omit-directive' },
  ({ g, p }: CardContext) =>
    choosePrints(
      R,
      msg('Choose the directive to leave out'),
      directives.map(id => cards[id]),
      p,
    ),
  function* (data, i) {
    if (data.p.marks.omitDirective === -1) data.p.marks.omitDirective = i
    else installDirectives(data, i)
  },
)
const think = cardRule(
  'independent_thinking',
  ({ g, chosen }: CardContext & { chosen: { t: Piece; directive: boolean }[] }) => {
    const moved = chosen.filter(q => q.t.zone !== 'installed' || !!q.t.marks.trashBatch)
    return g.draw(R, moved.length * (moved.some(q => q.directive) ? 2 : 1))
  },
  child => child.trash,
)
const thought = selectCards(
  'independent_thinking',
  ({ g, p }: CardContext) => ({
    side: R,
    prompt: msg('Trash'),
    pieces: g.rig,
    count: 5,
    optional: true,
    verb: 'Trash',
    focus: p,
  }),
  function* ({ g, p }, cards) {
    const chosen = cards.map(t => ({ t, directive: g.subtype(t, 'directive') }))
    return yield* think.resolve({ g, p, chosen }, g.trashMany(cards, R))
  },
)
const mute = ask(
  { card: 'dr_lovegood', choose: 'blank' },
  ({ g, p }: CardContext) => g.pick(R, msg('Blank a card this turn'), g.rig, false, p),
  function* ({ g }, t) {
    if (t) t.marks.muted = g.serial
  },
)
const peek = (g: Game) => g.lookAtTop(C, g.corp.deck.slice(0, 1), { side: R })
const truth = ask(
  { card: 'find_the_truth', choose: 'look' },
  ({ g, p }: CardContext) => g.yes(R, msg('Look at the top card of R&D?'), p),
  function* ({ g }, yes) {
    if (yes) peek(g)
  },
)
const clearance = optionalQuestion({ card: 'globalsec_security_clearance', choose: 'look' }, {
  ready: ({ g }) => g.runner.clicks > 0,
  offer: ({ g, p }) =>
    g.yes(
      R,
      { prompt: cardName(p), yesTerms: { effect: msg('Look at the top card of R&D'), cost: msg('Lose 1 click') } },
      p,
    ),
  resolve: function* ({ g, p }, yes) {
    if (yes) {
      g.changeClicks(R, -1, p)
      peek(g)
    }
  },
})
const nexusEnd = cardRule(
  'security_nexus',
  function* ({ g }: CardContext) {
    g.endRun()
  },
  child => child.tag,
)
const trace = resolveTrace({ print: 'security_nexus' }, 5)
const nexus = ask(
  { card: 'security_nexus', choose: 'trace-for-bypass' },
  ({ g, p }: CardContext) => g.yes(R, msg('Initiate a trace to bypass this ice?'), p),
  function* ({ g, p }, yes) {
    if (yes) {
      p.marks.used = g.serial
      return yield* trace(g, p)
    }
  },
)
const breakers = (g: Game) => g.rig.filter(t => g.subtype(t, 'icebreaker'))
const strengthen = (g: Game, p: Piece, t: Piece) => {
  const key = 'strength:' + t.uid
  g.run!.flags[key] = (g.run!.flags[key] || 0) + link(g) * (p.id === 'reboot_security_chip' ? 2 : 1)
}
const cloud = selectCards(
  'security_chip',
  ({ g, p, t }: Target) => ({
    side: R,
    prompt: msg('Choose an icebreaker'),
    pieces: breakers(g).filter(q => q !== t && g.subtype(q, 'cloud')),
    count: g.rig.length,
    optional: true,
    verb: 'Select',
    focus: p,
  }),
  function* ({ g, p }, cards) {
    for (const t of cards) strengthen(g, p, t)
  },
)
const pickBreaker = ask(
  { card: 'security_chip', choose: 'boost-breaker' },
  // "Any number of Cloud icebreakers" includes zero (CR 1.1.3).
  ({ g, p }: CardContext) => g.pick(R, msg('Choose an icebreaker'), breakers(g),
    g.cardPoolVersion >= 6, p, { declineLabel: msg('None') }),
  function* ({ g, p }, t) {
    if (t) {
      strengthen(g, p, t)
      if (g.subtype(t, 'cloud')) return yield* cloud({ g, p, t })
    }
  },
)
const chip = cardRule('security_chip', pickBreaker, child => child.trash)
const jakRun = runOn('jak_sinclair')
const jak = ask(
  { card: 'jak_sinclair', choose: 'run' },
  ({ g, p }: CardContext) => g.yes(R, msg('Run without using programs?'), p),
  function* ({ g, p }, yes) {
    if (yes) return yield* jakRun(g, p)
  },
)
const windfall = cardRule(
  'windfall',
  function* ({ g, p, n }: CardContext & { n: number }) {
    g.gain(R, n, p)
  },
  child => child.trash,
)
const writer = cardRule(
  'technical_writer',
  function* ({ g, p, n }: CardContext & { n: number }) {
    g.gain(R, n, p)
  },
  child => child.trash,
)
const score = (g: Game) => Math.max(0, g.runner.points)

export const destinyRunner: Record<string, Definition> = {
  apex_invasive_predator: { mod: { virtualResources: () => 1 }, ...turn((g, p) => apex({ g, p })) },
  apocalypse: {
    playRestriction: needAllCentrals,
    play: (g, p) => apocalypse.resolve({ g, p }, g.trashMany(g.installed(C), R)),
  },
  prey: {
    play: runOn('prey'),
    when: {
      passIce: (g, p, t) => source(g, p) && !!t?.rezzed && !g.run!.flags.hunted && g.strength(t) <= g.rig.length,
    },
    on: { passIce: (g, p, t) => hunt({ g, p, t: t! }) },
  },
  heartbeat: {
    mod: { mu: () => 1 },
    paidPrevention: true,
    when: { beforeDamage: g => !!damage(g) },
    on: { beforeDamage: (g, p) => beat({ g, p }) },
  },
  harbinger: { turnDownOnTrash: true },
  hunting_grounds: {
    abilities: paid({ cost: trash, effect: msg('Install facedown') }, (g, p) =>
      feed.resolve({ g, p }, g.trashAsCost(p)),
    ),
    when: {
      beforeEncounter: (g, p, t) =>
        !!t && !!encounterAbility(g, t) && !needUnused(g, p) && !g.run?.flags.preventEncounter,
    },
    on: { beforeEncounter: (g, p) => grounds({ g, p }) },
  },
  wasteland: {
    runnerPayoff: { credits: true },
    tracksFirstSelfTrash: true,
    when: {
      trash: (g, p, t) =>
        t?.owner === R && !!t.marks.fromInstalled && t.marks.trashBatch === g.flags.firstSelfTrash && !needUnused(g, p),
    },
    on: {
      trash: function* (g, p) {
        if (!needUnused(g, p)) {
          p.marks.used = g.serial
          g.gain(R, 1, p)
        }
      },
    },
  },
  adam_compulsive_hacker: {
    ai: { startingRig: { choices: directives, count: directives.length - 1 } },
    when: { openingStack: (_g, p, t) => t === p },
    on: {
      // Choose with the identities revealed, before seeing the opening grip.
      // The directives only become active once setup is complete.
      openingStack: function* (g, p) {
        // Some early editions include only Adam's original three.
        if (g.publicFormat && historicalFormat(g.publicFormat)) {
          const omitted = directives.findIndex(id => !cardPool(g).has(id))
          if (omitted >= 0) {
            p.marks.omitDirective = omitted
            return
          }
        }
        p.marks.omitDirective = -1
        return yield* adam({ g, p })
      },
      setup: function* (g, p) {
        // Older saved openings still awaiting this decision.
        if (p.marks.omitDirective == null) return yield* adam({ g, p })
        installDirectives({ g, p }, p.marks.omitDirective)
      },
    },
  },
  independent_thinking: { runnerPayoff: { draw: true }, play: (g, p) => thought({ g, p }) },
  brain_chip: { mod: { mu: score, handSize: score } },
  multithreader: {
    recurring: 2,
    creditFor: (_g, _p, purpose, t) => purpose === 'ability' && t?.card.type === 'program',
  },
  always_be_running: {
    mod: { runFirstAction: () => 1 },
    abilities: toolBreak(
      msg('Break 1'),
      1,
      msg('{0} clicks', 2),
      function* (g, p) {
        p.marks.used = g.serial
        g.spendClicks(R, 2, p)
      },
      { target: needUnused, cost: g => needClicks(2, g.runner.clicks) },
    ),
  },
  dr_lovegood: turn((g, p) => mute({ g, p })),
  neutralize_all_threats: {
    ...access('hq', 1),
    tracksTrashAccess: true,
    when: { access: (g, _p, t) => t?.card.trash != null && g.flags.trashableAccess === 1 },
    on: {
      access: function* (g, p, t) {
        g.revealCards(C, [t!], { by: p })
        g.flags['forceTrash:' + t!.uid] = 1
      },
    },
  },
  safety_first: {
    runnerPayoff: { draw: true },
    mod: { handSize: () => -2 },
    when: { turnEnd: g => g.active === R && g.runner.hand.length < g.handSize(R) },
    on: { turnEnd: g => g.draw(R, 1) },
  },
  find_the_truth: {
    when: { success: g => g.flags.success === 1, cardDrawn: (_g, _p, t) => t?.owner === R },
    on: {
      success: (g, p) => truth({ g, p }),
      cardDrawn: function* (g, p, t) {
        g.revealCards(R, [t!], { by: p })
      },
    },
  },
  sunny_lebeau_security_specialist: {},
  security_chip: {
    abilities: paid(
      { effect: msg('Choose an icebreaker'), cost: trash },
      (g, p) => chip.resolve({ g, p }, g.trashAsCost(p)),
      g => (duringRun(g) ? undefined : msg('Only during a run.')),
    ),
  },
  security_nexus: {
    mod: { mu: () => 1, link: () => 1 },
    when: { encounter: (g, p) => !needUnused(g, p) },
    on: { encounter: (g, p) => nexus({ g, p }) },
    traces: {
      play: {
        consequenceMessage: msg('Give 1 tag and end the run'),
        success: (g, p) => nexusEnd.resolve({ g, p }, g.tag(1)),
        failure: function* (g, p) {
          bypass(g, p)
        },
      },
    },
  },
  globalsec_security_clearance: {
    playRestriction: g => (link(g) >= 2 ? undefined : msg('Requires 2 link')),
    when: { turnStart: ownerTurn },
    on: { turnStart: clearance },
  },
  jak_sinclair: {
    cost: g => -link(g),
    when: { turnStart: ownerTurn, runStart: source },
    on: {
      turnStart: (g, p) => jak({ g, p }),
      runStart: function* (g) {
        g.run!.flags.noPrograms = 1
      },
    },
  },
  employee_strike: { blanksOpponent: true },
  windfall: {
    runnerPayoff: { credits: true },
    play: function* (g, p) {
      g.shuffle(R)
      const t = g.runner.deck[0]
      if (t)
        return yield* windfall.resolve({ g, p, n: t.card.type === 'event' ? 0 : t.card.cost || 0 }, g.trashMany([t], R))
    },
  },
  technical_writer: {
    when: { install: (_g, _p, t) => !!t?.faceup && ['hardware', 'program'].includes(t.card.type) },
    on: {
      install: function* (g, p) {
        g.store(p, 1)
      },
    },
    abilities: click(
      publicQuote((_g, p) => ({ effect: msg('Take {0}₡', p.counters.credit || 0), ...boardCosts.trash, creditGain: true })),
      undefined,
      (g, p) => writer.resolve({ g, p, n: p.counters.credit || 0 }, g.trashAsCost(p)),
    ),
  },
}
