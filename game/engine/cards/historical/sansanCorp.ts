import { duringRun, type CardContext, type Definition, type Flow, type Game, type Piece } from '../../api.ts'
import { ask, cardRule, publishRez } from '../../effects.ts'
import { finishInstall } from '../../install.ts'
import { waiveInstallCost } from '../../installPlan.ts'
import type { Match } from '../../match.ts'
import { cardName, labeled, msg, serverName } from '../../messages.ts'
import { accessOrigin, canAdvance, printed } from '../../pieces.ts'
import { rezReason } from '../../rez.ts'
import { runCosts } from '../../run.ts'
import { ability, adv, atStart, C, install, R } from '../shared/assets.ts'
import { publicQuote } from '../shared/abilityDisplay.ts'
import { encounterRez, threatened } from '../shared/corpTiming.ts'
import { addCounters } from '../shared/counters.ts'
import { central, psi } from '../shared/events.ts'
import { derez, iceAt } from '../shared/extras.ts'
import { selectCards } from '../shared/selection.ts'
import { fireCopied } from './iceSanSan.ts'

type Target = CardContext & { t: Piece }
type Amount = CardContext & { n: number }
const trash = msg('Trash this card')
const root = (p: Piece, t?: Piece) => !!t && !t.host && t.card.type !== 'ice' && p.server === t.server
const attacked = (g: Game, p: Piece) => duringRun(g) && g.run?.server === p.server
const localRun = (g: Game, p: Piece) => attacked(g, p) ? undefined : msg('Only during a run on this server.')
const startup = ask({ card: 'tech_startup', choose: 'asset' },
  ({ g, p }: CardContext) => g.pick(C, msg('Choose a card to install'), g.corp.deck.filter(t => t.card.type === 'asset' && g.canInstall(t)), true, p),
  function* ({ g }, t): Flow {
    if (t) { g.revealCards(C, [t]); g.move(t, 'other') }
    g.shuffle(C)
    if (t) return yield* g.installRevealed(t)
  })
const startupTrash = cardRule('tech_startup', (data: CardContext) => startup(data), { owns: child => child.trash })
const startupYes = ask({ card: 'tech_startup', choose: 'search' },
  ({ g, p }: CardContext) => g.yes(C, msg('Trash {0}', cardName(p)), p, 'optional'),
  function* (data, yes): Flow { if (yes) return yield* startupTrash.resolve(data, data.g.trashAsCost(data.p)) })
const trip = selectCards('recruiting_trip', ({ g, p }: CardContext) => ({
  side: C, prompt: msg('Search for a card to reveal'), verb: 'Reveal', optional: true, distinctTitles: true,
  count: p.marks.x, pieces: g.corp.deck.filter(q => g.subtype(q, 'sysop')), focus: p,
}), function* ({ g }, cards): Flow {
  if (cards.length) g.revealCards(C, cards)
  for (const t of cards) g.move(t, 'hand')
  g.shuffle(C)
})
export const forfeiture = (card: string): Definition => {
  const forfeit = ask({ card, choose: 'forfeit-agenda' },
    ({ g, p }: CardContext) => g.pick(C, msg('Forfeit an agenda'), g.corp.scored, false, p, { purpose: 'forfeit' }),
    function* (_data, chosen): Flow<{kind: 'forfeit'; card: Piece}> { return publishRez({ kind: 'forfeit', card: chosen! }) })
  return {
    rezRestriction: (g, _p, d) => d === Infinity || g.corp.scored.length ? undefined : msg('Forfeit an agenda'),
    additionalRezCost: (g, p) => forfeit({ g, p }),
  }
}
const town = ask({ card: 'corporate_town', choose: 'trash-resource' },
  ({ g, p }: CardContext) => g.pick(C, msg('Trash a resource'), g.rig.filter(t => printed(t)?.type === 'resource'), true, p, { purpose: 'trash' }),
  function* ({ g }, t): Flow { if (t) return yield* g.trashAsCost(t) })
const knight = cardRule('ryon_knight', ({ g, p }: CardContext) => g.damage(1, 'core', p), { owns: child => child.trash })
const trial = cardRule('test_ground', function* (data: Amount): Flow {
  if (data.n) return yield* trialChoice(data)
}, { owns: child => child.trash || child.event === 'derez' })
const trialChoice = ask({ card: 'test_ground', choose: 'derez' },
  ({ g, p }: Amount) => g.pick(C, msg('Derez a card'), g.installed(C).filter(t => t.rezzed), false, p),
  function* ({ g, p, n }, t): Flow {
    if (!t) return
    if (n === 1) return yield* derez(g, t, p)
    return yield* trial.resolve({ g, p, n: n - 1 }, derez(g, t, p))
  })
const alleleArchives = selectCards('allele_repression', ({ g, p, cards }: CardContext & { cards: Piece[] }) => ({
  side: C, focus: p, verb: 'Swap', prompt: msg('Archives'), count: cards.length, pieces: g.corp.discard,
}), function* ({ g, cards }, incoming): Flow {
  for (const t of cards) g.move(t, 'discard', C, 'privateSwap')
  for (const t of incoming) g.move(t, 'hand', C, 'privateSwap')
}, 'archives')
const alleleHand = selectCards('allele_repression', ({ g, p, n }: Amount) => ({
  side: C, focus: p, verb: 'Swap', prompt: msg('HQ'), count: Math.min(n, g.corp.discard.length), pieces: g.corp.hand,
}), ({ g, p }, cards) => alleleArchives({ g, p, cards }), 'hq')
const allele = cardRule('allele_repression', (data: Amount) => alleleHand(data), { owns: child => child.trash })
const battyIce = ask({ card: 'marcus_batty', choose: 'ice' },
  ({ g, p }: CardContext) => g.pick(C, msg('Choose ice'), iceAt(g, g.run?.server).filter(q => q.rezzed && g.subs(q).length), false, p),
  function* ({ g }, t): Flow { if (t) return yield* fireCopied({ g, p: t }) })
const battyPsi = psi('marcus_batty')
const batty = cardRule('marcus_batty', ({ g, p }: CardContext) => battyPsi(g, p), { owns: child => child.trash })
const expose = cardRule('expose', function* ({ g, n }: Amount): Flow { g.removeBadPublicity(n) }, { owns: child => child.trash })
const connection = ask({ card: 'contract_killer', choose: 'connection' },
  ({ g, p }: CardContext) => g.pick(C, msg('Trash a connection'), g.rig.filter(t => printed(t) && g.subtype(t, 'connection')), false, p),
  function* ({ g }, t): Flow { if (t) return yield* g.trashMany([t], C) })
const hit = ask({ card: 'contract_killer', choose: 'mode' },
  ({ g, p }: CardContext) => g.choose(C, msg('Choose one effect'), [
    { value: 'damage', ...labeled(msg('{0} meat damage', 2)) }, { value: 'trash', ...labeled(msg('Trash a connection')) },
  ], p),
  (data, i) => i ? connection(data) : data.g.damage(2, 'meat', data.p))
const killer = cardRule('contract_killer', (data: CardContext) => hit(data), { owns: child => child.trash })
const declineOffer = (g: Game, p: Piece) => g.addToScore(p, C, 1)
const offeredRun = (g: Game, p: Piece, server: string) => g.makeRun(server, p, { flags: { noJackOut: 1 } })
const offer = ask({ card: 'an_offer_you_cant_refuse', choose: 'accept' },
  ({ g, p, server }: CardContext & { server: string }) => g.yes(R, msg('Run {0}', serverName(g.servers.find(site => site.id === server)!.label)), p, 'optional'),
  function* ({ g, p, server }, accept): Flow {
    if (accept) return yield* offeredRun(g, p, server)
    declineOffer(g, p)
  })
const offered = ask({ card: 'an_offer_you_cant_refuse', choose: 'server' },
  ({ g, p }: CardContext) => g.choose(C, msg('Choose a server'), central.map(id => ({
    value: id, server: id, ...labeled(serverName(g.servers.find(site => site.id === id)!.label)),
  })), p),
  ({ g, p }, i) => {
    const server = central[i], cost = runCosts(g, server)
    // A toll already asks the Runner whether to run, showing the full
    // price and its sources. Declining that payment also refuses the offer.
    if (cost.fee || cost.clicks || cost.agenda) return offeredRun(g, p, server)
    return offer({ g, p, server })
  })
const early = cardRule('early_premiere', function* ({ g, p, t }: Target): Flow { g.placeAdvancement(t, 1, p) }, { owns: child => child.paying })
const premiere = ask({ card: 'early_premiere', choose: 'target' },
  ({ g, p }: CardContext) => g.pick(C, msg('Pay {0} credits to {1}?', 1, msg('Place 1 advancement counter')), g.servers.flatMap(s => s.root).filter(canAdvance), true, p),
  function* ({ g, p }, t): Flow { if (t) return yield* early.resolve({ g, p, t }, g.fund(C, 1)) })
const cast = cardRule('casting_call', function* ({ g, p, t }: Target): Flow {
  delete t.marks.installFaceup
  if (t.zone === 'installed') g.host(t, p)
}, { owns: child => child.installing })
const casting = ask({ card: 'casting_call', choose: 'agenda' },
  ({ g, p }: CardContext) => g.pick(C, msg('Choose an agenda'), g.corp.hand.filter(t => t.card.type === 'agenda' && g.canInstall(t)), false, p),
  function* ({ g, p }, t): Flow {
    if (!t) return
    t.marks.installFaceup = 1
    return yield* cast.resolve({ g, p, t }, g.install(t))
  })
const channels = ask({ card: 'back_channels', choose: 'remote' },
  ({ g, p }: CardContext) => g.pick(C, msg('Trash'), g.servers.filter(s => !central.includes(s.id)).flatMap(s => s.root), false, p, { purpose: 'trash' }),
  function* ({ g, p }, t): Flow { if (t) { g.gain(C, 3 * adv(t), p); return yield* g.trashMany([t], C) } })
const plaza = cardRule('worlds_plaza', function* ({ g, p, t }: Target): Flow {
  if (t.host === p) return yield* g.rez(t, 2)
}, { owns: child => child.placed || child.event === 'install' })
const assets = (g: Game) => g.corp.hand.filter(q =>
  q.card.type === 'asset' && g.canInstall(q) && (g.legacyChoices || !rezReason(g as Match, q, 2)))
const plazaTarget = ask({ card: 'worlds_plaza', choose: 'asset' },
  ({ g, p }: CardContext) => g.pick(C, msg('Install and rez'), assets(g), false, p),
  function* ({ g, p }, t): Flow {
    if (!t) return
    g.host(p, t, false)
    t.zone = 'installed'
    g.flags.installedHQ = 1
    return yield* plaza.resolve({ g, p, t }, finishInstall(g as Match, t))
  })

export const sansanCorp: Record<string, Definition> = {
  brain_taping_warehouse: { mod: { rezCost: (g, _p, t) => t?.card.type === 'ice' && g.subtype(t, 'bioroid') ? -g.runner.clicks : 0 } },
  valley_grid: { ...encounterRez('root', () => true), when: { fullBreak: (g, p) => g.run?.ice?.server === p.server },
    on: { fullBreak: function* (g) { g.flags.handSizePenalty = (g.flags.handSizePenalty || 0) + 1 } } },
  predictive_algorithm: { mod: { stealCost: () => 2 } },
  capital_investors: { ai: { economyAction: { clicks: 1, credits: 2 } }, abilities: ability({ effect: msg('Gain {0}₡', 2) }, msg('Gain {0}₡', 2), 1, (g, p) => g.gainFrom(p, 2)) },
  tech_startup: atStart((g, p) => startupYes({ g, p })),
  recruiting_trip: {
    variableCost: (g, p, adjustment, waiveAdditional) => {
      const max = g.money(C, 'play', p) - adjustment
      // Budget for one Sysop, or more at the same price. The Corp has
      // not searched R&D yet, so only use the number of cards remaining.
      const minimum = waiveAdditional ? 0 : g.mod('additionalPlayCost', p)
      const suggested = Math.min(max, g.corp.deck.length, Math.max(1, minimum - adjustment))
      return { max, suggested, prompt: msg('spend how many credits?') }
    },
    play: (g, p) => trip({ g, p }),
  },
  blacklist: { ai: { locksHeap: true }, mod: { lockHeap: () => 1 } },
  student_loans: { mod: { additionalPlayCost: (g, _p, t) => t?.card.type === 'event' && g.runner.discard.some(q => t.id === q.id && q !== t) ? 2 : 0 } },
  breaker_bay_grid: { mod: { rezCost: (_g, p, t) => root(p, t) ? -5 : 0 } },
  cybernetics_division_humanity_upgraded: { mod: { handSize: () => -1, opposingHandSize: () => -1 } },
  oaktown_grid: { smartRez: threatened, mod: { trashCost: (_g, p, t) => root(p, t) ? 3 : 0 } },
  ryon_knight: { smartRez: threatened, abilities: ability({ cost: trash, effect: msg('{0} core damage', 1) }, msg('Trash'), 0,
    (g, p) => knight.resolve({ g, p }, g.trashAsCost(p)), (g, p) => localRun(g, p) ?? (g.runner.clicks ? msg('{0} clicks left', g.runner.clicks) : undefined)) },
  corporate_town: { ...forfeiture('corporate_town'), ...atStart((g, p) => town({ g, p })) },
  test_ground: { advanceable: true, abilities: ability({ cost: trash, effect: msg('Derez a card') }, msg('Derez'), 0,
    (g, p) => trial.resolve({ g, p, n: adv(p) }, g.trashAsCost(p))) },
  defective_brainchips: { mod: { firstCoreBonus: () => 1 } },
  allele_repression: { advanceable: true, abilities: ability({ cost: trash, effect: msg('Swap') }, msg('Swap'), 0,
    (g, p) => allele.resolve({ g, p, n: adv(p) }, g.trashAsCost(p))) },
  marcus_batty: { ...encounterRez('root', () => true, threatened),
    abilities: ability({ cost: trash, effect: msg('Psi game') }, msg('Trash'), 0, (g, p) => batty.resolve({ g, p }, g.trashAsCost(p)), localRun),
    psi: { match: msg('No effect'), differ: msg('Choose a subroutine to resolve now'),
      resolve: function* (data, different) { if (different) return yield* battyIce(data) } } },
  expose: { advanceable: true, abilities: ability(publicQuote((_g, p) => ({ cost: trash, effect: msg('Remove {0} bad publicity', adv(p)) })),
    msg('Trash'), 0, (g, p) => expose.resolve({ g, p, n: adv(p) }, g.trashAsCost(p))) },
  contract_killer: { advanceable: true, abilities: ability({ cost: trash, effect: msg('Choose one effect') }, msg('Trash'), 1,
    (g, p) => killer.resolve({ g, p }, g.trashAsCost(p)), (_g, p) => adv(p) < 2 ? msg('Requires 2 advancement counters.') : undefined) },
  underway_grid: { ...encounterRez('root', () => true), mod: { noBypass: (_g, p, t) => +(p.server === t?.server), noExpose: (_g, p, t) => +(p.server === t?.server) } },
  ronald_five: { when: { trash: (_g, _p, t) => t?.owner === C && !!t.marks.runnerTrash },
    on: { trash: function* (g, p) { g.changeClicks(R, -1, p) } } },
  an_offer_you_cant_refuse: { refusedRun: declineOffer, play: (g, p) => offered({ g, p }) },
  haarpsichord_studios_entertainment_unleashed: { mod: { noSteal: g => +(g.flags.steal > 0) } },
  early_premiere: atStart(function* (g, p) { if (g.money(C)) return yield* premiere({ g, p }) }),
  casting_call: { hostedCondition: true, play: (g, p) => casting({ g, p }),
    when: { access: (_g, p, t) => !!t && t === p.host }, on: { access: (g, p) => g.tag(2, false, p) } },
  old_hollywood_grid: { persistent: { mod: ['noSteal'] }, smartRez: threatened, mod: {
    noSteal: (g, p, t) => +(!!t && accessOrigin(t) === p.server && !g.runner.scored.some(q => q.id === t.id)) } },
  back_channels: { play: (g, p) => channels({ g, p }) },
  cybernetics_court: { mod: { handSize: () => 4 } },
  team_sponsorship: { on: { score: (g, p) => install(g, p, (g.cardPoolVersion ?? 4) >= 6 ? waiveInstallCost(g) : 999, true) } },
  chronos_protocol_selective_mind_mapping: { mod: { chooseFirstNet: () => 1 } },
  genetics_pavilion: { ai: { runnerDrawCap: 2 }, mod: { limitTwoDraws: () => 1 } },
  franchise_city: { mod: { revealAccess: (_g, _p, t) => +(t?.card.type === 'agenda') },
    when: { access: (_g, _p, t) => t?.card.type === 'agenda' }, on: { access: function* (g, p) { g.addToScore(p, C, 1) } } },
  product_placement: { revealFromRD: true, access: function* (g, p) { if (p.zone !== 'discard') g.gain(C, 2, p) } },
  worlds_plaza: { hosts: { installed: true, side: C, accepts: t => t.type === 'asset', limit: 3 },
    abilities: ability({ effect: msg('Install and rez') }, msg('Install'), 1, (g, p) => plazaTarget({ g, p }),
      (g, p) => g.hosted(p).length < 3 && assets(g).length ? undefined : msg('No eligible card')) },
  public_support: { rez: function* (g, p) { g.loadCounters(p, 'power', 3, 'rez') },
    ...atStart(function* (g, p) {
      addCounters(g, p, 'power', -1)
      if (!p.counters.power) g.addToScore(p, C, 1)
    }) },
  expo_grid: atStart(function* (g, p) {
    if (g.servers.find(s => s.id === p.server)?.root.some(q => q.rezzed && q.card.type === 'asset')) g.gain(C, 1, p)
  }),
}
