import { cardTypeLabels, chooseCardType } from '../shared/typeChoices.ts'
import { preventsDamageCost } from '../../requirements.ts'
import { publicQuote } from '../shared/abilityDisplay.ts'
import { abilityMode, type Game, type Definition, type CardContext, type Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardName, labeled, serverName, msg, joinMessages } from '../../messages.ts'
import { needCounter, needUnused } from '../../activated.ts'
import { def } from '../../pieces.ts'
import { purge, sharedVirusPool, viruses } from '../../purge.ts'
import { needIce, breakRestriction } from '../../breakRequirements.ts'
import { namedSub } from '../../ruleIndex.ts'
import { corp, counter } from '../../logMessages.ts'
import { click as loseClick, encounterBonus } from '../shared/ice.ts'
import { C, R, ability, adv, atStart } from '../shared/assets.ts'
import { addCounters } from '../shared/counters.ts'
import { needTag, needLastSuccess, actionChange, resolveTrace } from '../shared/events.ts'
import { mayGain } from '../shared/optionalRewards.ts'
import { turn, click, paid, both, extra } from '../shared/rig.ts'
import { bypass } from '../shared/runs.ts'
import { selectCards, shuffleIntoRD, trashFromHand } from '../shared/selection.ts'

type Target = CardContext & { t: Piece }
const trash = msg('Trash this card')
const cash = (n: number) => msg('Gain {0} credits', n)
const lewi = ask(
  { card: 'lewi_guilherme', choose: 'upkeep' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      cardName(p),
      [
        { value: 'yes', ...labeled(msg('Lose 1 credit')) },
        { value: 'no', ...labeled(trash) },
      ],
      p,
    ),
  function* ({ g, p }, lose) {
    if (!lose) g.gain(R, -1, p)
    else return yield* g.trash(p)
  },
)
const server = ask(
  { card: 'plague', choose: 'server' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      msg('Choose a server'),
      g.servers.map(s => ({ value: s.id, ...labeled(serverName(s.label)) })),
      p,
    ),
  function* ({ g, p }, s) {
    p.marks['plague:' + g.servers[s].id] = 1
  },
)
const virusPrograms = (g: Game) => g.rig.filter(t => t.faceup && t.card.type === 'program' && g.subtype(t, 'virus'))
const transfer = ask(
  { card: 'friday_chip', choose: 'move-counter' },
  ({ g, p }: CardContext) => g.pick(R, msg('Move 1 virus counter'), virusPrograms(g), true, p),
  function* ({ g, p }, t) {
    if (t) {
      addCounters(g, p, 'virus', -1)
      addCounters(g, t, 'virus', 1, p)
    }
  },
)
const knob = ask(
  { card: 'knobkierie', choose: 'virus' },
  ({ g, p }: CardContext) => g.pick(R, msg('+{0}', counter(1, 'virus')), virusPrograms(g), true, p),
  function* ({ g, p }, t) {
    if (t) addCounters(g, t, 'virus', 1, p)
  },
)
const contaminate = ask(
  { card: 'contaminate', choose: 'virus' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      msg('+{0}', counter(3, 'virus')),
      g.rig.filter(t => !viruses(g, t)),
      false,
      p,
    ),
  function* ({ g, p }, t) {
    if (t) addCounters(g, t, 'virus', 3, p)
  },
)
const acacia = ask(
  { card: 'acacia', choose: 'credits' },
  ({ g, p }: CardContext) => g.yes(R, joinMessages([cash(g.flags.purgedCounters || 0), trash]), p),
  function* ({ g, p }, yes) {
    if (yes) {
      g.gain(R, g.flags.purgedCounters || 0, p)
      return yield* g.trash(p)
    }
  },
)
const zer0 = cardRule(
  'zer0',
  function* ({ g, p }: CardContext) {
    g.gain(R, 1, p)
    return yield* g.draw(R, 2)
  },
  child => child.damage,
)
const hippo = ask(
  { card: 'hippo', choose: 'trash-ice' },
  ({ g, p, t }: Target) =>
    g.yes(
      R,
      { prompt: cardName(p), yesTerms: { cost: msg('Remove from game'), effect: msg('Trash {0}', cardName(t)) } },
      p,
    ),
  function* ({ g, p, t }, yes) {
    if (yes) {
      g.removeFromGame(p)
      return yield* g.trash(t)
    }
  },
)
const breakers = (g: Game) => g.rig.filter(t => t.faceup && g.subtype(t, 'icebreaker') && !g.subtype(t, 'ai'))
const boost3 = msg('+{0} strength', 3)
const takobi = ask(
  { card: 'takobi', choose: 'boost' },
  ({ g, p }: CardContext) => g.pick(R, boost3, breakers(g), false, p),
  function* ({ g, p }, t) {
    if (t) {
      addCounters(g, p, 'power', -2)
      encounterBonus(g, t, 3)
    }
  },
)
const bomb = cardRule(
  'logic_bomb',
  function* ({ g, p }: CardContext) {
    bypass(g, p)
    g.changeClicks(R, -g.runner.clicks, p)
  },
  child => child.trash,
)
const edgeBreak = (g: Game, p: Piece) => g.run!.subs.at(p.id === 'kongamato' ? 0 : -1)
const edgeEffect = function* ({ g, p }: CardContext) {
  const sub = edgeBreak(g, p)
  if (sub && !sub.broken) return yield* g.breakSubs(p, 1, [sub])
}
const first = cardRule('kongamato', edgeEffect, child => child.trash)
const last = cardRule('gbahali', edgeEffect, child => child.trash)
const edge = (front: boolean) =>
  paid(
    { cost: trash, effect: front ? msg('Break the first subroutine') : msg('Break the last subroutine') },
    (g, p) => (front ? first : last).resolve({ g, p }, g.trashCosts([p])),
    (g, p, _s, phase) =>
      needIce(g, phase) ??
      breakRestriction(g, p) ??
      (!edgeBreak(g, p) || edgeBreak(g, p)!.broken ? msg('No available subroutines') : undefined),
  )
const runnerTrash = (_g: Game, _p: Piece, t?: Piece) => !!t?.marks.runnerTrash
const remote = (s: string) => !['hq', 'rd', 'archives'].includes(s)
const scoreAs = (n: number, a: number, clicks: number) =>
  ability(
    { effect: msg('Score'), ...(a && { cost: counter(a, 'advancement') }) },
    msg('Score'),
    clicks,
    function* (g, p) {
      if (a) addCounters(g, p, 'advancement', -a)
      g.addToScore(p, C, n)
    },
    a ? (_g, p) => needCounter(p, 'advancement', a) : undefined,
  )
const income = mayGain('credit'),
  virus = mayGain('virus'),
  power = mayGain('power')
const breachRD = (g: Game) => !!g.run?.flags['breaching:rd']
const virtual = (g: Game, t: Piece) => t.card.type === 'resource' && g.subtype(t, 'virtual')
const tech = (g: Game, _p: Piece, t?: Piece) =>
  t?.owner === R && (t.card.type === 'hardware' || t.card.type === 'program' || virtual(g, t))
const tags = (g: Game) => g.runner.tags + g.mod('additionalTags')
const portal = cardRule(
  'personalized_portal',
  function* ({ g, p }: CardContext) {
    if (g.runner.hand.length > 1) return yield* mayGain('credit', Math.floor(g.runner.hand.length / 2))(g, p)
  },
  child => child.draw,
)
const reverse = cardRule(
  'reverse_infection',
  function* ({ g }: CardContext) {
    return yield* g.trashMany(g.runner.deck.slice(0, Math.floor(g.flags.purgedCounters / 3)), C)
  },
  { owns: child => child.event === 'purge' },
)
const infection = ask(
  { card: 'reverse_infection', choose: 'purge' },
  ({ g, p }: CardContext) =>
    g.choose(
      C,
      cardName(p),
      [
        { value: 'yes', ...labeled(msg('Purge virus counters')) },
        { value: 'no', ...labeled(cash(2)) },
      ],
      p,
    ),
  function* ({ g, p }, yes) {
    if (!yes) return yield* reverse.resolve({ g, p }, purge(g, p))
    g.gain(C, 2, p)
  },
)
const renewal = cardRule(
  'urban_renewal',
  ({ g, p }: CardContext) => g.damage(4, 'meat', p),
  child => child.trash,
)
const rashida = cardRule(
  'rashida_jaheem',
  function* ({ g, p }: CardContext) {
    g.gain(C, 3, p)
    return yield* g.draw(C, 3)
  },
  child => child.trash,
)
const collect = ask(
  { card: 'rashida_jaheem', choose: 'draw' },
  ({ g, p }: CardContext) =>
    g.yes(
      C,
      { prompt: cardName(p), yesTerms: { cost: trash, effect: joinMessages([cash(3), msg('Draw {0} cards', 3)]) } },
      p,
    ),
  function* ({ g, p }, yes) {
    if (yes) return yield* rashida.resolve({ g, p }, g.trashCosts([p]))
  },
)
const advance = cardRule(
  'calibration_testing',
  function* ({ g, p, t }: Target) {
    if (t.zone === 'installed') g.placeAdvancement(t, 1, p)
  },
  child => child.trash,
)
const root = (g: Game, p: Piece) => g.servers.find(s => s.id === p.server)!.root.filter(q => q !== p)
const calibration = ask(
  { card: 'calibration_testing', choose: 'advance' },
  ({ g, p }: CardContext) => g.pick(C, msg('Place 1 advancement counter'), root(g, p), false, p),
  function* ({ g, p }, t) {
    if (t) return yield* advance.resolve({ g, p, t }, g.trashCosts([p]))
  },
)
const vault = cardRule(
  'bio_vault',
  function* ({ g }: CardContext) {
    g.endRun()
  },
  child => child.trash,
)
const front = cardRule(
  'ngo_front',
  function* ({ g, p, n }: CardContext & { n: number }) {
    g.gain(C, n, p)
  },
  child => child.trash,
)
const ngo = (n: number, a: number) =>
  ability(
    { effect: cash(n), cost: joinMessages([trash, counter(a, 'advancement')]) },
    cash(n),
    0,
    function* (g, p) {
      addCounters(g, p, 'advancement', -a)
      return yield* front.resolve({ g, p, n }, g.trashCosts([p]))
    },
    (_g, p) => needCounter(p, 'advancement', a),
  )
const recycle = shuffleIntoRD('genotyping', 'discard', () => ({ count: 4, optional: true }))
const gene = cardRule(
  'genotyping',
  function* ({ g, p }: CardContext) {
    yield* recycle({ g, p })
  },
  child => child.trash,
)
const shuffle = shuffleIntoRD('distract_the_masses', 'discard', () => ({ count: 2, optional: true }))
const discard = trashFromHand('distract_the_masses', () => ({ count: 2, optional: true }))
const masses = cardRule(
  'distract_the_masses',
  function* ({ g, p }: CardContext) {
    yield* shuffle({ g, p })
  },
  { owns: child => child.choice === 'trash-from-hand' || child.trash },
)
const intake = ask(
  { card: 'intake', choose: 'grip' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Return an installed card to the grip'),
      g.rig.filter(t => t.faceup && (t.card.type === 'program' || virtual(g, t))),
      false,
      p,
    ),
  function* ({ g }, t) {
    if (t) return yield* g.uninstall(t, 'hand')
  },
)
const notArchives = (_g: Game, p: Piece) => p.zone !== 'discard'
const second = cardRule(
  'self_growth_program',
  function* ({ g, t }: Target) {
    if (t.zone === 'installed') return yield* g.uninstall(t, 'hand')
  },
  child => child.trash || child.event === 'uninstall',
)
const selfGrowth = selectCards(
  'self_growth_program',
  ({ g, p }: CardContext) => ({
    side: C,
    prompt: msg('Return an installed card to the grip'),
    pieces: g.rig,
    count: 2,
    verb: 'Return',
    focus: p,
  }),
  function* ({ g, p }, cards) {
    const [q, t] = cards.sort((a, b) => (a.host === b ? -1 : b.host === a ? 1 : 0))
    if (t) return yield* second.resolve({ g, p, t }, g.uninstall(q, 'hand'))
    if (q) return yield* g.uninstall(q, 'hand')
  },
)
const lastTrash = (g: Game) =>
  g.flags.lastTrash ? undefined : msg('The Runner must have trashed a Corp card last turn.')
const targets = (g: Game) =>
  g.rig.filter(t => t.faceup && (t.card.type === 'hardware' || (t.card.type === 'resource' && !virtual(g, t))))
const needTarget = msg('No eligible card')
const wake = ask(
  { card: 'wake_up_call', choose: 'damage' },
  ({ g, p, t }: Target) =>
    g.choose(
      R,
      cardName(p),
      [
        { value: 'yes', ...labeled(msg('Trash {0}', cardName(t))) },
        { value: 'no', ...labeled(msg('{0} meat damage', 4)) },
      ],
      t,
    ),
  function* ({ g, p, t }, yes) {
    if (!yes) return yield* g.trashMany([t], R)
    return yield* g.damage(4, 'meat', p)
  },
)
const alarm = ask(
  { card: 'wake_up_call', choose: 'target' },
  ({ g, p }: CardContext) => g.pick(C, msg('Choose a card'), targets(g), false, p),
  function* ({ g, p }, t) {
    if (t) return yield* wake({ g, p, t })
  },
)
const threat = ask(
  { card: 'threat_assessment', choose: 'tags' },
  ({ g, p, t }: Target) =>
    g.choose(
      R,
      cardName(p),
      [
        { value: 'yes', ...labeled(msg('Take 2 tags')) },
        { value: 'no', ...labeled(joinMessages([cardName(t), msg('Top of stack')])) },
      ],
      t,
    ),
  function* ({ g, p, t }, yes) {
    if (!yes) return yield* g.tag(2, false, p)
    return yield* g.uninstall(t, 'deck')
  },
)
const assess = ask(
  { card: 'threat_assessment', choose: 'target' },
  ({ g, p }: CardContext) => g.pick(C, msg('Choose a card'), g.rig, false, p),
  function* ({ g, p }, t) {
    if (t) return yield* threat({ g, p, t })
  },
)
const riot = ask(
  { card: 'riot_suppression', choose: 'damage' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      cardName(p),
      [
        { value: 'yes', ...labeled(msg('Suffer 1 core damage')) },
        { value: 'no', ...labeled(msg('Lose 3 clicks next turn')) },
      ],
      p,
    ),
  function* ({ g, p }, yes) {
    if (!yes) return yield* g.damage(1, 'core', p, true)
    actionChange(g, p, -3)
  },
)
const standardTypes = ['event', 'resource', 'program', 'hardware', 'asset', 'ice', 'operation', 'upgrade', 'agenda', 'identity'] as const
const standard = ask(
  { card: 'standard_procedure', choose: 'card-type' },
  ({ g, p }: CardContext) =>
    g.choose(C, (g.cardPoolVersion ?? 4) >= 6 ? chooseCardType : cardName(p),
      standardTypes.slice(0, g.legacyChoices ? 4 : standardTypes.length)
        .map(value => ({ value, ...labeled(cardTypeLabels[value]) })), p),
  function* ({ g, p }, type) {
    if ((g.cardPoolVersion ?? 4) >= 6) g.log(corp(cardTypeLabels[standardTypes[type]]))
    g.revealCards(R, g.runner.hand, { by: p })
    g.gain(
      C,
      2 * g.runner.hand.filter(q => q.card.type === standardTypes[type]).length,
      p,
    )
  },
)
const warden = namedSub(['granted', 'warden'], {
  ...labeled(msg('The Runner loses [click].')),
  effect: loseClick,
  native: false,
  origin: 'warden',
})
export const kitara: Record<string, Definition> = {
  zamba: {
    runnerPayoff: { credits: true },
    mod: { mu: () => 2 }, on: { expose: income },
  },
  lewi_guilherme: {
    mod: { opposingHandSize: () => -1 },
    ...turn((g, p) => (g.runner.credits ? lewi({ g, p }) : g.trash(p))),
  },
  cyberdelia: {
    runnerPayoff: { credits: true },
    mod: { mu: () => 1 },
    when: { fullBreak: g => g.flags.fullyBroken === 1 },
    on: {
      fullBreak: function* (g, p) {
        g.gain(R, 1, p)
      },
    },
  },
  upya: {
    when: { success: g => g.run?.server === 'rd' },
    on: { success: power },
    abilities: click(
      { effect: msg('Gain {0} clicks', 2), cost: counter(3, 'power') },
      undefined,
      function* (g, p) {
        addCounters(g, p, 'power', -3)
        g.changeClicks(R, 2, p)
      },
      (g, p) => needUnused(g, p) ?? needCounter(p, 'power', 3),
      { markUsed: true, additionalCost: true },
    ),
  },
  gene_splicer: { advanceable: true, access: (g, p) => g.damage(adv(p), 'net', p), abilities: scoreAs(1, 3, 1) },
  genotyping: {
    removeAfterPlay: true,
    play: (g, p) => gene.resolve({ g, p }, g.trashMany(g.corp.deck.slice(0, 2), C)),
  },
  echo_chamber: { abilities: scoreAs(1, 0, 3) },
  self_growth_program: { playRestriction: needTag, play: (g, p) => selfGrowth({ g, p }) },
  calibration_testing: {
    location: remote,
    abilities: ability(
      { cost: trash, effect: msg('Place 1 advancement counter') },
      msg('Advance'),
      0,
      (g, p) => calibration({ g, p }),
      (g, p) => (root(g, p).length ? undefined : needTarget),
    ),
  },
  urban_renewal: {
    rez: function* (g, p) {
      addCounters(g, p, 'power', 3)
    },
    ...atStart(function* (g, p) {
      addCounters(g, p, 'power', -1)
      if (!p.counters.power) return yield* renewal.resolve({ g, p }, g.trash(p))
    }),
  },
  wake_up_call: {
    playRestriction: g => lastTrash(g) ?? (targets(g).length ? undefined : needTarget),
    removeAfterPlay: true,
    play: (g, p) => alarm({ g, p }),
  },
  acacia: {
    runnerPayoff: { credits: true },
    on: { purge: (g, p) => acacia({ g, p }) },
  },
  plague: {
    install: (g, p) => server({ g, p }),
    when: { success: (g, p) => !!p.marks['plague:' + g.run!.server] },
    on: { success: mayGain('virus', 2) },
  },
  takobi: {
    on: { fullBreak: power },
    abilities: paid(
      { effect: boost3, cost: counter(2, 'power') },
      (g, p) => takobi({ g, p }),
      (g, p, _s, phase) =>
        needIce(g, phase) ?? needCounter(p, 'power', 2) ?? (breakers(g).length ? undefined : needTarget),
    ),
  },
  kongamato: { abilities: edge(true) },
  threat_assessment: {
    playRestriction: g => lastTrash(g) ?? (g.rig.length ? undefined : needTarget),
    removeAfterPlay: true,
    play: (g, p) => assess({ g, p }),
  },
  economic_warfare: {
    playRestriction: needLastSuccess,
    play: function* (g, p) {
      if (g.runner.credits >= 4) g.gain(R, -4, p)
    },
  },
  forced_connection: {
    revealFromRD: true,
    when: { access: notArchives },
    access: resolveTrace({ print: 'forced_connection' }, 3),
    traces: { play: { consequenceMessage: msg('Take 2 tags'), success: (g, p) => g.tag(2, false, p) } },
  },
  ngo_front: { advanceable: true, abilities: both(ngo(5, 1), abilityMode('two-counters', ngo(8, 2))) },
  distract_the_masses: {
    removeAfterPlay: true,
    play: function* (g, p) {
      g.gain(R, 2, p)
      return yield* masses.resolve({ g, p }, discard({ g, p }))
    },
  },
  exer: {
    when: { breach: breachRD },
    on: {
      breach: function* (g) {
        g.run!.extra++
      },
      purge: (g, p) => g.trash(p),
    },
  },
  friday_chip: {
    when: {
      trash: runnerTrash,
      turnStart: (g, p) => g.active === R && p.counters.virus > 0 && virusPrograms(g).length > 0,
    },
    on: { trash: virus, turnStart: (g, p) => transfer({ g, p }) },
  },
  corporate_grant: {
    when: {
      install: (g, _p, t) =>
        t?.owner === R &&
        ['hardware', 'program', 'resource', 'facedown'].reduce((n, k) => n + (g.flags['install:' + k] || 0), 0) === 1,
    },
    on: {
      install: function* (g, p) {
        if (g.corp.credits) g.gain(C, -1, p)
      },
    },
  },
  gbahali: { abilities: edge(false) },
  reverse_infection: { play: (g, p) => infection({ g, p }) },
  personalized_portal: atStart((g, p) => portal.resolve({ g, p }, g.draw(R, 1))),
  death_and_taxes: {
    declineRest: { timing: 'trash', since: 6 },
    when: {
      install: (_g, _p, t) => t?.owner === R,
      trash: (_g, _p, t) => !!t?.marks.fromInstalled && !t.marks.byGame && !t.marks.byCorp,
    },
    on: { install: income, trash: income },
  },
  technoco: { mod: { installCost: (g, p, t) => +tech(g, p, t) }, when: { install: tech }, on: { install: income } },
  knobkierie: {
    mod: { virusMemory: () => 3 },
    when: { success: g => g.flags.success === 1 && virusPrograms(g).length > 0 },
    on: { success: (g, p) => knob({ g, p }) },
  },
  nyashia: {
    install: function* (g, p) {
      addCounters(g, p, 'power', 3)
    },
    when: { breach: (g, p) => breachRD(g) && p.counters.power > 0 },
    on: { breach: extra(1) },
  },
  consume: {
    runnerPayoff: { credits: true },
    when: { trash: runnerTrash },
    on: { trash: virus },
    abilities: click(
      publicQuote((g, p) => ({ effect: cash(2 * viruses(g, p)) })),
      undefined,
      function* (g, p) {
        const shared = sharedVirusPool(g, p)
        g.gain(R, 2 * viruses(g, p), p)
        if (p.counters.virus) addCounters(g, p, 'virus', -p.counters.virus)
        if (shared) addCounters(g, shared, 'virus', -shared.counters.virus, p)
      },
      (g, p) => viruses(g, p) ? undefined : needCounter(p, 'virus'),
    ),
  },
  bio_vault: {
    location: remote,
    advanceable: true,
    abilities: ability(
      { effect: msg('End the run'), cost: joinMessages([trash, counter(2, 'advancement')]) },
      msg('End the run'),
      0,
      function* (g, p) {
        addCounters(g, p, 'advancement', -2)
        return yield* vault.resolve({ g, p }, g.trashCosts([p]))
      },
      (g, p) => (!g.run || g.run.flags.offRun ? msg('Only during a run.') : needCounter(p, 'advancement', 2)),
    ),
  },
  rashida_jaheem: atStart((g, p) => collect({ g, p })),
  contaminate: {
    play: (g, p) => contaminate({ g, p }),
  },
  logic_bomb: {
    abilities: paid(
      { effect: joinMessages([msg('Bypass'), msg('Lose all remaining clicks')]), cost: trash },
      (g, p) => bomb.resolve({ g, p }, g.trashCosts([p])),
      (g, p, _s, phase) =>
        needIce(g, phase) ??
        (def(g.run!.ice!).noBypass || g.mod('noBypass', g.run!.ice) ? msg('Cannot bypass this ice.') : undefined),
    ),
  },
  warden_fatuma: { bioroidPrefix: warden },
  standard_procedure: { playRestriction: needLastSuccess, play: (g, p) => standard({ g, p }) },
  intake: {
    revealFromRD: true,
    when: { access: notArchives },
    access: resolveTrace({ print: 'intake' }, 4),
    traces: {
      play: { consequenceMessage: msg('Return an installed card to the grip'), success: (g, p) => intake({ g, p }) },
    },
  },
  zer0: {
    runnerPayoff: { draw: true, credits: true },
    abilities: click(
      { effect: joinMessages([cash(1), msg('Draw {0} cards', 2)]), cost: msg('Suffer 1 net damage') },
      undefined,
      (g, p) => zer0.resolve({ g, p }, g.damage(1, 'net', p, true)),
      (g, p) =>
        needUnused(g, p) ??
        (preventsDamageCost(g, 'net') ? msg('Ability blocked') : g.runner.hand.length ? undefined : needTarget),
      { additionalCost: true, markUsed: true },
    ),
  },
  hippo: {
    when: {
      fullBreak: g =>
        !!g.run &&
        !g.run.flags.offRun &&
        g.flags.fullyBrokenOuter === 1 &&
        g.servers.find(s => s.id === g.run!.server)?.ice.at(-1) === g.run.ice,
    },
    on: { fullBreak: (g, p) => hippo({ g, p, t: g.run!.ice! }) },
  },
  riot_suppression: { playRestriction: lastTrash, removeAfterPlay: true, play: (g, p) => riot({ g, p }) },
  market_forces: {
    playRestriction: needTag,
    play: function* (g, p) {
      const n = Math.min(3 * tags(g), g.runner.credits)
      g.gain(R, -n, p)
      g.gain(C, n, p)
    },
  },
  high_profile_target: { playRestriction: needTag, play: (g, p) => g.damage(2 * tags(g), 'meat', p) },
  false_flag: {
    advanceable: true,
    access: (g, p) => g.tag(Math.floor(adv(p) / 2), false, p),
    abilities: scoreAs(3, 7, 1),
  },
}
