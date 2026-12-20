import { nameCard, earlyMarketingPool } from '../../cardPool.ts'
import { needPayment, tagCount } from '../../requirements.ts'
import { publicQuote } from '../shared/abilityDisplay.ts'
import { addCounters } from '../shared/counters.ts'
import { turnChoice } from '../../persistentChoices.ts'
import { needUnused, needCounter } from '../../activated.ts'
import { cards } from '../../../catalog.ts'
import { abilityMode, historicalModes, type CardContext, type Decision, type Definition, type Flow, type Game, type Piece } from '../../api.ts'
import { ask, cardRule, domainQuestion, reply } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import type { Match } from '../../match.ts'
import { enforceMemory, reservedMemory } from '../../memory.ts'
import { cardName, msg, opaque, named as labeledMessage, labeled, creditMessage, joinMessages } from '../../messages.ts'
import { def, immuneToTrash, printed } from '../../pieces.ts'
import { canRez, rezFee, rezFreeGroup } from '../../rez.ts'
import { ability, adv, atStart, ice, paidTrap } from '../shared/assets.ts'
import { threatened } from '../shared/corpTiming.ts'
import { amounts, C, needTag, R, resolveTrace } from '../shared/events.ts'
import { suggestAmount, takeAmounts } from '../shared/amountSuggestions.ts'
import { selectCards } from '../shared/selection.ts'

type Target = CardContext & { t: Piece }
const rezzedIce = (g: Game) => ice(g).filter(t => t.rezzed)
const mutatePay = ask({ card: 'mutate', choose: 'replace' },
  ({ g, p }: CardContext) => g.pick(C, msg('Choose ice'), rezzedIce(g), false, p, { purpose: 'trash' }),
  function* ({ g, p }, t): Flow {
    if (!t) return
    const site = g.servers.find(s => s.id === t.server)!
    p.marks['replace:' + site.id] = 1 + site.ice.indexOf(t)
    const pending = (g as Match).installs.pending
    if (!pending.has(site)) { pending.add(site); p.marks.retainedServer = 1 }
    return yield* g.trashAsCost(t)
  })
const mutation = cardRule('mutate', function* ({ g, p, t, rezzing }: Target & { rezzing?: true }): Flow {
  if (!rezzing && t.zone === 'installed') return yield* mutation.resolve({ g, p, t, rezzing: true }, g.rez(t, Infinity))
  g.shuffle(C)
}, { owns: child => child.install || child.rez })
function memoryLoss(g: Game) {
  const choices = []
  const viruses = reservedMemory(g, 'virus'), chess = reservedMemory(g, 'caissa')
  const support = reservedMemory(g, 'utility')
  const available = g.maxMemory(), lost = Math.min(2, available + viruses + chess + support)
  for (let virus = 0; virus <= Math.min(viruses, lost); virus++) {
    for (let caissa = 0; caissa <= Math.min(chess, lost - virus); caissa++) {
      for (let utility = 0; utility <= Math.min(support, lost - virus - caissa); utility++) {
        const general = lost - virus - caissa - utility
        if (general > available) continue
        const parts = []
        if (general) parts.push(msg('Unrestricted MU −{0}', general))
        if (virus) parts.push(msg('Virus MU −{0}', virus))
        if (caissa) parts.push(msg('Caïssa MU −{0}', caissa))
        if (utility) {
          const source = g.activeCards(R).find(t => def(t).mod?.utilityMemory)!
          parts.push(joinMessages([cardName(source), msg('−{0}', utility)]))
        }
        const value = virus + '/' + caissa + (utility ? '/' + utility : '')
        choices.push({ value, virus, caissa, utility, ...labeled(joinMessages(parts)) })
      }
    }
  }
  return choices
}

function* loseMemory(g: Game, virus: number, caissa: number, utility = 0): Flow {
  g.flags.memoryPenalty = (g.flags.memoryPenalty || 0) + 2
  if (virus) g.flags.virusMemoryPenalty = (g.flags.virusMemoryPenalty || 0) + virus
  if (utility) g.flags.utilityMemoryPenalty = (g.flags.utilityMemoryPenalty || 0) + utility
  if (caissa) g.flags.caissaMemoryPenalty = (g.flags.caissaMemoryPenalty || 0) + caissa
  return yield* enforceMemory(g)
}

const chooseMemory = ask({ card: 'bad_times', choose: 'memory' },
  ({ g, p }: CardContext) => g.choose('runner', msg('Which memory will you lose?'), memoryLoss(g), p),
  ({ g }, i) => {
    const { virus, caissa, utility } = memoryLoss(g)[i]
    return loseMemory(g, virus, caissa, utility)
  })

const foundryPick = ask({ card: 'the_foundry_refining_the_process', choose: 'copy' },
  ({ g, p, t }: Target) => g.pick(C, msg('Add a card to HQ'), g.corp.deck.filter(q => q.id === t.id), true, p),
  function* ({ g }, copy): Flow {
    if (copy) { g.revealCards(C, [copy]); g.move(copy, 'hand') }
    g.shuffle(C)
  })
const foundry = ask({ card: 'the_foundry_refining_the_process', choose: 'search' },
  ({ g, p }: Target) => g.yes(C, msg('Search R&D?'), p, 'optional'),
  function* (data, yes): Flow { if (yes) return yield* foundryPick(data) })
// An unmarked legacy prompt predates the final Unlimited expansion.
type Naming = CardContext & { constructed?: true }
const name = domainQuestion({ card: 'targeted_marketing', choose: 'runner-card' },
  ({ g, p }: Naming) => nameCard(g, p, 'runner', { historical: true }),
  reply(function* ({ g, p }: CardContext, { decision, index }: { decision: Decision; index: number }): Flow {
    const id = decision.options[index].id!
    p.marks['named:' + id] = 1
    g.log(L.corp(L.text('Corp names {card}', { card: L.card(cards[id]) })))
  }), true)
const named = (_g: Game, p: Piece, t?: Piece) => !!t && t.owner === R && !!p.marks['named:' + t.id]
const marketingIncome = function* (g: Game, p: Piece): Flow { g.gain(C, 10, p) }
const deposit = ask({ card: 'sealed_vault', choose: 'deposit' },
  ({ g, p }: CardContext) => g.choose(C, msg('spend how many credits?'),
    suggestAmount(amounts(g.corp.credits), g.corp.credits, n => msg('Place {0}₡', n)), p),
  function* ({ g, p }, n): Flow { g.gain(C, -n, p); g.store(p, n) })
const vault = cardRule('sealed_vault', function* ({ g, p, cash }: CardContext & { cash?: number }): Flow {
  if (cash !== undefined) { g.gain(C, cash, p); return }
  return yield* deposit({ g, p })
}, { owns: child => child.paying || child.trash })
const withdraw = ask({ card: 'sealed_vault', choose: 'withdraw' },
  ({ g, p }: CardContext & { trash?: true }) => g.choose(C, msg('Take {0}₡', opaque('X')), takeAmounts(p.counters.credit || 0), p),
  function* ({ g, p, trash }, n): Flow {
    if (trash) return yield* vault.resolve({ g, p, cash: n }, g.trashAsCost(p))
    g.withdraw(p, n)
  })
const breakers = (g: Game) => g.rig.filter(t => g.subtype(t, 'icebreaker') && g.run?.flags['breaker:' + t.uid])
const wisp = cardRule('will_o_the_wisp', function* ({ g, p, t }: CardContext & { t?: Piece }): Flow {
  if (!t) return yield* wispPick({ g, p })
  const stack = g.runner.deck
  if (stack.includes(t)) stack.push(...stack.splice(stack.indexOf(t), 1))
}, { owns: child => child.trash || child.uninstall })
const wispPick = ask({ card: 'will_o_the_wisp', choose: 'breaker' },
  ({ g, p }: CardContext) => g.pick(C, msg('Move'), breakers(g), false, p),
  function* ({ g, p }, t): Flow { if (t) return yield* wisp.resolve({ g, p, t }, g.uninstall(t, 'deck')) })
const wispAsk = ask({ card: 'will_o_the_wisp', choose: 'trash' },
  ({ g, p }: CardContext) => g.yes(C, msg('Trash {0}', cardName(p)), p, 'optional'),
  function* ({ g, p }, yes): Flow { if (yes) return yield* wisp.resolve({ g, p }, g.trashAsCost(p)) })
const toyTargets = (g: Game) => g.installed(C).filter(t => canRez(g as Match, t, Infinity))
const toy = ask({ card: 'elizas_toybox', choose: 'rez' },
  ({ g, p }: CardContext) => g.pick(C, msg('Rez for free'), toyTargets(g), false, p),
  function* ({ g }, t): Flow { if (t) return yield* g.rez(t, Infinity) })
const port = ask({ card: 'port_anson_grid', choose: 'program' },
  ({ g, p }: CardContext) => g.pick(R, msg('Trash a program'), g.rig.filter(t => printed(t)?.type === 'program'), false, p, { purpose: 'trash' }),
  function* ({ g }, t): Flow { if (t) return yield* g.trashAsCost(t); g.run!.flags.stopJack = 1 })
const remains = selectCards('shattered_remains', ({ g, p }: CardContext) => ({
  side: C, focus: p, prompt: msg('Trash'), verb: 'Trash', purpose: 'trash',
  count: adv(p), pieces: g.rig.filter(t => printed(t)?.type === 'hardware'),
}), ({ g }, targets) => g.trashMany(targets, C))
const local = (g: Game, p: Piece) => !!g.run && g.run.server === p.server

export const lunarCorp: Record<string, Definition> = {
  mutate: {
    payExtraRestriction: g => rezzedIce(g).length ? undefined : msg('No eligible ice'),
    payExtra: (g, p) => mutatePay({ g, p }),
    play: function* (g, p) {
      const site = g.servers.find(s => p.marks['replace:' + s.id])
      if (site && p.marks.retainedServer) (g as Match).installs.pending.delete(site)
      const i = g.corp.deck.findIndex(t => t.card.type === 'ice')
      g.revealCards(C, i < 0 ? g.corp.deck : g.corp.deck.slice(0, i + 1))
      if (i < 0 || !site) { g.shuffle(C); return }
      const t = g.corp.deck[i]
      return yield* mutation.resolve({ g, p, t }, g.install(t, site.id, Infinity, p.marks['replace:' + site.id] - 1))
    },
  },
  near_earth_hub_broadcast_center: { tracksNewRemote: true, when: { install: (_g, _p, t) => t?.marks.createdRemote === 1 },
    on: { install: g => g.draw(C, 1) } },
  primary_transmission_dish: { recurring: 3, creditFor: (_g, _p, purpose) => purpose === 'trace' },
  midway_station_grid: { smartRez: threatened, mod: { breakFee: (g, p, t) => +(!!t && local(g, p) && g.subtype(t, 'icebreaker')) } },
  the_root: { recurring: 3, creditFor: (_g, _p, purpose) => ['advance', 'install', 'rez'].includes(purpose) },
  bad_times: { playRestriction: needTag, play: function* (g, p) {
    if (!reservedMemory(g, 'virus') && !reservedMemory(g, 'caissa') && !reservedMemory(g, 'utility')) return yield* loseMemory(g, 0, 0)
    const choices = memoryLoss(g)
    if (choices.length > 1) return yield* chooseMemory({ g, p })
    return yield* loseMemory(g, choices[0].virus, choices[0].caissa, choices[0].utility)
  } },
  the_foundry_refining_the_process: { tracksFirstIceRez: true, when: { rez: (_g, _p, t) => t?.marks.iceRez === 1 },
    on: { rez: (g, p, t) => foundry({ g, p, t: t! }) } },
  enhanced_login_protocol: { tracksBasicRun: true, mod: { basicRunClicks: g => +!g.flags.basicRun } },
  heinlein_grid: { smartRez: threatened, onRunClickLoss: (g, p) => g.gain(R, -g.runner.credits, p) },
  cerebral_static: { blanksOpponent: true },
  targeted_marketing: {
    legacySelectionPool: selection => selection?.constructed ? undefined : earlyMarketingPool,
    choice: (g, p) => {
      if ((g.cardPoolVersion ?? 4) < 6) return
      const id = Object.keys(p.marks).find(key => key.startsWith('named:'))?.slice(6)
      if (id) return { value: cardName(cards[id]), effect: msg('Gain {0}₡', 10) }
    },
    play: (g, p) => name({ g, p, constructed: true }),
    when: { played: named, install: (g, p, t) => !!t?.faceup && named(g, p, t) }, on: { played: marketingIncome, install: marketingIncome } },
  paywall_implementation: { on: { success: function* (g, p) { g.gain(C, 1, p) } } },
  sealed_vault: { abilities: historicalModes(
    ability({ effect: msg('Place {0}₡', opaque('X')), cost: msg('Pay {0}₡', 1) }, msg('Place {0}₡', opaque('X')), 0,
      (g, p) => vault.resolve({ g, p }, g.fund(C, 1, { purpose: 'ability', target: p })),
      (g, p) => needPayment(g, C, 1, 'ability', p)),
    abilityMode('withdraw', ability({ effect: msg('Take {0}₡', opaque('X')) }, msg('Take {0}₡', opaque('X')), 1, (g, p) => withdraw({ g, p }))),
    abilityMode('cash-out', ability({ effect: msg('Take {0}₡', opaque('X')), cost: msg('Trash this card') }, msg('Take {0}₡', opaque('X')), 0, (g, p) => withdraw({ g, p, trash: true }))),
  ) },
  lag_time: { mod: { strength: (_g, _p, t) => +(t?.card.type === 'ice') } },
  will_o_the_wisp: { tracksBreakers: true, smartRez: threatened,
    // Trashing the upgrade is a separate instruction. Even without a
    // breaker, the Corp can take it out of the upcoming breach.
    when: { success: (g, p) => local(g, p) && (!g.legacyChoices || breakers(g).length > 0) },
    on: { success: (g, p) => wispAsk({ g, p }) } },
  elizas_toybox: { abilities: ability({ effect: msg('Rez for free') }, msg('Rez'), 3, (g, p) => toy({ g, p }),
    g => toyTargets(g).length ? undefined : msg('No eligible cards')) },
  port_anson_grid: { smartRez: threatened, mod: { jackProgram: (g, p) => +local(g, p) },
    when: { jackOut: local }, on: { jackOut: (g, p) => port({ g, p }) } },
  the_news_now_hour: { mod: { noRunnerCurrent: () => 1 } },
  manhunt: { when: { success: g => g.flags.success === 1 }, on: { success: resolveTrace({ print: 'manhunt' }, 2) },
    traces: { play: { consequenceMessage: msg('Give 1 tag'), success: g => g.tag(1) } } },
  crisium_grid: { smartRez: threatened, mod: { noSuccess: (g, p) => +local(g, p) } },
  shattered_remains: { advanceable: true, when: { access: (_g, p) => p.zone === 'installed' && !!adv(p) },
    access: paidTrap('shattered_remains', 1), ambush: (g, p) => remains({ g, p }) },
}

type Count = CardContext & { amount: number }
const reversed = cardRule('reversed_accounts', function* ({ g, p, amount }: Count): Flow {
  g.gain(R, -Math.min(g.runner.credits, amount * 4), p)
}, { owns: child => child.trash })
const blue = cardRule('blue_sun_powering_the_future', function* ({ g, p, amount }: Count): Flow { g.gain(C, amount, p) },
  { owns: child => child.uninstall })
const blueAsk = ask({ card: 'blue_sun_powering_the_future', choose: 'return' },
  ({ g, p }: CardContext) => g.pick(C, msg('Return a card to HQ'), g.installed(C).filter(t => t.rezzed && !def(t).noUninstall), true, p),
  function* ({ g, p }, t): Flow {
    if (t) return yield* blue.resolve({ g, p, amount: rezFee(g as Match, t) }, g.uninstall(t, 'hand'))
  })
const recycle = cardRule('reuse', ({ g, p, amount }: Count) => g.gainFrom(p, amount * 2), { owns: child => child.trash })
const reuse = selectCards('reuse', ({ g, p }: CardContext) => ({
  side: C, focus: p, prompt: msg('Trash'), verb: 'Trash', count: Infinity, optional: true, pieces: g.corp.hand,
}), ({ g, p }, targets) => recycle.resolve({ g, p, amount: targets.length }, g.trashMany(targets, C)))
const show = ask({ card: 'daily_business_show', choose: 'bottom' },
  ({ g, p }: CardContext) => g.pick(C, msg('Bottom of R&D'), g.corp.hand.filter(q => q.marks.extraDraw === g.serial), false, p),
  function* ({ g }, t): Flow {
    if (t) { g.move(t, 'deck'); g.corp.deck.push(g.corp.deck.shift()!) }
  })
const boot = ask({ card: 'executive_boot_camp', choose: 'rez' },
  ({ g, p }: CardContext) => g.pick(C, msg('Rez'), g.installed(C).filter(t => canRez(g as Match, t, 1)), true, p),
  function* ({ g }, t): Flow { if (t) return yield* g.rez(t, 1) })
const bootPick = ask({ card: 'executive_boot_camp', choose: 'asset' },
  ({ g, p }: CardContext) => g.pick(C, msg('Add a card to HQ'), g.corp.deck.filter(q => q.card.type === 'asset'), true, p),
  function* ({ g }, t): Flow {
    if (t) { g.revealCards(C, [t]); g.move(t, 'hand') }
    g.shuffle(C)
  })
const camp = cardRule('executive_boot_camp', function* (data: CardContext & { paid?: true }): Flow {
  if (data.paid) return yield* bootPick({ g: data.g, p: data.p })
  return yield* camp.resolve({ ...data, paid: true }, data.g.trashAsCost(data.p))
}, { owns: child => child.paying || child.trash })
const snatch = ask({ card: 'snatch_and_grab', choose: 'tag' },
  ({ g, t }: Target) => g.yes(R, msg('Take a tag to prevent trashing {0}?', cardName(t)), t),
  ({ g, p, t }, yes) => yes ? g.tag(1, true, p) : g.trashMany([t], C))
const connection = ask({ card: 'snatch_and_grab', choose: 'connection' },
  ({ g, p }: CardContext) => g.pick(C, msg('Trash'), g.rig.filter(t => g.subtype(t, 'connection')), false, p),
  function* (data, t): Flow { if (t) return yield* snatch({ ...data, t }) })
const boost = ask({ card: 'it_department', choose: 'ice' },
  ({ g, p }: CardContext) => g.pick(C, msg('Choose ice'), rezzedIce(g), false, p),
  function* ({ g, p }, t): Flow {
    if (!t) return
    addCounters(g, p, 'power', -1)
    if (p.id === 'reboot_it_department') p.marks.lastBoost = g.serial
    const amount = 1 + p.counters.power
    t.marks.turnStrength = (t.marks.strengthTurn === g.serial ? t.marks.turnStrength : 0) + amount
    t.marks.strengthTurn = g.serial
    turnChoice(g, p, { card: t, rule: 'strengthen', amount })
  })
const moon = selectCards('shoot_the_moon', ({ g, p }: CardContext) => ({
  side: C, focus: p, prompt: msg('Rez a piece of ice for free'), verb: 'Rez', count: tagCount(g),
  pieces: toyTargets(g).filter(t => t.card.type === 'ice'),
}), ({ g }, targets) => rezFreeGroup(g as Match, targets))
const detonate = cardRule('self_destruct', function* (data: CardContext & { server: string; count?: number }): Flow {
  const { g, p, server, count } = data
  if (count !== undefined) return yield* resolveTrace({ print: p.id }, count)(g, p)
  const s = g.servers.find(q => q.id === server)
  const targets = s ? [...s.root, ...s.ice].filter(t => !immuneToTrash(t)) : []
  return yield* detonate.resolve({ g, p, server, count: targets.length }, g.trashMany(targets, C))
}, { owns: child => child.trash })
const loadPower = (clicks: number) => ability({ effect: msg('Add 1 power counter') }, msg('Add 1 power counter'), clicks,
  function* (g, p) { addCounters(g, p, 'power', 1) })
const secondHalf: Record<string, Definition> = {
  peak_efficiency: { play: (g, p) => g.gainFrom(p, rezzedIce(g).length) },
  reversed_accounts: { advanceable: true, abilities: ability(publicQuote((g, p) => ({
    cost: msg('Trash this card'), effect: labeledMessage('Runner loses {credits}', { credits: creditMessage(Math.min(g.runner.credits, adv(p) * 4)) }),
  })),
    msg('Trash'), 1, (g, p) => reversed.resolve({ g, p, amount: adv(p) }, g.trashAsCost(p))) },
  blue_sun_powering_the_future: atStart((g, p) => blueAsk({ g, p })),
  reuse: { play: (g, p) => reuse({ g, p }) },
  docklands_crackdown: { abilities: loadPower(2), mod: { installCost: (g, p, t) => t?.owner === R &&
    !['program', 'hardware', 'resource'].some(type => g.flags['install:' + type]) ? p.counters.power || 0 : 0 } },
  hostile_infrastructure: {
    ai: { netOnCorpTrash: 1 },
    when: { trash: (_g, _p, t) => t?.owner === C && !!t.marks.runnerTrash },
    on: { trash: (g, p) => g.damage(1, 'net', p) },
  },
  daily_business_show: { mod: { extraCorpDraw: () => 1 },
    when: { draw: (g, _p, t) => t?.owner === C && g.flags['draw:corp'] === 1 },
    on: { draw: (g, p) => show({ g, p }) } },
  executive_boot_camp: {
    ...atStart((g, p) => boot({ g, p })),
    abilities: ability({ cost: joinMessages([msg('Pay {0}₡', 1), msg('Trash this card')]), effect: msg('Search for a card to reveal') }, msg('Search R&D?'),
      0, (g, p) => camp.resolve({ g, p }, g.fund(C, 1, { purpose: 'ability', target: p })),
      (g, p) => needPayment(g, C, 1, 'ability', p)),
  },
  snatch_and_grab: { play: resolveTrace({ print: 'snatch_and_grab' }, 3),
    traces: { play: { consequenceMessage: msg('Trash a connection'), success: (g, p) => connection({ g, p }) } } },
  shell_corporation: { abilities: historicalModes(
    ability({ effect: msg('Place {0}₡', 3) }, msg('Place {0}₡', 3), 1, function* (g, p) { g.store(p, 3, 'click') }, needUnused),
    abilityMode('withdraw', ability({ effect: msg('Take {0}₡', opaque('X')) }, msg('Take {0}₡', opaque('X')), 1, function* (g, p) { g.withdraw(p, Infinity) }, needUnused)),
  ) },
  it_department: { ongoingStrength: source => 1 + (source?.counters.power ?? 0), abilities: historicalModes(loadPower(1), abilityMode('boost', ability({ cost: msg('{0} power', 1), effect: msg('Ice boost') },
    msg('Ice boost'), 0, (g, p) => boost({ g, p }), (g, p) => p.marks.lastBoost === g.serial ? msg('Already used this turn.') : needCounter(p, 'power', 1) ?? (rezzedIce(g).length ? undefined : msg('No eligible ice'))))) },
  industrial_genomics_growing_solutions: { mod: { trashCost: g => g.corp.discard.filter(t => !t.faceup).length } },
  turtlebacks: { tracksNewRemote: true, when: { install: (_g, _p, t) => !!t?.marks.createdRemote },
    on: { install: function* (g, p) { g.gain(C, 1, p) } } },
  shoot_the_moon: { play: (g, p) => moon({ g, p }) },
  self_destruct: {
    location: s => !['hq', 'rd', 'archives'].includes(s), smartStop: threatened, smartRez: threatened,
    abilities: ability({ effect: msg('Trash this server and trace'), cost: msg('Trash this card') }, msg('Trash'), 0,
      (g, p) => detonate.resolve({ g, p, server: p.server! }, g.trashAsCost(p)), (g, p) => local(g, p) ? undefined : msg('Only during a run on this server.')),
    traces: { play: { consequenceMessage: msg('{0} net damage', 3), success: (g, p) => g.damage(3, 'net', p) } },
  },
}
Object.assign(lunarCorp, secondHalf)
