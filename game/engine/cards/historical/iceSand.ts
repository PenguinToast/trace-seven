import { isTagged } from '../../requirements.ts'
import { needIce, needIceType, needStrength } from '../../breakRequirements.ts'
import { needPayment } from '../../requirements.ts'
import * as L from '../../logMessages.ts'
import { def } from '../../pieces.ts'
import { derez } from '../shared/extras.ts'
import { unusedMemory } from '../../memory.ts'
import { viruses, needVirus, useVirus } from '../shared/viruses.ts'
import { activated, needCounter } from '../../activated.ts'
import { termsOffer } from '../../actionTerms.ts'
import { duringRun, type CardContext, type Definition, type Flow, type Game, type Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { risk } from '../../encounterData.ts'
import { namedSub } from '../../encounterSubs.ts'
import { cardName, joinMessages, labeled, msg } from '../../messages.ts'
import { addCounters } from '../shared/counters.ts'
import { suggestAmount } from '../shared/amountSuggestions.ts'
import { mammonAmount } from '../shared/iceAmounts.ts'
import { amounts, defineRDOrder } from '../shared/events.ts'
import { adv, arrow, customBreak, swapIce, breaker, click, core, defenses, eligible, encounterBonus, end, gain, installFrom, loss, mayDraw, net, tag, trashHardware, trashProgram, trashResource, trashBreaker, when } from '../shared/ice.ts'
import { bypass } from '../shared/runs.ts'
import { selectCards } from '../shared/selection.ts'
import { traced } from './traced.ts'

const order = defineRDOrder('shiro', 'corp', { inPlace: true })
const shiro = ask({ card: 'shiro', choose: 'pay-to-deny-breach' },
  ({ g, p }: CardContext) => g.yes('corp', msg('Pay {0}₡', 1), p),
  function*({ g }, pay): Flow { if (pay) yield* g.fund('corp', 1); else yield* g.breach('rd', undefined, true) })
const kitsuneTrash = cardRule('kitsune', function*({ g, p }: CardContext): Flow { if (p.zone === 'installed') yield* g.trash(p) }, child => child.mechanic === 'breach-server')
const kitsune = ask({ card: 'kitsune', choose: 'card-to-access' }, ({ g, p }: CardContext) => g.pick('corp', msg('Breach HQ'), g.corp.hand, true, p),
  function*(data, q): Flow { if (q) yield* kitsuneTrash.resolve(data, data.g.breach('hq', undefined, true, q)) })
const nerineDraw = cardRule('nerine_2_0', function*({ g, p }: CardContext): Flow { yield* mayDraw()(g, p) }, child => child.damage)
const nerine = arrow(risk({ damage: 1, core: true }, (g, p) => nerineDraw.resolve({ g, p }, g.damage(1, 'core', p))), child => !!child.card || child.choice === 'draw' || child.draw)
const bioroid = { iceBreakCost: -2, iceBreakCount: 2 }
const protecting = (g: Game, p: Piece) => g.servers.find(s => s.id === p.server)?.ice.length || 0
const power = function*(g: Game, p: Piece) { addCounters(g, p, 'power') }
const spend = termsOffer({ cost: msg('Spend 1 power counter'), effect: msg('The Runner loses 1[credit].') })
const fetch = ask({ card: 'watchtower', choose: 'search-card' }, ({ g, p }: CardContext) => g.pick('corp', msg('Add to HQ'), g.corp.deck, false, p),
  function*({ g }, q): Flow { if (q) g.move(q, 'hand'); g.shuffle('corp') })
const opal = namedSub(['next_opal', 'next'], { native: false, ...labeled(msg('You may install 1 card from HQ.')), effect: installFrom() })
const accept = cardRule('authenticator', function*({ g, p }: CardContext): Flow { bypass(g, p) }, child => child.tag)
const auth = ask({ card: 'authenticator', choose: 'bypass' }, ({ g, p }: CardContext) => g.yes('runner', joinMessages([msg('Take 1 tag'), msg('Bypass')]), p), function*(data, yes): Flow { if (yes) yield* accept.resolve(data, data.g.tag(1, true, data.p)) })
const loop = selectCards('data_loop', ({ g, p }: CardContext) => ({ count: 2, focus: p, side: 'runner', verb: 'Apply order', purpose: 'order', prompt: msg('Return a card to the top of your stack'), pieces: g.runner.hand }),
  function*({ g }, cards): Flow { for (const t of cards.slice().reverse()) g.move(t, 'deck') })
const handTrash = ask({ card: 'weir', choose: 'grip-card' }, ({ g, p }: CardContext) => g.pick('runner', msg('Trash a card from the grip'), g.runner.hand, false, p, { purpose: 'trash' }),
  function*({ g }, q): Flow { if (q) yield* g.trashMany([q], 'runner') })
const remove = ask({ card: 'hailstorm', choose: 'heap-card' }, ({ g, p }: CardContext) => g.pick('corp', msg('Remove a card in the heap from the game'), g.runner.discard, false, p),
  function*({ g }, q): Flow { if (q) g.removeFromGame(q) })
const top = ask({ card: 'tapestry', choose: 'hq-card' }, ({ g, p }: CardContext) => g.pick('corp', msg('Top of R&D'), g.corp.hand, true, p),
  function*({ g }, q): Flow { if (q) g.move(q, 'deck') })
const own = ask({ mechanic: 'ice', choose: 'runner-program' }, ({ g, p }: CardContext) => g.pick('runner', msg('Trash a program'), eligible(g, 'program'), false, p, { purpose: 'trash' }),
  function*({ g }, q): Flow { if (q) yield* g.trashMany([q], 'runner') })
const conundrum = arrow(risk({ trash: true }, (g, p) => own({ g, p })), child => child.choice === 'runner-program' || child.trash)
const bleed = ask({ card: 'bloodletter', choose: 'mill-or-program' }, ({ g, p }: CardContext) => g.choose('runner', cardName(p), [
  { value: 'program', ...labeled(msg('Trash a program')) }, { value: 'stack', ...labeled(msg('Trash the top 2 cards of the stack.')) }], p, 'mode'),
  function*(data, mill): Flow { if (mill) yield* data.g.trashMany(data.g.runner.deck.slice(0, 2), 'runner'); else yield* own(data) })
export const iceSand: Record<string, Definition> = {
  shiro: {
    subs: [arrow(function*(g, p) { const top = g.corp.deck.slice(0, 3); g.lookAtTop('corp', top, { publicCount: true }); yield* order({ g, top, source: p }) }, child => child.choice === 'arrange-rd'),
    arrow(function*(g, p) { if (g.money('corp')) yield* shiro({ g, p }); else yield* g.breach('rd', undefined, true) }, child => child.choice === 'pay-to-deny-breach' || child.paying || child.mechanic === 'breach-server')]
  },
  kitsune: { subs: [arrow((g, p) => kitsune({ g, p }), child => child.choice === 'card-to-access' || !!child.card || child.trash)] },
  holmegaard: traced('holmegaard', { base: 4, consequenceMessage: msg('Prevent access'), success: function*(g) { if (duringRun(g)) { g.run!.flags.noAccess = 1; g.run!.flags.noBreach = 1; g.run!.flags.blockAttackedBreach = 1 } } }, trashBreaker),
  sync_bre: traced('sync_bre', { base: 4, consequenceMessage: msg('Take 1 tag'), success: tag() }, { base: 2, consequenceMessage: msg('Access 1 fewer card'), success: function*(g) { if (duringRun(g)) g.run!.flags.accessPenalty = (g.run!.flags.accessPenalty || 0) + 1 } }),
  zed_2_0: { ...bioroid, remembersClickBreak: true, subs: [trashHardware, trashHardware, when(g => !!g.run?.flags.clickBreak, core(2))] },
  nerine_2_0: { ...bioroid, subs: [nerine, nerine] },
  seidr_adaptive_barrier: { strength: protecting, subs: [end] },
  free_lunch: {
    subs: [power, power], abilities: activated({ terms: spend.terms, need: (_g, p) => p.counters.power ? undefined : needCounter(p, 'power') },
      (g, p) => [{ kind: 'ability', ...spend, exec: function*() { addCounters(g, p, 'power', -1); yield* loss(1)(g, p) } }])
  },
  watchtower: { subs: [arrow((g, p) => fetch({ g, p }), child => child.choice === 'search-card')] },
  next_opal: { previewSubs: [opal.effect], printedSubs: () => [], subs: g => defenses(g).filter(q => q.rezzed && g.subtype(q, 'next')).map(() => opal) },
  authenticator: { encounter: function*(g, p) { if (!g.mod('preventTagCost') && !g.mod('noBypass', p)) yield* auth({ g, p }) }, subs: [gain(2), end] },
  data_loop: { encounter: (g, p) => loop({ g, p }), subs: [when(g => isTagged(g), end), end] },
  conundrum: { strength: g => eligible(g, 'program').some(q => g.subtype(q, 'ai')) ? 3 : 0, subs: [conundrum, click, end] },
  tapestry: { subs: [click, mayDraw(), arrow((g, p) => top({ g, p }), child => child.choice === 'hq-card')] },
  bloodletter: {
    subs: [arrow(risk({ trash: true }, function*(g, p) {
      if (!eligible(g, 'program').length) yield* g.trashMany(g.runner.deck.slice(0, 2), 'runner')
      else if (g.runner.deck.length < 2) yield* own({ g, p }); else yield* bleed({ g, p })
    }), child => child.choice === 'mill-or-program' || child.choice === 'runner-program' || child.trash)]
  },
  hailstorm: { subs: [arrow((g, p) => remove({ g, p }), child => child.choice === 'heap-card'), end] },
  weir: { subs: [click, arrow((g, p) => handTrash({ g, p }), child => child.choice === 'grip-card' || child.trash)] },
  machicolation_a: { subs: [trashProgram, trashProgram, trashHardware, risk({ end: 'run', creditLoss: 3 }, function*(g) { g.gain('runner', -Math.min(3, g.runner.credits)); g.endRun() })] },
  machicolation_b: { subs: [trashResource, trashResource, net(1), risk({ end: 'run' }, function*(g, p) { if (g.runner.clicks > 0) g.changeClicks('runner', -1, p); g.endRun() })] },
}
const virus = function*(g: Game, p: Piece) { addCounters(g, p, 'virus') }
const tagWar = cardRule('god_of_war', function*({ g, p }: CardContext): Flow { addCounters(g, p, 'virus', 2) }, child => child.tag)
const war = ask({ card: 'god_of_war', choose: 'tag-for-virus' }, ({ g, p }: CardContext) => g.yes('runner', joinMessages([msg('Take 1 tag'), L.counter(2, 'virus')]), p),
  function*(data, yes): Flow { if (yes) yield* tagWar.resolve(data, data.g.tag(1, true, data.p)) })
export const breakersSand: Record<string, Definition> = {
  aumakua: { ...breaker('all', 1, 1, 0, 0), strength: viruses, on: { expose: virus, cleanBreach: virus } },
  berserker: { ...breaker('barrier', 2, 2, 0, 0), when: { encounter: (g, _p, ice) => !!ice && g.subtype(ice, 'barrier') }, on: { encounter: function*(g, p) { encounterBonus(g, p, g.run!.subs.length) } } },
  mass_driver: { ...breaker('code gate', 2, 1, 1, 1), when: { fullBreak: (_g, p, t) => t === p }, on: { fullBreak: function*(g) { if (duringRun(g)) g.run!.flags.nextUnresolved = 3 } } },
  nanotk: { ...breaker('sentry', 1, 1, 3, 2), strength: g => duringRun(g) ? g.servers.find(s => s.id === g.run!.server)?.ice.length || 0 : 0 },
  god_of_war: { ...breaker('all', 0, 0, 2, 1), counterBreak: { counter: 'virus', cost: 1, amount: 1 }, when: { turnStart: g => g.active === 'runner' && !g.mod('preventTagCost') }, on: { turnStart: (g, p) => war({ g, p }) } },
}
const perforate = cardRule('persephone', function*({ g, n }: CardContext & { n: number }): Flow {
  if (n) yield* g.trashMany(g.corp.deck.slice(0, n), 'runner')
}, child => child.trash)
const mill = ask({ card: 'persephone', choose: 'mill-for-fired' }, ({ g, p, n }: CardContext & { n: number }) => g.yes('runner', joinMessages([msg('Trash'), msg('Stack'), msg('{0} cards', 1), msg('R&D'), msg('{0} cards', n)]), p), function*(data, yes): Flow {
  if (yes) yield* perforate.resolve(data, data.g.trashAsCost(data.g.runner.deck[0]))
})
breakersSand.persephone = { ...breaker('sentry', 2, 1, 1, 1), when: { passIce: (g, _p, t) => !!t && g.run!.lastEncountered === t.marks && g.subtype(t, 'sentry') && !!g.runner.deck.length }, on: { passIce: (g, p) => mill({ g, p, n: g.run!.subs.filter(s => s.fired).length }) } }
const invert = ask({ card: 'inversificator', choose: 'swap-with-passed' }, ({ g, p }: CardContext) => g.pick('runner', msg('Swap'), defenses(g).filter(q => q !== g.run!.ice), true, p),
  function*({ g }, q): Flow { if (q) swapIce(g, g.run!.ice!, q, 'runner') })
breakersSand.inversificator = { ...breaker('code gate', 1, 1, 1, 1), when: { passIce: (g, p) => p.marks.swap !== g.serial && !!g.run?.subs.length && g.run.subs.every(s => s.broken && s.by === p) }, on: { passIce: function*(g, p) { p.marks.swap = g.serial; yield* invert({ g, p }) } } }
const mammonPaid = cardRule('mammon', function*({ g, p, n }: CardContext & { n: number }): Flow { addCounters(g, p, 'power', n) }, (child, { p, n }) => child.pays('runner', p, n, 'ability'))
const mammon = ask({ card: 'mammon', choose: 'buy-power' },
  ({ g, p }: CardContext) => {
    const max = g.money('runner', 'ability', p)
    return g.choose('runner', msg('Power counters'), suggestAmount(amounts(max, '₡'), mammonAmount(g, p, max)), p)
  },
  function*(data, n): Flow { if (n) yield* mammonPaid.resolve({ ...data, n }, data.g.fund('runner', n, { purpose: 'ability', target: data.p })) })
const runnerTurn = (g: Game) => g.active === 'runner'
breakersSand.mammon = {
  ...breaker('all', 0, 0, 2, 2), counterBreak: { counter: 'power', cost: 1, amount: 1 }, when: { turnStart: runnerTurn, turnEnd: runnerTurn },
  on: { turnStart: (g, p) => mammon({ g, p }), turnEnd: function*(g, p) { if (p.counters.power) addCounters(g, p, 'power', -p.counters.power) } }
}
for (const [id, counter] of [['mammon', 'power'], ['god_of_war', 'virus']] as const)
  breakersSand[id].abilities = customBreak('all', 1, (g, p) => counter === 'virus' ? needVirus(g,p) : needCounter(p, counter), L.counter(1, counter), function*(g, p) { if (counter === 'virus') yield* useVirus(g, p, 1, undefined, undefined, true); else g.spendBreakCounter(p, counter) })
breakersSand.savant = {
  breaker: { ...breaker('code gate', 2, 2, 0, 0).breaker!, fixedBatch: true },
  strength: g => Math.max(unusedMemory(g), 0), alternateBreak: { type: 'sentry', cost: 2, enabled: () => true },
  abilities: customBreak('sentry', 1, (g, p) => needPayment(g, 'runner', 2, 'ability', p), 2, (g, p) => g.fund('runner', 2, { purpose: 'ability', target: p }))
}
const flash = termsOffer({ effect: msg('Derez'), cost: msg('Pay {0}₡', 6) })
const flashPaid = cardRule('flashbang', function*({ g }: CardContext): Flow { yield* derez(g, g.run!.ice!) }, (child, { p }) => child.pays('runner', p, 6, 'ability'))
breakersSand.flashbang = {
  ...breaker('sentry', 0, 0, 1, 1), abilities: activated({
    terms: flash.terms, need: (g, p, _s, phase) => needIce(g, phase) ?? needIceType(g, 'sentry') ?? needStrength(g, p) ?? needPayment(g, 'runner', 6, 'ability', p)
  },
    (g, p) => [{ kind: 'ability', ...flash, creditCost: 6, exec: () => flashPaid.resolve({ g, p }, g.fund('runner', 6, { purpose: 'ability', target: p })) }])
}
const escape = termsOffer({ effect: msg('Bypass'), cost: msg('Trash this card') })
const evade = function*({ g, p }: CardContext): Flow { bypass(g, p) }
const abagnale = cardRule('abagnale', evade, child => child.trash)
const demara = cardRule('demara', evade, child => child.trash)
const lustig = cardRule('lustig', evade, child => child.trash)
function criminal(base: Definition, rule: typeof lustig): Definition {
  return {
    ...base, abilities: activated({ terms: escape.terms, need: (g, _p, _s, phase) => needIce(g, phase) ?? needIceType(g, base.breaker!.type) ?? (def(g.run!.ice!).noBypass || g.mod('noBypass',g.run!.ice) ? msg('Cannot bypass this ice.') : undefined) },
      (g, p) => [{ kind: 'ability', ...escape, exec: () => rule.resolve({ g, p }, g.trashAsCost(p)) }])
  }
}
breakersSand.abagnale = criminal(breaker('code gate', 1, 1, 2, 2), abagnale)
breakersSand.lustig = criminal(breaker('sentry', 1, 1, 3, 5), lustig)
breakersSand.demara = criminal(breaker('barrier', 2, 2, 2, 3), demara)
const hortum = selectCards('hortum', ({ g, p }: CardContext) => ({ count: 2, focus: p, side: 'corp', optional: true, verb: 'Add to HQ', prompt: msg('Add to HQ'), pieces: g.corp.deck }),
  function*({ g }, cards): Flow { for (const q of cards) g.move(q, 'hand'); g.shuffle('corp'); g.endRun() })
iceSand.hortum = {
  advanceable: true, denyAI: (g, p) => adv(p, g) >= 3, subs: [function*(g, p) { g.gain('corp', adv(p, g) >= 3 ? 4 : 1) },
  arrow(risk({ end: 'run' }, function*(g, p) { if (adv(p, g) >= 3) yield* hortum({ g, p }); else g.endRun() }), child => child.choice === 'select-cards')]
}
