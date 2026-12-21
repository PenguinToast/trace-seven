import { tagCount } from '../../requirements.ts'
import { iceBoostAmount } from '../shared/iceAmounts.ts'
import { suggestAmount } from '../shared/amountSuggestions.ts'
import { isTagged } from '../../requirements.ts'
import { terminalCorp } from './terminalCorp.ts'
import { redCorp } from './redCorp.ts'
import { flashpointCorp } from './flashpointCorp.ts'
import { mumbadCorp } from './mumbadCorp.ts'
import { destinyCorp } from './destinyCorp.ts'
import { sansanCorp } from './sansanCorp.ts'
import { orderCorp } from './orderCorp.ts'
import { lunarCorp } from './lunarCorp.ts'
import { honorCorp } from './honorCorp.ts'
import { spinCorp } from './spinCorp.ts'
import { creationCorp } from './creationCorp.ts'
import { precedesIce } from '../../timing.ts'
import { canRez, rezFee } from '../../rez.ts'
import type { Match } from '../../match.ts'
import { needCounter, needRun } from '../../activated.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece, TraceRule } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardAlias, cardName, joinMessages, labeled, msg, serverName, opaque } from '../../messages.ts'
import { accessOrigin, printed } from '../../pieces.ts'
import { ability, adv, atStart, paidTrap } from '../shared/assets.ts'
import { searchToHQ } from '../shared/deck.ts'
import { advanceRoot, encounterRez, endRunWindow, threatened } from '../shared/corpTiming.ts'
import { advanceable, amounts, C, defineRDOrder, ice, link, needLastSteal, needLastSuccess, needTag, R, resolveTrace } from '../shared/events.ts'
import { advance, agendaTarget, all, count, forfeit, free, iceAt, paid } from '../shared/extras.ts'
import { advancesToScore } from '../shared/amountSuggestions.ts'
import { campaignText, gain, ice as defenses, load, opClicks, opMoney, take, takeByClick } from '../shared/gateway.ts'
import { end, tag, swapIce } from '../shared/ice.ts'
import { pickGroup, selectCards, shuffleIntoRD } from '../shared/selection.ts'

const damage = (n: number, type: 'net' | 'meat' | 'core' = 'net'): Effect => (g, p) => g.damage(n, type, p)
const protects = (p: Piece, t?: Piece) => !!t && ice(t) && p.server === t.server
const rezzed = (t: Piece) => t.rezzed
const activeTrap = (g: Game, p: Piece) => p.zone === 'installed' && (adv(p) > 0 || g.manualTiming(C))
const campaign = (total: number, payout: number): Definition => ({
  rez: load(total, 'rez'), ...atStart(take(payout, true)), orderText: campaignText(payout),
  ai: { startPayout: payout, deferredIncome: true },
})

const secretary = selectCards('aggressive_secretary', ({ g, p }: CardContext) => ({
  side: C, focus: p, prompt: msg('Trash a program'), verb: 'Trash', purpose: 'trash',
  count: adv(p), pieces: g.rig.filter(t => printed(t)?.type === 'program'),
}), ({ g }, targets) => g.trashMany(targets, C))

const kaguya = selectCards('shipment_from_kaguya', ({ g, p }: CardContext) => ({
  side: C, focus: p, prompt: msg('Place 1 advancement on each of up to 2 cards'),
  count: 2, pieces: all(g).filter(advanceable), optional: true, verb: 'Advance', purpose: 'advance',
}), function* ({ g, p }, targets): Flow {
  for (const t of targets) g.placeAdvancement(t, 1, p)
})

const toHQ = (card: string, pile: 'discard' | 'deck'): Effect => {
  const pick = ask({ card, choose: 'add-to-hq' },
    ({ g, p }: CardContext) => g.pick(C, msg('Add a card to HQ'), g.corp[pile], false, p, { verb: 'To HQ' }),
    function* ({ g }, t): Flow {
      if (t) g.move(t, 'hand')
      if (pile === 'deck') g.shuffle(C)
    })
  return (g, p) => pick({ g, p })
}

const pickFreeRez = ask({ card: 'priority_requisition', choose: 'rez-ice' },
  ({ g, p }: CardContext) => g.pick(C, msg('Rez a piece of ice for free'), defenses(g).filter(t => canRez(g as Match, t, Infinity)), true, p),
  function* ({ g }, t): Flow {
    if (t) return yield* g.rez(t, Infinity)
  })

const hostile = cardRule('hostile_takeover', ({ g }: CardContext) => g.badPublicity(1), child => child.event === 'agendaOpCredit')
const snare = cardRule('snare', function* ({ g, p }: CardContext) {
  const damage = g.flags.snareDamage ?? 3
  delete g.flags.snareDamage
  if (damage) return yield* g.damage(damage, 'net', p)
  // This was still the first imminent net damage even though it was prevented.
  g.flags['attempt:net'] = (g.flags['attempt:net'] || 0) + 1
}, { owns: child => child.tag })
const bounty = cardRule('posted_bounty', function* ({ g, p, tagged }: CardContext & { tagged?: true }): Flow {
  if (tagged) return yield* g.badPublicity(1)
  return yield* bounty.resolve({ g, p, tagged: true }, g.tag(1, false, p))
}, child => child.event === 'forfeit' || child.tag)
const takeBounty = ask({ card: 'posted_bounty', choose: 'forfeit' },
  ({ g, p }: CardContext) => g.yes(C, msg('Forfeit this agenda'), p, 'forfeit'),
  function* (data, yes): Flow {
    if (yes) return yield* bounty.resolve(data, forfeit(data.g, data.p))
  })

const order = defineRDOrder('precognition', C, { inPlace: true })

type Batch = CardContext & { remaining: number }
const mirror = cardRule('shipment_from_mirrormorph', function* (data: Batch): Flow {
  if (data.remaining) return yield* installNext(data)
}, { owns: child => child.install })
const installNext = ask({ card: 'shipment_from_mirrormorph', choose: 'install-next' },
  ({ g, p }: Batch) => g.pick(C, msg('Choose a card to install'), g.corp.hand.filter(t => g.canInstall(t)), true, p, { installDiscount: 0 }),
  function* ({ g, p, remaining }, t): Flow {
    if (t) return yield* mirror.resolve({ g, p, remaining: remaining - 1 }, g.install(t))
  })

type Beta = CardContext & { top: Piece[] }
const beta = cardRule('accelerated_beta_test', function* (data: Beta): Flow {
  return yield* betaPick({ ...data, top: data.top.filter(t => t.zone === 'deck') })
}, { owns: child => child.mechanic === 'install-and-rez' })
const betaPick = ask({ card: 'accelerated_beta_test', choose: 'free-install' },
  ({ g, p, top }: Beta) => g.pick(C, msg('Install and rez for free'), top.filter(t => ice(t) && g.canInstall(t, Infinity)),
    true, p, { fromTop: top, purpose: 'install' }),
  function* ({ g, p, top }, t): Flow {
    if (!t) return yield* g.trashMany(top, C)
    return yield* beta.resolve({ g, p, top: top.filter(q => q !== t) }, free(g, t))
  })
const betaStart = ask({ card: 'accelerated_beta_test', choose: 'look-at-top' },
  ({ g, p }: CardContext) => g.yes(C, p.id === 'reboot_accelerated_beta_test'
    ? joinMessages([msg('Top of R&D'), msg('{0} cards', 2)]) : msg('Look at the top 3 cards of R&D'), p, 'optional'),
  function* ({ g, p }, yes): Flow {
    if (!yes) return
    const top = g.corp.deck.slice(0, p.id === 'reboot_accelerated_beta_test' ? 2 : 3)
    g.lookAtTop(C, top)
    return yield* betaPick({ g, p, top })
  })

const subcontract = cardRule('security_subcontract', ({ g, p }: CardContext) => g.gainFrom(p, p.id === 'reboot_security_subcontract' ? 6 : 4), child => child.trash)
const subcontractPick = ask({ card: 'security_subcontract', choose: 'trash-ice' },
  ({ g, p }: CardContext) => g.pick(C, msg('Choose ice'), defenses(g).filter(rezzed), false, p, { purpose: 'trash' }),
  function* (data, t): Flow {
    if (t) return yield* subcontract.resolve(data, data.g.trash(t))
  })

type Target = CardContext & { t: Piece }
const boost = cardRule('corporate_troubleshooter', function* (data: Target & { amount: number; trashed?: true }): Flow {
  const { g, p, t, amount } = data
  if (!data.trashed) return yield* boost.resolve({ ...data, trashed: true }, g.trash(p))
  const m = t.marks
  m.turnStrength = (m.strengthTurn === g.serial ? m.turnStrength : 0) + amount
  m.strengthTurn = g.serial
}, child => child.paying || child.trash)
const boostAmount = ask({ card: 'corporate_troubleshooter', choose: 'pay-for-strength' },
  ({ g, p, t }: Target) => {
    const max = g.money(C, 'ability', p)
    return g.choose(C, msg('spend how many credits?'), suggestAmount(amounts(max, '₡'), iceBoostAmount(g, t, max, 1)), p)
  },
  (data, amount) => boost.resolve({ ...data, amount }, data.g.fund(C, amount, { purpose: 'ability', target: data.p })))
const boostPick = ask({ card: 'corporate_troubleshooter', choose: 'protecting-ice' },
  ({ g, p }: CardContext) => g.pick(C, msg('Choose ice'), iceAt(g, p.server).filter(rezzed), false, p),
  function* (data, t): Flow {
    if (t) return yield* boostAmount({ ...data, t })
  })

const preventExposure = ask({ card: 'zaibatsu_loyalty', choose: 'prevent-exposure' },
  ({ g, p, t }: Target) => g.choose(C, msg('Prevent exposure of {0}?', cardName(t)), [
    { value: 'no', ...labeled(msg('No')) },
    { value: 'trash', ...labeled(msg('Trash this card')) },
    ...g.money(C, 'ability', p) ? [{ value: 'pay', ...labeled(msg('Pay {0}₡', 1)) }] : [],
  ], p),
  function* ({ g, p, t }, i): Flow {
    if (!i) return
    t.marks.preventExpose = 1
    if (i === 1) return yield* g.trash(p)
    return yield* g.fund(C, 1, { purpose: 'ability', target: p })
  })
const loyalty = cardRule('zaibatsu_loyalty', function* (data: Target): Flow {
  if (data.p.rezzed && data.t !== data.p) return yield* preventExposure(data)
}, child => child.rez)
const rezLoyalty = ask({ card: 'zaibatsu_loyalty', choose: 'rez-on-exposure' },
  ({ g, p }: Target) => g.yes(C, msg('Rez {0}', cardName(p)), p, 'optional'),
  function* (data, yes): Flow {
    if (yes) return yield* loyalty.resolve(data, data.g.rez(data.p))
  })

const herringsFee = 5
const core: Record<string, Definition> = {
  haas_bioroid_engineering_the_future: {
    when: { install: (g, _p, t) => t?.owner === C && ['asset', 'agenda', 'ice', 'upgrade']
      .reduce((n, type) => n + (g.flags['install:' + type] || 0), 0) === 1 },
    on: { install: gain(1) },
  },
  accelerated_beta_test: { score: (g, p) => betaStart({ g, p }) },
  adonis_campaign: campaign(12, 3),
  aggressive_secretary: {
    advanceable: true, when: { access: activeTrap }, access: paidTrap('aggressive_secretary', 2),
    ambush: (g, p) => secretary({ g, p }),
  },
  archived_memories: { play: toHQ('archived_memories', 'discard') },
  biotic_labor: opClicks(2),
  shipment_from_mirrormorph: { play: (g, p) => installNext({ g, p, remaining: 3 }) },
  corporate_troubleshooter: {
    ...encounterRez('root', () => true),
    smartStop: ({ game, source, window }) => window === 'encounter-ice' && game.run?.server === source.server,
    abilities: ability({ effect: msg('+{0} strength', 'X'), cost: msg('Trash this card') }, msg('Strength'), 0,
      (g, p) => boostPick({ g, p }), (g, p) => iceAt(g, p.server).some(rezzed) ? undefined : msg('No eligible ice')),
  },
  experiential_data: { ...encounterRez('root', () => true), mod: { strength: (_g, p, t) => protects(p, t) ? (p.id === 'reboot_experiential_data' ? 2 : 1) : 0 } },
  jinteki_personal_evolution: { ai: { scoreDamage: { base: 1 } }, on: { score: damage(1), steal: damage(1) } },
  nisei_mk_ii: {
    ai: { endRunCounter: 'agenda' },
    score: count(1), smartStop: endRunWindow,
    abilities: paid({ effect: msg('End the run') }, msg('End the run'), (g, p) => end(g, p), needRun),
  },
  project_junebug: {
    advanceable: true, when: { access: activeTrap }, access: paidTrap('project_junebug', 1),
    ambush: (g, p) => g.damage(2 * adv(p), 'net', p),
  },
  snare: {
    revealFromRD: true, when: { access: (_g, p) => p.zone !== 'discard' }, access: paidTrap('snare', 4),
    ambush: function* (g, p) {
      // Both effects are imminent together, so No One Home can choose after tracing.
      if (!g.legacyChoices && g.rig.some(t => t.id === 'no_one_home')) g.flags.snareDamage = 3
      return yield* snare.resolve({ g, p }, g.tag(1, false, p))
    }, ai: { accessDamage: { cost: 4, base: 3 } },
  },
  zaibatsu_loyalty: {
    rezBeforeExpose: true,
    on: { beforeExpose: function* (g, p, t) {
      if (!t || t.rezzed || t.marks.preventExpose) return
      if (!p.rezzed) {
        if (canRez(g as Match, p)) return yield* rezLoyalty({ g, p, t })
        return
      }
      return yield* preventExposure({ g, p, t })
    } },
  },
  neural_emp: {
    ai: { directDamage: { base: 1, type: 'net' } },
    remembersRuns: true, playRestriction: g => g.flags.lastRuns ? undefined : msg('The Runner must have run last turn.'),
    play: damage(1),
  },
  precognition: { play: function* (g, p) {
    const top = g.corp.deck.slice(0, p.id === 'reboot_precognition' ? 7 : 5)
    g.lookAtTop(C, top)
    yield* order({ g, top, source: p })
  } },
  akitaro_watanabe: {
    ...encounterRez('root', (_g, t) => !t.rezzed),
    mod: { rezCost: (_g, p, t) => protects(p, t) ? -2 : 0 },
  },
  nbn_making_news: { recurring: 2, creditFor: (_g, _p, purpose) => purpose === 'trace' },
  astroscript_pilot_program: {
    ai: { agendaAction: { advance: 1 } },
    score: count(1), smartStop: advanceRoot, abilities: paid({ effect: msg('Place 1 advancement counter') }, msg('Advance'),
      (g, p) => advance(1, true)(g, p), agendaTarget(g => all(g).some(advanceable), msg('No eligible cards'))),
  },
  breaking_news: breakingNews(2),
  anonymous_tip: { ai: { refill: { draw: 3 } }, play: g => g.draw(C, 3) },
  closed_accounts: { ai: { drainTaggedCredits: true }, playRestriction: needTag, play: function* (g, p) { g.gain(R, -g.runner.credits, p) } },
  psychographics: {
    ai: { placeCounters: { amount: 'payUpToTags' } },
    variableCost: (g, p, mod) => {
      const max = Math.min(tagCount(g), g.money(C, 'play', p) - mod)
      return { max, suggested: advancesToScore(g, max), prompt: msg('Pay for how many advancements?') }
    },
    play: (g, p) => advance(p.marks.x, true)(g, p),
  },
  sea_source: {
    ai: { giveTags: { base: 1, trace: 3 } },
    playRestriction: needLastSuccess, traces: { play: { consequenceMessage: msg('Give {0} tag', 1), success: tag() } },
    play: resolveTrace({ print: 'sea_source' }, 3),
  },
  ghost_branch: {
    advanceable: true, when: { access: activeTrap }, access: paidTrap('ghost_branch', 0),
    ambush: (g, p) => g.tag(adv(p), false, p),
  },
  red_herrings: {
    ai: { serverSteal: { credits: herringsFee } },
    smartRez: threatened, persistent: { mod: ['stealCost'] },
    mod: { stealCost: (_g, p, t) => t && accessOrigin(t) === p.server ? herringsFee : 0 },
  },
  sansan_city_grid: { ai: { localScoreDiscount: 1 }, mod: { advancement: (_g, p, t) => t?.server === p.server ? -1 : 0 } },
  weyland_consortium_building_a_better_world: {
    when: { played: (g, _p, t) => t?.card.type === 'operation' && g.subtype(t, 'transaction') }, on: { played: gain(1) },
  },
  hostile_takeover: { score: (g, p) => hostile.resolve({ g, p }, g.gainFrom(p, 7)) },
  posted_bounty: { score: (g, p) => takeBounty({ g, p }) },
  security_subcontract: subcontractAbility(4),
  aggressive_negotiation: {
    ai: { searchToHand: {} },
    playRestriction: g => g.flags.score ? undefined : msg('Score an agenda this turn first.'),
    play: toHQ('aggressive_negotiation', 'deck'),
  },
  beanstalk_royalties: opMoney(3),
  scorched_earth: { playRestriction: needTag, ai: { tagDamage: { max: 4, type: 'meat' } }, play: damage(4, 'meat') },
  shipment_from_kaguya: { ai: { placeCounters: { amount: 1 } }, play: (g, p) => kaguya({ g, p }) },
  research_station: { location: s => s === 'hq', mod: { handSize: () => 2 } },
  priority_requisition: { score: (g, p) => pickFreeRez({ g, p }) },
  private_security_force: {
    ai: { directDamage: { base: 1, type: 'meat', requiresTag: true, repeatable: true } },
    abilities: ability({ effect: msg('Do 1 meat damage') }, msg('Do 1 meat damage'), 1, damage(1, 'meat'), needTag),
  },
  melange_mining_corp: { ai: { economyAction: { clicks: 3, credits: 7 } }, abilities: ability({ effect: msg('Gain {0}₡', 7), creditGain: true }, msg('Gain {0}₡', 7), 3, gain(7)) },
  pad_campaign: { ...atStart(gain(1)), ai: { deferredIncome: true } },
}

export const overadvance = (step: number): Pick<Definition, 'overadvanceBenefit' | 'score'> => ({
  overadvanceBenefit: true,
  score: (g, p) => count(Math.floor(Math.max(0, (p.marks.advanced || 0) - 3) / step))(g, p),
})
const onServer = (g: Game, p: Piece) => g.run?.server === p.server
const traceTag: TraceRule = { consequenceMessage: msg('Give {0} tag', 1), success: tag() }
const traceOperation = (print: string, base: number, result: TraceRule): Definition => ({
  traces: { play: result }, play: resolveTrace({ print }, base),
})
const traceUpgrade = (print: string, base: number, result: TraceRule): Definition => ({
  traces: { play: result }, when: { success: onServer }, smartRez: threatened,
  on: { success: resolveTrace({ print }, base) },
})
const atlas = ask({ card: 'project_atlas', choose: 'search' },
  ({ g, p }: CardContext) => g.pick(C, msg('Search for a card to reveal'), g.corp.deck, false, p, { verb: 'To HQ' }),
  function* ({ g }, t): Flow {
    searchToHQ(g, t ? [t] : [], true)
  })

const transferAdvancements = 2
const moveCount = ask({ card: 'trick_of_light', choose: 'counters' },
  ({ g, p, from }: Target & { from: Piece }) => g.choose(C,
    msg('Move advancement counters'), amounts(Math.min(transferAdvancements, adv(from))), p),
  function* ({ g, t, from }, n): Flow { if (n) g.moveAdvancement(from, t, n) })
const moveFrom = ask({ card: 'trick_of_light', choose: 'source' },
  ({ g, p, t }: Target) => g.pick(C,
    msg('Move advancement counters from'),
    all(g).filter(q => q !== t && adv(q)), true, p),
  function* (data, from): Flow { if (from) return yield* moveCount({ ...data, from }) })
const moveTo = ask({ card: 'trick_of_light', choose: 'target' },
  ({ g, p }: CardContext) => g.pick(C, msg('Move the advancement to'), all(g).filter(advanceable), false, p),
  function* (data, t): Flow { if (t) return yield* moveFrom({ ...data, t }) })

const trashEligible = (card: string, eligible: (g: Game, p: Piece, target: Piece) => boolean): Effect => {
  const choose = ask({ card, choose: 'trash-target' },
    ({ g, p }: CardContext) => g.pick(C, msg('Trash'), g.rig.filter(t => eligible(g, p, t)), false, p, { purpose: 'trash' }),
    function* ({ g }, t): Flow { if (t) return yield* g.trashMany([t], C) })
  return (g, p) => choose({ g, p })
}

const amazon = ask({ card: 'amazon_industrial_zone', choose: 'rez' },
  ({ g, p, t }: Target) => g.yes(C, { prompt: msg('Rez {0}', cardName(t)),
    yes: msg('Pay {0}₡', Math.max(0, rezFee(g as Match, t) - 3)) }, p, 'optional'),
  function* ({ g, t }, yes): Flow { if (yes) return yield* g.rez(t, 3) })

const freelancer = selectCards('freelancer', ({ g, p }: CardContext) => ({
  side: C, focus: p, prompt: msg('Trash a resource'), verb: 'Trash', purpose: 'trash', count: p.id === 'reboot_freelancer' ? 4 : 2,
  pieces: g.rig.filter(t => printed(t)?.type === 'resource'), optional: true,
}), ({ g }, targets) => g.trashMany(targets, C))

const commercialization = ask({ card: 'commercialization', choose: 'advanced-ice' },
  ({ g, p }: CardContext) => g.pick(C, msg('Choose ice'), defenses(g), false, p),
  function* ({ g, p }, t): Flow { if (t) return yield* g.gainFrom(p, adv(t)) })

const clearance = cardRule('green_level_clearance', ({ g, p }: CardContext) => g.draw(C, p.id === 'reboot_green_level_clearance' ? 2 : 1), child => child.event === 'agendaOpCredit')
const rework = shuffleIntoRD('rework', 'hand', ({ p }) => p.id === 'reboot_rework' ? { count: 3, optional: true } : { count: 1 })
const ronin = cardRule('ronin', ({ g, p }: CardContext) => g.damage(3, 'net', p), child => child.trash)
const oversight = cardRule('oversight_ai', function* ({ g, p, t }: Target): Flow {
  if (t.rezzed) g.host(t, p)
}, child => child.rez)
const oversightPick = ask({ card: 'oversight_ai', choose: 'host' },
  ({ g, p }: CardContext) => g.pick(C, msg('Rez a piece of ice for free'), g.installed(C).filter(t => ice(t) && canRez(g as Match, t, Infinity)), false, p),
  function* ({ g, p }, t): Flow { if (t) return yield* oversight.resolve({ g, p, t }, g.rez(t, Infinity)) })

const midoriJack = ask({ card: 'midori', choose: 'jack-out' },
  ({ g, p }: CardContext) => g.yes(R, msg('Jack out'), p, 'jackOut'),
  function* ({ g }, yes): Flow { if (yes) return yield* g.jackOut() })
const midori = cardRule('midori', midoriJack, child => child.install || child.trash)
const midoriSwap = ask({ card: 'midori', choose: 'replacement' },
  ({ g, p }: Target) => g.pick(C, msg('Choose a replacement from HQ'), g.corp.hand.filter(ice), true, p,
    { hint: msg('The Runner may jack out') }),
  function* ({ g, p, t }, q): Flow {
    if (q) {
      g.run!.flags[p.uid] = 1
      return yield* midori.resolve({ g, p }, g.swapCorpCard(t, q, 'hq'))
    }
  })

type IceOrder = CardContext & { server: string; chosen: Piece[] }
const orderIce = ask({ card: 'sunset', choose: 'ice-position' },
  (data: IceOrder) => {
    const { g, p, server, chosen } = data
    const list = iceAt(g, server)
    return g.pick(C, msg('Which card goes in position {0}?', chosen.length + 1), list.filter(t => !chosen.includes(t)), false, p, {
      purpose: 'order', group: pickGroup(data, 'Apply order'), hint: msg('Order ice from innermost to outermost.'),
      progress: { picked: chosen.map(t => t.uid), limit: list.length },
    })
  },
  function* (data, t): Flow {
    const { g, server, chosen } = data
    if (!t) return
    chosen.push(t)
    const list = iceAt(g, server)
    if (chosen.length < list.length - 1) return yield* orderIce(data)
    chosen.forEach((card, index) => { if (list[index] !== card) swapIce(g, card, list[index], C) })
  })
const sunset = ask({ card: 'sunset', choose: 'server' },
  ({ g, p }: CardContext) => g.choose(C, msg('Choose a server'), g.servers.map(s => ({
    value: s.id, ...labeled(serverName(s.label)), server: s.id,
  })), p),
  function* ({ g, p }, i): Flow {
    const server = g.servers[i]
    if (server.ice.length > 1) return yield* orderIce({ g, p, server: server.id, chosen: [] })
  })

const taggedSuccessMeat = 2
const genesis: Record<string, Definition> = {
  haas_bioroid_stronger_together: { mod: { strength: (g, _p, t) => +(!!t && ice(t) && g.subtype(t, 'bioroid')) } },
  mandatory_upgrades: { mod: { clicks: () => 1 } },
  ash_2x3zb9cy: traceUpgrade('ash_2x3zb9cy', 4, {
    consequenceMessage: msg('Access only {0}', cardAlias('Ash 2X3ZB9CY')),
    success: function* (g, p) {
      g.run!.flags.onlyAccess = 1
      g.run!.flags['only:' + p.uid] = 1
    },
  }),
  braintrust: { ...overadvance(2), mod: { rezCost: (_g, p, t) => t && ice(t) ? -(p.counters.agenda || 0) : 0 } },
  restructured_datapool: {
    traces: { play: traceTag },
    abilities: ability({ effect: msg('Trace {0}', 2), detail: traceTag.consequenceMessage }, msg('Trace {0}', 2), 1,
      resolveTrace({ print: 'restructured_datapool' }, 2)),
  },
  project_atlas: { ai: { searchToHand: { ability: { clicks: 0, credits: 0, counter: 'agenda' } } }, ...overadvance(1), abilities: paid({ effect: msg('Search for a card to reveal') }, msg('Search R&D?'),
    (g, p) => atlas({ g, p }), agendaTarget(g => g.corp.deck.length > 0, msg('No eligible cards'))) },
  encryption_protocol: { mod: { trashCost: (_g, _p, t) => +(t?.zone === 'installed') } },
  jinteki_replicating_perfection: {
    ai: { requiresCentralRun: true },
    runRestriction: (g, _p, server) => ['hq', 'rd', 'archives'].some(id => id === server || g.flags['ran:' + id])
      ? undefined : msg('The first run each turn cannot be made against a remote server.'),
  },
  fetal_ai: {
    revealFromRD: true, when: { access: (_g, p) => p.zone !== 'discard' }, access: damage(2),
    stealFee: () => 2, ai: { stealCost: { credits: 2 }, accessDamage: { cost: 0, base: 2 } },
  },
  trick_of_light: { ai: { transferAdvancements }, play: (g, p) => moveTo({ g, p }) },
  big_brother: { ai: { giveTags: { base: 2, requiresTag: true } }, playRestriction: needTag, play: tag(2) },
  chilo_city_grid: {
    ...encounterRez('root', () => true, threatened),
    when: { successfulTrace: onServer }, on: { successfulTrace: tag() },
  },
  power_grid_overload: {
    playRestriction: needLastSuccess, ...traceOperation('power_grid_overload', 2, {
      consequenceMessage: msg('Trash 1 installed piece of hardware'), margin: true,
      success: trashEligible('power_grid_overload', (g, _p, t) =>
        printed(t)?.type === 'hardware' && (t.card.cost ?? 0) <= g.flags.traceMargin),
    }),
  },
  amazon_industrial_zone: {
    when: { install: (g, p, t) => protects(p, t) && canRez(g as Match, t!, 3) },
    on: { install: (g, p, t) => amazon({ g, p, t: t! }) },
  },
  executive_retreat: {
    score: function* (g, p) {
      g.loadCounters(p, 'agenda', p.id === 'reboot_executive_retreat' ? 2 : 1, 'score')
      for (const t of g.corp.hand.slice()) g.move(t, 'deck')
      g.shuffle(C)
    },
    abilities: paid({ effect: msg('Draw {0} cards', 5) }, msg('Draw {0}', 5), g => g.draw(C, 5), undefined, true),
  },
  freelancer: { playRestriction: needTag, play: (g, p) => freelancer({ g, p }) },
  project_vitruvius: {
    ...overadvance(1), abilities: paid({ effect: msg('Return an Archives card to HQ') }, msg('Add a card to HQ'),
      (g, p) => recoverVitruvius(g, p), agendaTarget(g => g.corp.discard.length > 0, msg('No eligible cards'))),
  },
  edge_of_world: {
    when: { access: (_g, p) => p.zone === 'installed' }, access: paidTrap('edge_of_world', 3),
    ambush: (g, p) => g.damage(iceAt(g, p.server).length, 'core', p),
  },
  sunset: { play: (g, p) => sunset({ g, p }) },
  marked_accounts: { ...atStart(take(1)), abilities: ability({ effect: msg('Place {0}₡', 3) }, msg('Place {0}₡', 3), 1, load(3, 'click')) },
  commercialization: { play: (g, p) => commercialization({ g, p }) },
  private_contracts: { ai: { economyAction: { clicks: 1, credits: 2, fromCounters: true } }, rez: load(14, 'rez'), abilities: takeByClick(2) },
  green_level_clearance: {
    play: (g, p) => clearance.resolve({ g, p }, g.gainFrom(p, 3)), ai: { refill: { credits: 3, draw: 1 } },
  },
  dedicated_server: { recurring: 2, creditFor: (_g, _p, purpose, t) => purpose === 'rez' && !!t && ice(t) },
  net_police: { recurringAmount: link, creditFor: core.nbn_making_news.creditFor },
  weyland_consortium_because_we_built_it: { recurring: 1, creditFor: (_g, _p, purpose, t) => purpose === 'advance' && !!t && ice(t) },
  government_contracts: contracts(4),
  oversight_ai: {
    hostedCondition: true, play: (g, p) => oversightPick({ g, p }),
    when: { fullBreak: (g, p) => !!p.host && g.run?.ice === p.host },
    on: { fullBreak: (g, p) => g.trash(p.host!) },
  },
  eve_campaign: campaign(16, 2),
  rework: { play: function* (g, p) { yield* rework({ g, p }) } },
  hokusai_grid: { smartRez: threatened, when: { success: onServer }, on: { success: damage(1) } },
  bernice_mai: traceUpgrade('bernice_mai', 5, { ...traceTag, failure: (g, p) => g.trash(p) }),
  simone_diego: { recurring: 2, creditFor: (_g, p, purpose, t) => purpose === 'advance' && t?.server === p.server },
  foxfire: traceOperation('foxfire', 7, {
    consequenceMessage: msg('Trash 1 virtual resource or link'),
    success: trashEligible('foxfire', (g, _p, t) => g.subtype(t, 'link') || printed(t)?.type === 'resource' && g.subtype(t, 'virtual')),
  }),
  ruhr_valley: { runClicks: (_g, p, server) => +(server === p.server), smartRez: ({ window }) => window === 'end-window' },
  ronin: {
    ai: { directDamage: { base: 3, type: 'net' } },
    advanceable: true, abilities: ability({ effect: msg('Deal {0} net damage', 3), cost: msg('Trash this card') }, msg('Net damage'),
      1, (g, p) => ronin.resolve({ g, p }, g.trash(p)), (_g, p) => needCounter(p, 'advancement', 4)),
  },
  midori: {
    rezBluff: { beforeApproach: true },
    smartRez: ({ window, game, source }) => precedesIce(window) && onServer(game, source) && !!game.run!.position,
    when: { approachIce: (g, p, t) => !!t && onServer(g, p) && !g.run!.flags[p.uid] },
    on: { approachIce: (g, p, t) => midoriSwap({ g, p, t: t! }) },
  },
  nbn_the_world_is_yours: { mod: { handSize: () => 1 } },
  project_beale: { ai: { overadvancePoints: 2 }, ...overadvance(2), legacyStolenActive: true, mod: { points: (_g, p, t) => t === p ? p.counters.agenda || 0 : 0 } },
  midseason_replacements: {
    ai: { traceMarginTags: 6 },
    playRestriction: needLastSteal, ...traceOperation('midseason_replacements', 6, {
      consequenceMessage: msg('Give {0} tag', opaque('X')), margin: true, success: (g, p) => g.tag(g.flags.traceMargin, false, p),
    }),
  },
  dedicated_response_team: {
    ai: { taggedSuccessMeat },
    smartRez: ({ window }) => window === 'approach-server',
    when: { runEnd: g => !!g.run?.successful && isTagged(g) }, on: { runEnd: damage(taggedSuccessMeat, 'meat') },
  },
  corporate_war: { score: (g, p) => g.gainFrom(p, g.corp.credits >= 7 ? 7 : -g.corp.credits) },
}
const recoverVitruvius = toHQ('project_vitruvius', 'discard')
export const corp: Record<string, Definition> = { ...core, ...genesis, ...creationCorp, ...spinCorp, ...honorCorp, ...lunarCorp, ...orderCorp, ...sansanCorp, ...destinyCorp, ...mumbadCorp, ...flashpointCorp, ...redCorp, ...terminalCorp }

export function breakingNews(tags: number): Definition {
  return {
    ai: { giveTags: { base: tags } },
    score: function* (g, p) { p.marks.scoredTurn = g.serial; return yield* g.tag(tags, false, p) },
    when: { turnEnd: (g, p) => p.marks.scoredTurn === g.serial },
    on: { turnEnd: (g, p) => g.removeTags(tags, p) },
  }
}

export function subcontractAbility(credits: number): Definition {
  return {
    abilities: ability({ effect: msg('Gain {0}₡', credits), cost: msg('Trash {0}', msg('Ice')) }, msg('Gain {0}₡', credits), 1,
      (g, p) => subcontractPick({ g, p }), g => defenses(g).some(rezzed) ? undefined : msg('No eligible ice')),
  }
}

export function contracts(credits: number): Definition {
  const clicks = 2, effect = msg('Gain {0}₡', credits)
  return {
    ai: { economyAction: { credits, clicks, repeat: true } },
    abilities: ability({ effect, creditGain: true }, effect, clicks, gain(credits)),
  }
}
