import { cards } from '../../../catalog.ts'
import { nameCard } from '../../cardPool.ts'
import * as L from '../../logMessages.ts'
import { abilityMode, historicalModes, type CardContext, type Definition, type Flow, type Game, type Piece } from '../../api.ts'
import { ask, cardRule, offer, type Offer } from '../../effects.ts'
import type { Match } from '../../match.ts'
import { cardName, labeled, msg, opaque } from '../../messages.ts'
import { accessOrigin, printed } from '../../pieces.ts'
import { playQuote, playReason } from '../../playPlan.ts'
import { waiveInstallCost } from '../../installPlan.ts'
import { purge } from '../../purge.ts'
import { needPayment } from '../../requirements.ts'
import { ability, adv, atStart, cashOut, install } from '../shared/assets.ts'
import { passAllRez, threatened } from '../shared/corpTiming.ts'
import { addCounters } from '../shared/counters.ts'
import { amounts, C, central, hwProg, psi, R, resolveTrace } from '../shared/events.ts'
import { advance } from '../shared/extras.ts'
import { opMoney, tagUnless } from '../shared/gateway.ts'
import { selectCards, shuffleIntoRD } from '../shared/selection.ts'

type Target = CardContext & { t: Piece }
const celebrity = selectCards('celebrity_gift', ({ g, p }: CardContext) => ({
  side: C, focus: p, prompt: msg('Reveal'), verb: 'Reveal', count: 5, optional: true, pieces: g.corp.hand,
}), function* ({ g, p }, cards): Flow {
  g.revealCards(C, cards)
  return yield* g.gainFrom(p, 2 * cards.length)
})
const jackson = shuffleIntoRD('jackson_howard', 'discard', () => ({ count: 3, optional: true }))
const badPub = (g: Game) => g.badPublicity(1)
const privacy = selectCards('invasion_of_privacy', ({ g, p }: CardContext) => ({
  side: C, focus: p, prompt: msg('Trash a card from the grip'), verb: 'Trash', count: g.flags.traceMargin,
  optional: true, purpose: 'trash', pieces: g.runner.hand.filter(t => ['event', 'resource'].includes(t.card.type)),
}), ({ g }, cards) => g.trashMany(cards, C))
const hellion = ask({ card: 'hellion_alpha_test', choose: 'resource' },
  ({ g, p }: CardContext) => g.pick(C, msg('Move'), g.rig.filter(t => printed(t)?.type === 'resource'), false, p),
  function* ({ g }, t): Flow { if (t) return yield* g.uninstall(t, 'deck') })
const shipment = ask({ card: 'shipment_from_sansan', choose: 'amount' },
  ({ g, p }: CardContext) => g.choose(C, msg('Place advancement counters'), amounts(2), p),
  function* ({ g, p }, n): Flow { if (n) return yield* advance(n, true)(g, p) })

const mills = cardRule('elizabeth_mills', function* ({ g, p, acting }: CardContext & { acting?: true }): Flow {
  if (acting) return yield* g.badPublicity(1)
  return yield* millsTarget({ g, p })
}, child => child.trash)
const millsTarget = ask({ card: 'elizabeth_mills', choose: 'location' },
  ({ g, p }: CardContext) => g.pick(C, msg('Trash a resource'), g.rig.filter(t =>
    printed(t)?.type === 'resource' && g.subtype(t, 'location')), false, p, { purpose: 'trash' }),
  function* ({ g, p }, t): Flow {
    if (t) return yield* mills.resolve({ g, p, acting: true }, g.trashMany([t], C))
    return yield* g.badPublicity(1)
  })
const isabel = ask({ card: 'isabel_mcguire', choose: 'return' },
  ({ g, p }: CardContext) => g.pick(C, msg('Return a card to HQ'), g.installed(C), false, p, { verb: 'To HQ' }),
  function* ({ g }, t): Flow { if (t) return yield* g.uninstall(t, 'hand') })

type Look = CardContext & { top: Piece[] }
const diagnostics = cardRule('accelerated_diagnostics', function* ({ g, p, top, uids }: Look & { uids?: string[] }): Flow {
  if (g.flags.terminal) return
  // A shuffle makes every card a new object. Older suspended plays have no
  // saved UIDs; they still respect the original three deck positions.
  const eligible = g.corp.deck.slice(0, p.id === 'reboot_accelerated_diagnostics' ? 2 : 3)
  const remaining = top.filter((t, i) => eligible.includes(t) && (!uids || uids[i] === t.uid))
  if (remaining.length) return yield* chooseOperation({ g, p, top: remaining })
}, { owns: child => child.mechanic === 'play' || child.choosing('variable-cost') })
const chooseOperation = ask({ card: 'accelerated_diagnostics', choose: 'operation' },
  ({ g, p, top }: Look) => g.pick(C, msg('Play'), top.filter(t =>
    t.card.type === 'operation' && !playReason(g, t, playQuote(g, t, 0), true)), true, p, { fromTop: top, verb: 'Play' }),
  function* ({ g, p, top }, t): Flow {
    if (!t) return yield* g.trashMany(top, C)
    const remaining = top.filter(q => q !== t)
    return yield* diagnostics.resolve({ g, p, top: remaining, uids: remaining.map(q => q.uid) },
      (g as Match).operation(t, undefined, false, true))
  })

const shutdownTarget = ask({ card: 'power_shutdown', choose: 'installed-card' },
  ({ g, p, cost }: CardContext & { cost: number }) => g.pick(R, msg('Trash'), g.rig.filter(t =>
    hwProg(t) && (t.card.cost ?? 0) <= cost), false, p, { purpose: 'trash' }),
  function* ({ g }, t): Flow { if (t) return yield* g.trashMany([t], R) })
const shutdown = cardRule('power_shutdown', shutdownTarget, child => child.trash)
const shutdownAmount = ask({ card: 'power_shutdown', choose: 'trash-count' },
  ({ g, p }: CardContext) => {
    // The Runner chooses the target. Mill only enough to reach the cheapest
    // visible target. hwProg excludes facedown cards before reading any cost.
    const min = Math.min(...g.rig.filter(hwProg).map(t => t.card.cost ?? 0))
    const preferred = min <= g.corp.deck.length ? min : 0
    return g.choose(C, msg('How many cards?'), amounts(g.corp.deck.length).map(o => ({
      ...o, amountOffer: { value: o.mode, preferred: o.mode === preferred, preview: msg('Trash {0} from R&D', o.mode) },
    })), p)
  },
  ({ g, p }, cost) => shutdown.resolve({ g, p, cost }, g.trashMany(g.corp.deck.slice(0, cost), C)))

const rexCredits = (p: Piece) => p.id === 'reboot_rex_campaign' ? 7 : 5
const rexPayout = ask({ card: 'rex_campaign', choose: 'payout' },
  ({ g, p }: CardContext) => g.choose(C, msg('Choose one effect'), [
    { value: 'credits', ...labeled(msg('Gain {0}₡', rexCredits(p))) },
    { value: 'badPub', ...labeled(msg('Remove {0} bad publicity', 1)) },
  ], p),
  function* ({ g, p }, i): Flow { if (i) g.removeBadPublicity(1); else g.gain(C, rexCredits(p), p) })
const rex = cardRule('rex_campaign', rexPayout, child => child.trash)
const panic = cardRule('panic_button', ({ g }: CardContext) => g.draw(C, 1), child => child.paying)
const blue = cardRule('blue_level_clearance', ({ g }: CardContext) => g.draw(C, 2), child => child.event === 'agendaOpCredit')

const removePub = (card: string) => ask({ card, choose: 'remove-publicity' },
  ({ g, p }: CardContext) => g.choose(C, msg('Remove up to {0} bad publicity', 2), amounts(Math.min(2, g.corp.badPub)), p),
  function* ({ g }, n): Flow { g.removeBadPublicity(n) })
const witness = removePub('witness_tampering')
const removeFace = removePub('restoring_face')
const restore = cardRule('restoring_face', removeFace, child => child.trash)
const restorePick = ask({ card: 'restoring_face', choose: 'installed' },
  ({ g, p }: CardContext) => g.pick(C, msg('Trash'), g.installed(C).filter(t =>
    t.card.subtypes.some(s => ['sysop', 'executive', 'clone'].includes(s))), false, p, { purpose: 'trash' }),
  function* (data, t): Flow {
    if (!t) return
    data.g.revealCards(C, [t])
    return yield* restore.resolve(data, data.g.trashMany([t], C))
  })

const sakaiRead = ask({ card: 'toshiyuki_sakai', choose: 'access' },
  ({ g }: Target) => g.yes(R, msg('Access 1 additional card this breach?')),
  function* ({ g, t }, yes): Flow { if (yes) return yield* g.access(t) })
const sakai = cardRule('toshiyuki_sakai', function* (data: Target): Flow {
  if (data.t.zone === 'installed' && !data.g.run?.flags['breaching:' + data.t.server]) return yield* sakaiRead(data)
}, child => child.install || child.trash)
const sakaiPick = ask({ card: 'toshiyuki_sakai', choose: 'replacement' },
  ({ g, p }: CardContext) => g.pick(C, msg('Choose a replacement from HQ'), g.corp.hand.filter(t =>
    ['asset', 'agenda'].includes(t.card.type)), true, p),
  function* ({ g, p }, t): Flow {
    if (t) {
      t.counters.advancement = adv(p)
      return yield* sakai.resolve({ g, p, t }, g.swapCorpCard(p, t, 'hq'))
    }
  })
const retrieve = ask({ card: 'subliminal_messaging', choose: 'recover' },
  ({ g, p }: CardContext) => g.yes(C, msg('Add {0} to HQ?', cardName(p)), p, 'optional'),
  function* ({ g, p }, yes): Flow {
    if (yes) { g.revealCards(C, [p]); g.move(p, 'hand') }
  })
const refund = cardRule('subliminal_messaging', function* ({ g, p }: CardContext): Flow {
  g.changeClicks(C, 1, p)
}, child => child.event === 'agendaOpCredit')
const reclaim = selectCards('reclamation_order', ({ g, p, t }: Target) => ({
  side: C, focus: p, prompt: msg('Add a card to HQ'), count: Infinity, verb: 'To HQ', optional: true,
  pieces: g.corp.discard.filter(q => q.id === t.id),
}), function* ({ g }, cards): Flow {
  g.revealCards(C, cards)
  for (const q of cards) g.move(q, 'hand')
})
const name = ask({ card: 'reclamation_order', choose: 'name' },
  ({ g, p }: CardContext): Offer<Piece | string | undefined> => {
    if (g.cardPoolVersion < 6)
      return g.pick(C, msg('Add a card to HQ'), g.corp.discard.filter(t => t.id !== p.id), true, p)
    return offer(() => nameCard(g, p, 'archives', { historical: true, exclude: p.id }), (i, decision) => decision.options[i].id!)
  },
  function* ({ g, p }, chosen): Flow {
    if (typeof chosen === 'string') g.log(L.corp(L.text('Corp names {card}', { card: L.card(cards[chosen]) })))
    const t = typeof chosen === 'string' ? g.corp.discard.find(q => q.id === chosen) : chosen
    if (t) return yield* reclaim({ g, p, t })
  })

const boxClicks = 1
export const spinCorp: Record<string, Definition> = {
  celebrity_gift: { play: (g, p) => celebrity({ g, p }) },
  jackson_howard: {
    smartStop: threatened, smartRez: threatened,
    abilities: historicalModes(
      ability({ effect: msg('Draw {0} cards', 2) }, msg('Draw {0}', 2), 1, g => g.draw(C, 2)),
      abilityMode('shuffle', ability({ effect: msg('Shuffle up to {0} from Archives into R&D', 3), cost: msg('Remove from game') },
        msg('Shuffle'), 0, function* (g, p) { g.removeFromGame(p); yield* jackson({ g, p }) })),
    ),
  },
  invasion_of_privacy: {
    play: resolveTrace({ print: 'invasion_of_privacy' }, 2),
    traces: { play: { consequenceMessage: msg('Trash a card from the grip'), margin: true,
      success: function* (g, p) { g.revealCards(R, g.runner.hand); return yield* privacy({ g, p }) }, failure: badPub } },
  },
  cyberdex_trial: { play: purge },
  hellion_alpha_test: {
    remembersRunnerTurn: true, playRestriction: g => g.flags.lastResources ? undefined : msg('The Runner must have installed a resource last turn.'),
    play: resolveTrace({ print: 'hellion_alpha_test' }, 2),
    traces: { play: { consequenceMessage: msg('Return a resource to the top of the stack'), success: (g, p) => hellion({ g, p }), failure: badPub } },
  },
  shipment_from_sansan: { ai: { placeCounters: { amount: 2 } }, play: (g, p) => shipment({ g, p }) },
  elizabeth_mills: {
    rez: function* (g) { g.removeBadPublicity(1) },
    abilities: ability({ effect: msg('Trash a resource'), cost: msg('Trash this card') }, msg('Trash'), 1, (g, p) => mills.resolve({ g, p }, g.trash(p))),
  },
  off_the_grid: {
    location: s => !central.includes(s), runRestriction: (_g, p, server) => p.server === server ? msg('Run on HQ successfully first.') : undefined,
    when: { success: g => g.run?.server === 'hq' }, on: { success: (g, p) => g.trash(p) },
  },
  restructure: opMoney(15),
  isabel_mcguire: { abilities: ability({ effect: msg('Return a card to HQ') }, msg('To HQ'), 1, (g, p) => isabel({ g, p })) },
  accelerated_diagnostics: { play: function* (g, p) {
    const top = g.corp.deck.slice(0, p.id === 'reboot_accelerated_diagnostics' ? 2 : 3)
    g.lookAtTop(C, top, { publicCount: true })
    return yield* chooseOperation({ g, p, top })
  } },
  sundew: {
    onFirstRunnerSpend: (g, p, duringAction) => {
      g.gain(C, 2, p)
      if (duringAction) g.flags['spent:' + p.uid] = (g.flags.actions || 0) + 1
    },
    when: { runStart: (g, p) => g.run?.server === p.server && g.flags['spent:' + p.uid] === (g.flags.actions || 0) + 1 },
    on: { runStart: function* (g, p) { delete g.flags['spent:' + p.uid]; return yield* g.fund(C, Math.min(g.money(C), 2)) } },
  },
  city_surveillance: { when: { turnStart: g => g.active === R }, on: { turnStart: tagUnless(1) } },
  power_shutdown: {
    remembersRuns: true, playRestriction: g => g.flags.lastRuns ? undefined : msg('The Runner must have run last turn.'),
    play: (g, p) => shutdownAmount({ g, p }),
  },
  interns: { play: (g, p) => install(g, p, waiveInstallCost(g), true, false) },
  rex_campaign: { rez: function* (g, p) { g.loadCounters(p, 'power', 3, 'rez') },
    ...atStart(function* (g, p) { if (!addCounters(g, p, 'power', -1)) return yield* rex.resolve({ g, p }, g.trash(p)) }),
  },
  panic_button: {
    location: s => s === 'hq', smartStop: threatened, smartRez: threatened,
    abilities: ability({ effect: msg('Draw 1 card'), cost: msg('Pay {0}₡', 1) }, msg('Draw 1 card'), 0,
      (g, p) => panic.resolve({ g, p }, g.fund(C, 1, { purpose: 'ability', target: p })),
      (g, p) => g.run?.server === p.server ? needPayment(g, C, 1, 'ability', p) : msg('Only during a run on this server.')),
  },
  shock: { revealFromRD: true, access: (g, p) => g.damage(1, 'net', p) },
  sweeps_week: { play: (g, p) => g.gainFrom(p, g.runner.hand.length) },
  punitive_counterstrike: {
    remembersRunnerTurn: true, play: resolveTrace({ print: 'punitive_counterstrike' }, 5),
    traces: { play: { consequenceMessage: msg('{0} damage', opaque('X')), success: (g, p) => g.damage(g.flags.lastStolenPoints || 0, 'meat', p) } },
  },
  blue_level_clearance: { play: (g, p) => blue.resolve({ g, p }, g.gainFrom(p, p.id === 'reboot_blue_level_clearance' ? 6 : 5)) },
  strongbox: { ai: { serverSteal: { clicks: boxClicks } }, smartRez: threatened, persistent: { mod: ['stealClicks'] },
    mod: { stealClicks: (_g, p, t) => t && accessOrigin(t) === p.server ? boxClicks : 0 } },
  toshiyuki_sakai: { advanceable: true, when: { access: (_g, p) => p.zone === 'installed' }, access: (g, p) => sakaiPick({ g, p }) },
  restoring_face: { play: (g, p) => restorePick({ g, p }) },
  grndl_power_unleashed: { on: { setup: function* (g, p) { g.gain(C, 5, p); return yield* g.badPublicity(1, 'initial') } } },
  grndl_refinery: { advanceable: true, abilities: cashOut(1, p => adv(p) * 4) },
  subliminal_messaging: {
    remembersRuns: true, discardTriggers: ['turnStart'],
    when: { turnStart: (g, p) => g.active === C && p.zone === 'discard' && !g.flags.lastRuns },
    on: { turnStart: (g, p) => retrieve({ g, p }) },
    play: function* (g, p) {
      if (g.flags.subliminal) return yield* g.gainFrom(p, 1)
      g.flags.subliminal = 1
      return yield* refund.resolve({ g, p }, g.gainFrom(p, 1))
    },
  },
  reclamation_order: { play: (g, p) => name({ g, p }) },
  broadcast_square: {
    traces: { play: { consequenceMessage: msg('Prevent'), success: function* (g) { g.flags.preventBadPub = 1 } } },
    on: { beforeBadPub: function* (g, p) {
      if (!g.flags.preventBadPub) return yield* resolveTrace({ print: 'broadcast_square' }, 3)(g, p)
    } },
  },
  corporate_shuffle: { play: function* (g, p) {
    for (const t of g.corp.hand.slice()) g.move(t, 'deck')
    g.shuffle(C)
    return yield* g.draw(C, p.id === 'reboot_corporate_shuffle' ? 6 : 5)
  } },
  caprice_nisei: {
    ...passAllRez, ai: { psi: 'endRun' },
    when: { passAllIce: (g, p) => g.run?.server === p.server },
    on: { passAllIce: psi('caprice_nisei') },
    psi: { match: msg('Run continues'), differ: msg('End the run'), resolve: function* ({ g }, different) {
      if (different) g.endRun()
    } },
  },
  witness_tampering: { play: (g, p) => witness({ g, p }) },
}
