import { cards } from '../../../catalog.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { splitGroups, termsOffer } from '../../actionTerms.ts'
import { scoreRestriction } from '../../agenda.ts'
import { nameCard } from '../../cardPool.ts'
import { ask, cardRule, offer } from '../../effects.ts'
import { optionalQuestion } from '../../publicQuestion.ts'
import { abilityCost } from '../shared/abilityRules.ts'
import * as L from '../../logMessages.ts'
import type { Match } from '../../match.ts'
import { cardName, joinMessages, labeled, msg, named } from '../../messages.ts'
import { accessOrigin, printed } from '../../pieces.ts'
import { isTagged } from '../../requirements.ts'
import { actionChange, C, R } from '../shared/events.ts'
import { count, gain, paid, agendaTarget } from '../shared/extras.ts'
import { selectCards } from '../shared/selection.ts'

const retrieve = msg('Add 1 card from Archives to HQ')
const adverts = (g: Game) => g.corp.discard.filter(t => g.subtype(t, 'transaction') || g.subtype(t, 'advertisement'))
const recover = ask({ card: 'reboot_nostalgiologists', choose: 'recover' },
  ({ g, p }: CardContext) => g.pick(C, retrieve, adverts(g), false, p),
  function* ({ g, p }, t) {
    if (!t) return
    g.revealCards(C, [t], { by: p })
    g.move(t, 'hand')
  })

const gallop = ask({ card: 'reboot_gish_gallop', choose: 'score' },
  ({ g, p }: CardContext) => g.yes(C, msg('Score {0}?', cardName(p)), p),
  function* ({ g, p }, yes) {
    if (yes && p.zone === 'installed' && !scoreRestriction(g as Match, p)) return yield* g.agenda(p, C)
  })

const lockSteal = cardRule('reboot_plausible_deniability', function* ({ g, p }: CardContext) {
  g.flags['lockSteal:' + p.id] = 1
}, child => child.paying)
const denyCost = abilityCost(2)
const deny = optionalQuestion({ card: 'reboot_plausible_deniability', choose: 'prevent-steal' }, {
  ready: d => !d.g.corp.identity.marks.deniability && denyCost.ready(d),
  offer: ({ g, p }) => g.yes(C, {
    prompt: cardName(p), yesTerms: { cost: denyCost.cost, effect: msg('Can’t steal') },
  }, p),
  resolve: function* (d, yes) {
    if (!yes) return
    d.g.corp.identity.marks.deniability = 1
    return yield* lockSteal.resolve(d, denyCost.pay(d))
  },
})

const reroute = ask({ card: 'reboot_power_grid_reroute', choose: 'type' },
  ({ g, p }: CardContext) => g.choose(C, msg('Trash'), [
    { value: 'hardware', ...labeled(msg('Hardware')) },
    { value: 'virtual', ...labeled(msg('Virtual resources only')) },
  ], p),
  function* ({ g }, i) {
    const targets = g.installed(R).filter(t => i
      ? printed(t)?.type === 'resource' && g.subtype(t, 'virtual')
      : printed(t)?.type === 'hardware')
    return yield* g.trashMany(targets, C)
  })

const pulseID = 'reboot_psychomagnetic_pulse'
type Pulse = CardContext & { remaining: number }
const trashProgram = msg('Trash 1 installed program')
const programs = (g: Game) => g.installed(R).filter(t => printed(t)?.type === 'program')
function pulseEffects(g: Game) {
  return [programs(g).length ? trashProgram : msg('Nothing to trash'),
    msg('1 core damage'), msg('2 net damage'), msg('−2[click] next turn')]
}
// Keep the seven original rule values. The saved mask for the Runner's
// question is whichever half the Corp called A.
const partitions = [1, 3, 5, 7, 9, 11, 13]
const pulseTrash = ask({ card: pulseID, choose: 'program' },
  ({ g, p }: Pulse) => g.pick(R, trashProgram, programs(g), false, p),
  function* (d, t): Flow {
    if (t) return yield* pulseNext.resolve(d, d.g.trashMany([t], R))
    return yield* resolvePulse(d)
  })
function* resolvePulse({ g, p, remaining }: Pulse): Flow {
  if (remaining & 1) return yield* pulseTrash({ g, p, remaining: remaining ^ 1 })
  if (remaining & 2) return yield* pulseNext.resolve({ g, p, remaining: remaining ^ 2 }, g.damage(1, 'core', p))
  if (remaining & 4) return yield* pulseNext.resolve({ g, p, remaining: remaining ^ 4 }, g.damage(2, 'net', p))
  if (remaining & 8) actionChange(g, p, -2)
}
const pulseNext = cardRule(pulseID, resolvePulse, child => child.trash || child.damage)
const pulseGroup = ask({ card: pulseID, choose: 'group' },
  ({ g, p, remaining }: Pulse) => {
    const splitEffects = pulseEffects(g)
    const groups = splitGroups(splitEffects, remaining)
    return g.choose(R, msg('Choose which group applies to you.'), [remaining, remaining ^ 15].map((mask, i) =>
      ({ value: String(mask), ...labeled(groups[i]) })), p, undefined, { splitEffects, splitGroupA: remaining })
  },
  function* ({ g, p, remaining }, i) {
    return yield* resolvePulse({ g, p, remaining: i ? remaining ^ 15 : remaining })
  })
const partition = ask({ card: pulseID, choose: 'partition' },
  ({ g, p }: CardContext) => {
    const splitEffects = pulseEffects(g)
    const menu = g.choose(C, msg('Split the effects. The Runner chooses A or B.'), partitions.map(mask => {
      const [effect, detail] = splitGroups(splitEffects, mask)
      return { value: String(mask), ...termsOffer({ effect, detail }) }
    }), p, undefined, { splitEffects })
    return offer(menu.open, (i, decision) =>
      partitions[menu.take(i, decision)] ^ (decision.reverseGroups ? 15 : 0))
  },
  function* (d, remaining) { return yield* pulseGroup({ ...d, remaining }) })

const transfer = ask({ card: 'reboot_adaptive_netbranes', choose: 'destination' },
  ({ g, p, from }: CardContext & { from: Piece }) =>
    g.pick(C, msg('Move the advancement to'), g.installed(C).filter(t => t !== from), false, p),
  function* ({ g, from }, to) { if (to) g.moveAdvancement(from, to, 1) })
const advanced = (g: Game) => g.installed(C).filter(t => t.counters.advancement > 0)
const netbranes = ask({ card: 'reboot_adaptive_netbranes', choose: 'source' },
  ({ g, p }: CardContext) => g.pick(C, msg('Move 1 advancement from a card?'), advanced(g), true, p),
  function* (d, from) { if (from) return yield* transfer({ ...d, from }) })

const camb = cardRule('reboot_project_camb', function* ({ g, p }: CardContext) {
  if (p.zone !== 'installed') return
  g.placeAdvancement(p, 1, p)
  if (p.counters.advancement >= 3) g.removeBadPublicity(1)
}, child => child.event === 'agendaOpCredit')

const tolls = [msg('spend 1 click'), msg('Lose {0}₡', 3)]
const oskoreia = ask({ card: 'reboot_project_oskoreia', choose: 'server' },
  ({ g, p }: CardContext) => g.choose(C, msg('Choose a server'),
    g.servers.map(s => ({ value: s.id, ...labeled(L.server(s)) })), p, 'targetServer'),
  function* ({ g, p }, i) {
    for (const key of Object.keys(p.marks)) if (key.startsWith('server:')) delete p.marks[key]
    p.marks['server:' + g.servers[i].id] = 1
    g.log(L.source(p, L.server(g.servers[i])))
  })
const toll = ask({ card: 'reboot_project_oskoreia', choose: 'toll' },
  ({ g, p }: CardContext) => g.choose(R, cardName(p), [
    { value: 'click', ...labeled(tolls[0]) },
    { value: 'lose', ...labeled(tolls[1]) },
  ], p),
  function* ({ g, p }, i) {
    if (i) g.gain(R, -3, p)
    else g.spendClicks(R, 1, p)
  })

const horoscope = ask({ card: 'reboot_oddly_specific_horoscope', choose: 'runner-card' },
  ({ g, p }: CardContext) => offer(() => nameCard(g, p, 'runner', { historical: true }), (i, d) => d.options[i].id!),
  function* ({ g, p }, id) {
    for (const key of Object.keys(p.marks)) if (key.startsWith('named:')) delete p.marks[key]
    p.marks['named:' + id] = 1
    g.log(L.corp(L.text('Corp names {card}', { card: L.card(cards[id]) })))
  })
const namedTax = (_g: Game, p: Piece, t?: Piece) => t?.owner === R && p.marks['named:' + t.id] ? 3 : 0

type Uncanny = CardContext & { rest: Piece[] }
const uncannyID = 'reboot_uncanny_compulsion'
const top = ask({ card: uncannyID, choose: 'top' },
  ({ g, p, rest }: Uncanny) => g.pick(C, msg('Top of R&D'), rest, false, p),
  function* ({ g, rest }, t) {
    if (!t) return
    g.move(t, 'deck')
    for (const other of rest) if (other !== t) {
      g.move(other, 'deck')
      g.corp.deck.push(g.corp.deck.shift()!)
    }
  })
const recycle = selectCards(uncannyID, ({ p, rest }: Uncanny) => ({
  side: C, prompt: msg('Shuffle {0} from Archives into R&D', Math.min(2, rest.length)), focus: p,
  pieces: rest, count: 2, verb: 'Shuffle', purpose: 'recycle',
}), function* ({ g, p, rest }, cards) {
  for (const t of cards) g.move(t, 'deck')
  g.shuffle(C)
  if (rest.length > cards.length) return yield* top({ g, p, rest: rest.filter(t => !cards.includes(t)) })
}, 'recycle')
const uncanny = selectCards(uncannyID, ({ g, p }: CardContext) => ({
  side: C, prompt: msg('Archives'), focus: p, pieces: g.corp.discard, count: 4, verb: 'Flip',
}), function* (d, rest) {
  for (const t of rest) d.g.turnFace(t, false)
  return yield* recycle({ ...d, rest })
})

const trashGrip = msg('Trash a card from the grip')
const mindmap = ask({ card: 'reboot_mindmap_optimization', choose: 'grip-cost' },
  ({ g, p }: CardContext) => g.pick(R, trashGrip, g.runner.hand, false, p, { purpose: 'trash' }),
  function* ({ g }, t) { if (t) return yield* g.trashCosts([t]) })

const sharedDraw = joinMessages([named('Corp draws {n} card', { n: 1 }), named('Runner draws {n} card', { n: 1 })])
const waste = ask({ card: 'reboot_zero_waste_agrefineries', choose: 'draw' },
  ({ g, p }: CardContext) => g.yes(C, { prompt: cardName(p), yesTerms: { effect: sharedDraw } }, p),
  function* ({ g }, yes) { if (yes) return yield* g.drawTogether() })

export const rebootCorpAgendas: Record<string, Definition> = {
  reboot_nostalgiologists: {
    ai: { recoverSubtype: ['transaction', 'advertisement'] },
    score: count(2),
    abilities: paid({ effect: retrieve }, retrieve, (g, p) => recover({ g, p }),
      agendaTarget(g => !!adverts(g).length, msg('No eligible card'))),
  },
  reboot_chronal_retrofitting: {
    ai: { scoreIncome: { rezzedSubtype: 'bioroid', credits: 1 } },
    scoreEffect: C,
    tracksRunClickLoss: true,
    score: (g, p) => g.gainFrom(p, g.installed(C).filter(t => t.rezzed && g.subtype(t, 'bioroid')).length),
    when: { turnStart: g => g.active === C && !!g.flags.lastRunClickLost },
    on: { turnStart: function* (g, p) { g.changeClicks(C, 1, p) } },
  },
  reboot_smear_campaign: {
    ai: { scoreDrainGrip: { badPub: 1 } },
    score: function* (g, p) {
      g.gain(R, -g.runner.hand.length, p)
      return yield* g.badPublicity(1)
    },
  },
  reboot_gish_gallop: {
    ai: { scoreAtTurnStart: true },
    inactiveTriggers: { installed: ['turnStart'] },
    when: { turnStart: (g, p) => g.active === C && p.zone === 'installed' && !scoreRestriction(g as Match, p) },
    on: { turnStart: (g, p) => gallop({ g, p }) },
  },
  reboot_plausible_deniability: {
    ai: { denyCentralSteal: denyCost.amount },
    revealFromRD: true,
    when: { access: (g, p) => !g.corp.identity.marks.deniability &&
      ['hq', 'rd', 'archives'].includes(accessOrigin(p) ?? '') },
    access: deny,
  },
  reboot_power_grid_reroute: {
    ai: { trashCategory: [{ type: 'hardware' }, { type: 'resource', subtype: 'virtual' }] },
    score: (g, p) => reroute({ g, p }),
  },
  reboot_psychomagnetic_pulse: {
    ai: { splitPenalty: [{ program: true }, { core: 1 }, { net: 2 }, { clicks: 2 }] },
    score: (g, p) => partition({ g, p }),
  },
  reboot_adaptive_netbranes: {
    ai: { moveAdvance: 'all' },
    scoreEffect: C,
    requirement: (g, p) => -Number(advanced(g).some(t => t !== p && t.counters.advancement >= 4)),
    when: { runStart: g => !!advanced(g).length && g.installed(C).length >= 2 },
    on: { runStart: (g, p) => netbranes({ g, p }) },
  },
  reboot_project_camb: {
    ai: { advanceAtPoints: 5 },
    faceup: true,
    advanceRestriction: g => g.corp.points >= 5 ? undefined :
      msg('Requires {0}. You have {1} available.', L.points(5), L.points(g.corp.points)),
    when: { turnEnd: (g, p) => g.active === C && p.zone === 'installed' },
    on: { turnEnd: (g, p) => camb.resolve({ g, p }, g.gainFrom(p, 1)) },
  },
  reboot_project_oskoreia: {
    ai: { serverTax: { lose: 3, orClick: 1 } },
    scoreEffect: C,
    choice: (g, p) => {
      const site = g.servers.find(s => p.marks['server:' + s.id])
      if (site) return { server: site.id, effect: joinMessages(tolls, ' / ') }
    },
    when: { runStart: (g, p) => !!p.marks['server:' + g.run?.server] },
    on: {
      score: (g, p) => oskoreia({ g, p }),
      runStart: function* (g, p) {
        if (g.runner.clicks > 0) return yield* toll({ g, p })
        g.gain(R, -3, p)
      },
    },
  },
  reboot_oddly_specific_horoscope: {
    ai: { namePlayTax: true },
    scoreEffect: C,
    score: (g, p) => horoscope({ g, p }),
    choice: (_g, p) => {
      const id = Object.keys(p.marks).find(k => k.startsWith('named:'))?.slice(6)
      if (id) return { value: cardName(cards[id]), effect: msg('Pay {0}₡', 3) }
    },
    mod: { openGrip: () => 1, additionalInstallCost: namedTax, additionalPlayCost: namedTax },
  },
  reboot_uncanny_compulsion: { ai: { recycleAndStack: true }, score: (g, p) => uncanny({ g, p }) },
  reboot_mindmap_optimization: {
    ai: { stealCost: { grip: 1 } },
    requirement: g => -Number(g.runner.hand.length <= 2 && g.runner.core > 0),
    canSteal: (g, p) => g.runner.hand.length >= 1 + g.mod('stealGrip', p) + g.mod('stealNet', p),
    stealLabel: trashGrip,
    beforeSteal: (g, p) => mindmap({ g, p }),
  },
  reboot_communalink_rollout: {
    ai: { scoreHandSize: { runner: 1, corpTagged: 3 } },
    scoreEffect: C, mod: { opposingHandSize: () => 1, handSize: g => isTagged(g) ? 3 : 0 },
  },
  reboot_zero_waste_agrefineries: {
    ai: { optionalStartDraw: true },
    scoreEffect: C,
    when: { turnStart: g => g.active === C, draw: (g, _p, t) => t?.owner === R && g.flags['draw:runner'] === 1 },
    on: { turnStart: (g, p) => waste({ g, p }), draw: gain(1) },
  },
}
