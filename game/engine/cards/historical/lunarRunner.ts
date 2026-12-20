import { stackSearch } from '../shared/stackSearch.ts'
import { isTagged } from '../../requirements.ts'
import { needVirus, useVirus } from '../shared/viruses.ts'
import { duringRun, type CardContext, type Definition, type Effect, type Flow, type Game, type Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { gainCredits } from '../../actionTerms.ts'
import { activated, needCounter, needEncounter, needUnused } from '../../activated.ts'
import { cardName, labeled, msg, serverName, type Message } from '../../messages.ts'
import { counter } from '../../logMessages.ts'
import { canRez, rezCost } from '../../rez.ts'
import { type Match } from '../../match.ts'
import { addCounters } from '../shared/counters.ts'
import { runnerRezAmount } from '../shared/amountSuggestions.ts'
import { defineInstall, needFirstAction, R, C } from '../shared/events.ts'
import { click, gain, ice, ownerTurn, source } from '../shared/gateway.ts'
import { paid, place, turn } from '../shared/rig.ts'
import { replaceBreach, runAt, runOn } from '../shared/runs.ts'
import { trash as discard } from '../shared/resources.ts'
import { abilityDisplay, publicQuote } from '../shared/abilityDisplay.ts'
import { placeOnDeck } from '../shared/deck.ts'

type Threat = CardContext & { server: string }
const trash = msg('Trash this card')
const auRevoirIncome = 1
const wall = (_g: Game, _p: Piece, t?: Piece) => t?.card.type === 'ice'
const first: Definition = { ai: { firstAction: true }, playRestriction: needFirstAction }
const cyber = cardRule('cyber_threat', function* ({ g, p, server, t }: Threat & { t: Piece }): Flow {
  if (!t.rezzed) return yield* g.makeRun(server, p)
}, child => child.rez)
const cyberRez = ask({ card: 'cyber_threat', choose: 'rez-ice' },
  ({ g, p, server }: Threat) => g.pick(C, msg('Rez'), ice(g).filter(t => t.server === server && canRez(g as Match, t)), true, p),
  function* (data, t): Flow {
    if (t) return yield* cyber.resolve({ ...data, t }, data.g.rez(t))
    return yield* data.g.makeRun(data.server, data.p)
  })
const threat = ask({ card: 'cyber_threat', choose: 'server' },
  ({ g, p }: CardContext) => g.choose(R, msg('Choose a server'), g.servers.map(s => ({ value: s.id, ...labeled(serverName(s.label)) })), p),
  function* ({ g, p }, i) { return yield* cyberRez({ g, p, server: g.servers[i].id }) })
const engineer = ask({ card: 'social_engineering', choose: 'ice' },
  ({ g, p }: CardContext) => g.pick(R, msg('Choose ice'), ice(g).filter(t => !t.rezzed), false, p),
  function* ({ p }, t) { if (t) { p.marks.untilEndOfTurn = 1; p.marks[t.uid] = 1 } })

function shard(id: string, server: string, effect: Message, ability: Effect): Definition {
  const free = ask({ card: id, choose: 'install-shard' },
    ({ g, p }: CardContext) => g.yes(R, msg('Install {0} for free?', cardName(p)), p),
    function* ({ g, p }, yes) {
      if (!yes) return
      g.revealCards(R, [p])
      replaceBreach(g, p)
      return yield* g.install(p, undefined, Infinity)
    })
  const resolve = ({ g, p }: CardContext) => ability(g, p)
  const paidShard = id === 'eden_shard' ? cardRule('eden_shard', resolve, child => child.trash)
    : id === 'hades_shard' ? cardRule('hades_shard', resolve, child => child.trash)
    : cardRule('utopia_shard', resolve, child => child.trash)
  return {
    replacesFromGrip: true,
    when: { replaceBreach: (g, p) => p.zone === 'hand' && g.run!.server === server && g.canInstall(p, Infinity) },
    on: { replaceBreach: function* (g, p) { if (p.zone === 'hand' && !g.run!.flags.noBreach) return yield* free({ g, p }) } },
    abilities: paid({ effect, cost: trash }, (g, p) => paidShard.resolve({ g, p }, g.trashAsCost(p))),
  }
}

function breakOne(type: 'power' | 'barrier') {
  const display = abilityDisplay({ effect: msg('Break 1'), cost: type === 'power' ? counter(1, 'power') : msg('{0}₡', 0) }, 0)
  return activated({ ...display.action, kind: 'break', need: (g, p) => {
    const ice = g.run?.ice
    const need = type === 'power' ? needCounter(p, 'power') : needUnused(g, p)
    if (need || !ice || needEncounter(g)) return need ?? msg('Only while encountering ice.')
    if (!(type === 'power' ? g.strength(ice) >= 5 : g.subtype(ice, 'barrier')) ||
        !g.breakLimit(ice, p) || !g.run!.subs.some(s => !s.broken && !s.fired))
      return msg('Cannot break with this ability')
  } }, (g, p) => [{ kind: 'ability', ...display.offer(g, p), exec: function* () {
    if (type === 'power') g.spendBreakCounter(p, 'power')
    else p.marks.used = g.serial
    return yield* g.breakSubs(p, 1)
  } }])
}

const duggar = abilityDisplay(msg('Draw {0} cards', 10), 4)
const supply = ask({ card: 'the_supplier', choose: 'host-card' },
  ({ g, p }: CardContext) => g.pick(R, msg('Choose a card to host'),
    g.runner.hand.filter(t => t.card.type === 'hardware' || t.card.type === 'resource'), false, p),
  function* ({ g, p }, t) { if (t) g.host(p, t, true) })
const supplier = defineInstall('the_supplier', R, ({ g, p }: CardContext) => ({ source: p, cards: g.hosted(p), discount: 2 }))
const tagged: Definition = {
  staticTrigger: 'tag',
  install: function* (g, p) { if (isTagged(g)) return yield* g.trash(p) },
  when: { tag: g => isTagged(g) }, on: { tag: (g, p) => g.trash(p) },
}
const inject = cardRule('inject', function* ({ g, p, cards, count }: CardContext & { cards: Piece[]; count: number }) {
  g.gain(R, count, p)
  for (const t of cards) if (t.zone === 'other') g.move(t, 'hand')
}, child => child.trash)
const hardware = (q: Piece) => q.card.type === 'hardware'
const trade = ask({ card: 'trade_in', choose: 'trash-hardware' },
  ({ g, p }: CardContext) => g.pick(R, msg('Trash 1 hardware'), g.rig.filter(t => t.faceup && hardware(t)), false, p, { purpose: 'trash' }),
  function* ({ g, p }, t) {
    if (!t) return
    p.marks.trade = Math.floor((t.card.cost ?? 0) / 2)
    return yield* g.trashAsCost(t)
  })
const exchange = stackSearch('trade_in', ask({ card: 'trade_in', choose: 'search' },
  ({ g, p }: CardContext) => g.pick(R, msg('Search your stack for a {0}', msg('Hardware')),
    g.runner.deck.filter(hardware), true, p, { declineLabel: 'Shuffle only', emptyHint: msg('Hardware') }),
  function* ({ g, p }, t) {
    if (t) { g.revealCards(R, [t], { by: p }); g.move(t, 'hand') }
    g.shuffle(R)
  }))
const bottom = ask({ card: 'angel_arena', choose: 'bottom' },
  ({ g, p }: CardContext) => g.yes(R, msg('Move one to the bottom of your stack?'), p),
  function* ({ g }, yes) { if (yes && g.runner.deck.length) placeOnDeck(g, g.runner.deck[0], 'bottom') })
function* angelReveal({ g, p }: CardContext) {
  if (!g.runner.deck.length) return
  g.revealCards(R, [g.runner.deck[0]], { by: p })
  return yield* bottom({ g, p })
}
const angel = cardRule('angel_arena', angelReveal, child => child.trash)
const leela = ask({ card: 'leela_patel_trained_pragmatist', choose: 'return-to-hq' },
  ({ g, p }: CardContext) => g.pick(p.id === 'reboot_leela_patel_trained_pragmatist' ? C : R, msg('Return a card to HQ'), g.installed(C).filter(t => !t.rezzed), false, p),
  function* ({ g }, t) { if (t) return yield* g.uninstall(t, 'hand') })
const bounce: Effect = (g, p) => leela({ g, p })
const incubate = ask({ card: 'incubator', choose: 'virus' },
  ({ g, p }: CardContext & { count: number }) => g.pick(R, msg('Choose a virus'),
    g.rig.filter(t => t !== p && t.faceup && t.card.type === 'program' && g.subtype(t, 'virus')), false, p),
  function* ({ g, p, count }, t) { if (t) addCounters(g, t, 'virus', count, p) })
const incubator = cardRule('incubator', incubate, child => child.trash)
const siphonTag = cardRule('code_siphon', ({ g }: CardContext) => g.tag(1), child => child.install)
const discount = (g: Game, p: Piece) => (p.id === 'reboot_code_siphon' ? 5 : 3) * g.servers.find(s => s.id === 'rd')!.ice.length
const siphonPick = stackSearch('code_siphon', ask({ card: 'code_siphon', choose: 'program' },
  ({ g, p }: CardContext) => g.pick(R, msg('Choose a card to install'),
    g.runner.deck.filter(t => t.card.type === 'program' && g.canInstall(t, discount(g, p))), true, p,
    { installDiscount: discount(g, p), emptyHint: msg('No eligible program'), declineLabel: 'Shuffle only' }),
  function* ({ g, p }, t): Flow {
    if (t) g.move(t, 'other')
    g.shuffle(R)
    if (t) return yield* siphonTag.resolve({ g, p }, g.install(t, undefined, discount(g, p)))
    return yield* g.tag(1)
  }))
const siphon = ask({ card: 'code_siphon', choose: 'replace-breach' },
  ({ g, p }: CardContext) => g.yes(R, { prompt: msg('Install a program from the stack?'),
    yesTerms: { effect: msg('Install a program from the stack'), detail: msg('Take 1 tag') } }, p),
  function* ({ g, p }, yes) { if (yes) { replaceBreach(g, p); return yield* siphonPick({ g, p }) } })
const hotel = cardRule('earthrise_hotel', ({ g }: CardContext) => g.draw(R, 2), child => child.trash)

export const lunarRunner: Record<string, Definition> = {
  cyber_threat: { ...first, play: (g, p) => threat({ g, p }), mod: { noRezIce: (g, p) => +source(g, p) } },
  lamprey: { when: { success: g => g.run!.server === 'hq' },
    on: { success: function* (g, p) { g.gain(C, -1, p) }, purge: discard } },
  paper_tripping: { ...first, play: (g, p) => g.removeTags(g.runner.tags, p) },
  power_tap: { on: { beforeTrace: gain(1) } },
  nasir_meidan_cyber_explorer: {
    when: { rez: (g, _p, t) => !!t && g.run?.ice === t && g.run.phase === 'approach-ice',
      encounter: (g, p, t) => !!t && !!g.run?.boosts[p.uid + t.uid] },
    on: { rez: function* (g, p, t) { g.run!.boosts[p.uid + t!.uid] = 1 },
      encounter: function* (g, p, t) { g.gain(R, -g.runner.credits, p); g.gain(R, rezCost(g as Match, t!), p) } },
  },
  social_engineering: { ...first, play: (g, p) => engineer({ g, p }),
    when: { rez: (_g, p, t) => !!t && !!p.marks[t.uid] },
    on: { rez: function* (g, p, t) { g.gain(R, t!.card.cost || 0, p) } } },
  leprechaun: { freeHostedMemory: true, hosts: { side: R, installed: true, limit: 2, accepts: t => t.type === 'program' },
    programHost: (g, p, t) => t.card.type === 'program' && g.hosted(p).length < 2 },
  eden_shard: shard('eden_shard', 'rd', msg('Corp draws {0} cards', 2), g => g.draw(C, 2)),
  hades_shard: shard('hades_shard', 'archives', msg('Breach Archives'), g => g.breach('archives', 'off-run', true)),
  utopia_shard: shard('utopia_shard', 'hq', msg('Trash from HQ'), function* (g) {
    const hand = [...g.corp.hand], cards: Piece[] = []
    while (hand.length && cards.length < 2) cards.push(...hand.splice(g.random(hand.length), 1))
    return yield* g.trashMany(cards, C)
  }),
  d4v1d: { install: place(3), abilities: breakOne('power') },
  scrubbed: { when: { encounter: g => g.flags.encounters === 1 }, on: { encounter: function* (g, _p, t) {
    const r = g.run!, key = 'strength:' + t!.uid
    r.flags[key] = (r.flags[key] || 0) - 2
  } } },
  three_steps_ahead: { runnerPayoff: { credits: true }, ...first, play: function* (_g, p) { p.marks.untilEndOfTurn = 1 },
    on: { turnEnd: function* (g, p) { g.gain(R, 2 * (g.flags.success || 0), p) } } },
  unscheduled_maintenance: { mod: { noIceInstall: g => +(g.flags['install:ice'] > 0) } },
  cache: { runnerPayoff: { credits: true }, install: place(3, 'virus'), abilities: paid({ ...gainCredits(1), cost: counter(1, 'virus') },
    (g, p) => useVirus(g, p, 1), (g, p) => needVirus(g, p)), spentVirus: gain(1) },
  net_celebrity: { recurring: 1, play: function* (g, p) { g.store(p, 1) }, creditFor: g => duringRun(g) },
  llds_energy_regulator: { protectHardwareFor: 3 },
  ghost_runner: { install: function* (g, p) { g.store(p, 3, 'install') }, creditFor: g => duringRun(g), empty: discard },
  quetzal_free_spirit: { abilities: breakOne('barrier') },
  duggars: { runnerPayoff: { draw: true }, abilities: activated(duggar.action, (g, p) => [{ kind: 'ability', ...duggar.offer(g, p), exec: function* () {
    g.spendClicks(R, 4, p)
    return yield* g.draw(R, 10)
  } }]) },
  box_e: { mod: { mu: () => 2, handSize: () => 2 } },
  the_supplier: {
    hosts: { side: R, installed: false, accepts: t => t.type === 'resource' || t.type === 'hardware' },
    abilities: click(msg('Choose a card to host'), undefined, (g, p) => supply({ g, p })),
    ...turn((g, p) => supplier({ g, p })),
  },
  order_of_sol: { poolEmptyReward: 1,
    when: { turnStart: g => !g.runner.credits && !g.flags.poolEmpty },
    on: { turnStart: function* (g, p) { g.flags.poolEmpty = 1; g.gain(R, 1, p) } } },
  rachel_beckman: { ...tagged, mod: { clicks: () => 1 } },
  inject: { runnerPayoff: { credits: true }, play: function* (g, p) {
    const top = g.runner.deck.slice(0, 4)
    g.revealCards(R, top, { by: p })
    const programs = top.filter(t => t.card.type === 'program')
    const cards = top.filter(t => t.card.type !== 'program')
    for (const t of cards) g.move(t, 'other')
    return yield* inject.resolve({ g, p, cards, count: programs.length }, g.trashMany(programs, R))
  } },
  origami: { mod: { handSize: (g, p) => g.rig.filter(t => t.faceup && t.id === p.id).length } },
  fester: { on: { purge: function* (g, p) { if (g.corp.credits >= 2) g.gain(C, -2, p) } } },
  autoscripter: { tracksGripPrograms: true,
    when: { install: (g, _p, t) => g.active === R && t?.marks.gripProgram === 1, runEnd: g => !g.run!.successful },
    on: { install: function* (g, p) { g.changeClicks(R, 1, p) }, runEnd: discard } },
  trade_in: {
    payExtraRestriction: g => g.rig.some(t => t.faceup && hardware(t)) ? undefined : msg('Trash 1 hardware'),
    payExtra: (g, p) => trade({ g, p }), play: function* (g, p) {
      g.gain(R, p.marks.trade || 0, p)
      return yield* exchange({ g, p })
    },
  },
  astrolabe: {
    runnerPayoff: { draw: true },
    mod: { mu: () => 1 }, tracksNewRemote: true, when: { install: (_g, _p, t) => !!t?.marks.createdRemote },
    on: { install: g => g.draw(R, 1) },
  },
  angel_arena: {
    variableInstall: { heading: msg('Power counters'), zero: msg('Trash this card') },
    cost: (_g, p) => p.marks.x || 0,
    install: function* (g, p) {
      if (!p.marks.x) return yield* g.trash(p)
      g.loadCounters(p, 'power', p.marks.x, 'install')
    }, abilities: paid({ effect: msg('Top of stack'), cost: counter(1, 'power') }, function* (g, p) {
      if (!addCounters(g, p, 'power', -1, p)) return yield* angel.resolve({ g, p }, g.trash(p))
      return yield* angelReveal({ g, p })
    }, (_g, p) => needCounter(p, 'power')) },
  ekomind: { mod: { mu: g => g.runner.hand.length - 4 } },
  leela_patel_trained_pragmatist: { on: { score: bounce, steal: bounce } },
  zona_sul_shipping: { runnerPayoff: { credits: true }, ...tagged, when: { ...tagged.when, turnStart: ownerTurn },
    on: { ...tagged.on, turnStart: function* (g, p) { g.store(p, 1) } },
    abilities: click(publicQuote((_g, p) => ({ effect: msg('Take {0}₡', p.counters.credit || 0), creditGain: true })), undefined,
      function* (g, p) { g.withdraw(p, p.counters.credit || 0) }) },
  cybsoft_macrodrive: { recurring: 1, creditFor: (_g, _p, purpose, t) => purpose === 'install' && t?.card.type === 'program' },
  incubator: { ...turn(place(1, 'virus')), abilities: click({ effect: msg('Move virus counters'), cost: trash }, undefined,
    (g, p) => incubator.resolve({ g, p, count: p.counters.virus || 0 }, g.trashAsCost(p))) },
  ixodidae: { corpLossReward: 1, on: { purge: discard } },
  code_siphon: { play: runAt('rd'), when: { replaceBreach: (g, p) => source(g, p) && g.run!.server === 'rd' },
    on: { replaceBreach: (g, p) => siphon({ g, p }) } },
  collective_consciousness: { runnerPayoff: { draw: true }, when: { rez: wall }, on: { rez: g => g.draw(R, 1) } },
  bribery: {
    // The server and ice are unknown. An additional cost above the Corp's
    // public credit pool would force them to find another source of credits.
    variableCost: (g, p, mod, waiveAdditional) =>
      runnerRezAmount(g, p, mod, waiveAdditional, ice(g).some(t => !t.rezzed) ? g.corp.credits + 1 : 0, 1),
    play: runOn('bribery'), when: { approachIce: (g, p, t) => source(g, p) && !t!.rezzed && !g.run!.flags.bribe },
    on: { approachIce: function* (g, p, t) { g.run!.flags.bribe = 1; g.run!.flags['bribe:' + t!.uid] = p.marks.x } },
    mod: { additionalRezCredits: (g, p, t) => source(g, p) && t ? g.run!.flags['bribe:' + t.uid] || 0 : 0 },
  },
  au_revoir: { ai: { jackIncome: auRevoirIncome }, on: { jackOut: gain(auRevoirIncome) } },
  earthrise_hotel: { runnerPayoff: { draw: true }, install: place(3), ...turn(function* (g, p) {
    if (!addCounters(g, p, 'power', -1, p)) return yield* hotel.resolve({ g, p }, g.trash(p))
    return yield* g.draw(R, 2)
  }) },
}
