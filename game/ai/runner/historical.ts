import { centralStep } from './rigPayoffs.ts'
import { baseDesign } from '../../reboot.ts'
import { extraVirusAccess, resetPriority, resetStack } from './grinder.ts'
import { delayScore } from './contest.ts'
import { cards, historicalIds } from '../../catalog.ts'
import { msg } from '../../engine/messages.ts'
import { cardHints } from '../../registry.ts'
import { runnerTraits } from '../traits.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { strengthValue } from './declarations.ts'
import { classes, price } from '../encounters.ts'
import { eventChoice, eventValue, runEventBonus } from './eventEffects.ts'
import { remainingDeck } from '../remaining.ts'
import { costlySteal, stealGrip } from '../historicalDamage.ts'
import { counters, designCount, has, hasDesign, iceBlank, isAgenda, plan, type Plan, remote, skip, spec, stealValue, strength } from '../shared.ts'
import { breakerValue, installValue, moneyGoal, setupReason } from './cards.ts'
import { accessWidth, closingValue, hqDensity } from './closing.ts'
import { centralPrizes } from './prizes.ts'
import { bestRun } from './runs.ts'
import { lethalTagOperation, runClicks, stealFee } from './targets.ts'

const economy = 'Fund the next install or run with fewer clicks.'
const search = 'Prefer useful tools and breakers for the ice already on the table.'
const pressure = 'Several accesses in one breach improve your chance of finding an agenda.'

export const stacks = new Set(['r_d_interface', 'hq_interface', 'prepaid_voicepad', 'underworld_contact',
  'cache', 'technical_writer', 'fall_guy', 'wireless_net_pavilion', 'parasite', 'tech_trader'])

export function lethalInstall(x: Context, design: string, fromGrip: boolean) {
  const damage = cardHints[design]?.selfMeat ?? 0
  return damage > 0 && damage > x.v.runner.hand.length - Number(fromGrip) &&
    !x.v.rig.some(t => !t.suppressed && !t.facedown &&
      (baseDesign(t.id!) === 'chrome_parlor' && cards[design].subtypes.includes('cybernetic') ||
        cardHints[t.id!]?.meatShield?.amount === 'all'))
}

export function historicalRig(x: Context, id: string) {
  const { v } = x, r = v.runner
  const facing = (...ids: string[]) => ids.some(key => designCount(x.opponent?.list, key) || x.opponent?.seen[key])
  if (cardHints[id]?.blocksFreshScoreUntilPurge)
    return x.opponent?.list && facing('biotic_labor', 'sansan_city_grid', 'astroscript_pilot_program') ? 8 : 5
  if (cardHints[id]?.hostInsteadOfSteal) {
    const costly = Object.keys(x.opponent?.list ?? x.opponent?.seen ?? {}).some(costlySteal) ||
      v.servers.some(s => stealFee(x, 0, s) || stealGrip('', s))
    return costly ? 8.6 : 4
  }
  switch (baseDesign(id)) {
    case 'r_d_interface': case 'hq_interface': case 'medium': case 'nerve_agent':
    case 'sneakdoor_beta': case 'the_turning_wheel': case 'keyhole': return 7.7
    case 'datasucker': case 'net_ready_eyes': case 'sifr':
    case 'desperado': case 'temujin_contract': return 8.2
    case 'rook': return v.servers.some(s => s.ice.some(t => !t.rezzed)) ? 5.8 : 1
    case 'lamprey': {
      const hq = x.server('hq')
      return hq?.ice.every(t => !t.rezzed || price(x, t, hq) <= 1) ? 6.4 : 2
    }
    case 'tech_trader': return r.identity.id === 'armand_geist_walker_tech_lord' ? 8.8 : 4
    case 'spy_camera': return has(v.rig, 'tech_trader') ? 7.1 : 4
    case 'parasite': return v.servers.some(s => s.ice.some(f => f.rezzed &&
      !has(f.hosted ?? [], id))) ? 7.5 : -1
    case 'plascrete_carapace': return facing('boom', 'scorched_earth', 'punitive_counterstrike', 'end_of_the_line') ? 8.4 : x.opponent?.list ? 0 : 4
    case 'prepaid_voicepad': return r.deck >= 8 ? 8.1 : 2
    case 'wyldside': case 'earthrise_hotel': return r.deck > 4 ? 7.2 : -1
    case 'the_black_file': return v.corp.points >= v.corp.goal - 2 ? 9 : -1
    case 'data_leak_reversal': return has(v.rig, 'paparazzi') || r.tags ? 9 : v.decklist?.paparazzi ? 7.5 : 3
    case 'fall_guy':
      return designCount(v.decklist, 'data_leak_reversal') ? 7.8 : 3.5
    case 'paparazzi': return hasDesign(v.rig, 'data_leak_reversal') || hasDesign(r.hand, 'data_leak_reversal') ? 8 : 2
    case 'the_supplier': case 'personal_workshop': case 'clone_chip': case 'same_old_thing': case 'street_peddler': case 'aesops_pawnshop':
    case 'hyperdriver': case 'd4v1d': case 'imp': case 'cache': case 'aumakua':
    case 'aaron_marron': case 'technical_writer': case 'turntable': return 6.5
  }
  // Demand for extra MU depends on the programs actually waiting
  // in grip. Printed bonuses are estimates, never proof of eligibility.
  const q = cards[id]
  if (q.subtypes.includes('virus') && !r.identity.suppressed && cardHints[r.identity.id!]?.millVirusInstall)
    return 5.4
  if (!historicalIds.has(baseDesign(id))) return
  if (q.type === 'hardware' && runnerTraits.historicalMemory.has(id) &&
      r.hand.some(t => (spec(t)?.memory ?? 0) > (r.maxMemory ?? 4) - (r.memory ?? 0))) return 7.1
  if (!q.subtypes.includes('console') && runnerTraits.historicalRecurring.has(id)) return 5.6
}

function tutorValue(x: Context, id: string) {
  if (has(x.v.rig, id) || has(x.v.runner.hand, id)) return 0
  if (x.skirmish && resetStack(id)) return resetPriority(x)
  if (!classes[id]) return installValue(x, id)
  return breakerValue(x, id)
}

function stackTutor(x: Context, subtype: string) {
  const pool = remainingDeck(x.v) ?? x.v.decklist
  if (!x.v.runner.deck) return skip
  if (!pool) return plan(5, search)
  let best = 0
  for (const [id, count] of Object.entries(pool)) {
    if (count && cards[id]?.subtypes.includes(subtype)) best = Math.max(best, tutorValue(x, id))
  }
  return best > 0 ? plan(best >= 7 ? 8 : 4.1, search) : skip
}

export function historicalEvent(x: Context, id: string): Plan | undefined {
  const effect = eventValue(x, id)
  if (effect) return effect
  if (!historicalIds.has(baseDesign(id))) return
  const { v } = x, r = v.runner
  const h = cardHints[id], draw = h?.refill?.draw
  if (h?.searchToHand?.subtype) return stackTutor(x, h.searchToHand.subtype)
  if (h?.temporaryProgram) return r.clicks > 1 && (r.deck || r.discard.some(f => spec(f)?.type === 'program')) ? plan(6.8, search) : skip
  if (draw) {
    if (r.deck < 2 && !cardHints[id]?.refill?.credits) return skip
    return plan(r.hand.length <= r.handSize - 1 || cardHints[id]?.refill?.credits ? 7.3 : 1.2,
      'Draw into new options and buffer against damage.')
  }
  switch (baseDesign(id)) {
    case 'easy_mark': case 'lucky_find': case 'day_job': case 'peace_in_our_time':
    case 'deuces_wild': return plan(8.7, economy)
    case 'guinea_pig': return r.hand.length <= 2 && r.clicks >= 3 && r.deck >= 2 ? plan(7, economy) : skip
    case 'calling_in_favors': return v.rig.filter(f => spec(f)?.subtypes.includes('connection')).length >= 3 ? plan(7, economy) : skip
    case 'paper_tripping': return r.tags ? plan(r.tags > 1 ? 20 : 6, setupReason) : skip
    case 'power_nap': return r.discard.some(t => spec(t)?.subtypes.includes('double')) ? plan(7, economy) : skip
    case 'power_to_the_people': return v.servers.some(s => s.root.some(isAgenda)) ? plan(12, economy) : plan(5, economy)
    case 'three_steps_ahead': return v.servers.filter(s => !s.ice.length).length >= 2 ? plan(6.5, economy) : skip
    case 'infiltration': return plan(5.5, economy)
    case 'social_engineering': case 'cyber_threat':
      return v.servers.some(concealed) ? plan(7, 'Use the optional effect this card offers.') : skip
    case 'lawyer_up': return plan(r.tags ? 15 : r.deck >= 3 && r.hand.length < r.handSize ? 5 : 0, setupReason)
    case 'amped_up': return plan(r.handSize > 3 && r.hand.length >= 3 ? 7.2 : 0,
      'Exchange damage for extra actions.')
    case 'special_order': return stackTutor(x, 'icebreaker')
    case 'deja_vu': {
      const replay = recoverBlackmail(x, true)
      if (replay.score >= 6) return replay
      return r.discard.some(f => f.id !== id && tutorValue(x, f.id!) >= 6) ? plan(5.9, search) : skip
    }
    case 'inject': case 'express_delivery': case 'making_an_entrance':
      return plan(r.deck >= 3 ? 5.4 : 0, search)
    case 'rumor_mill': case 'mining_accident': case 'en_passant':
      return plan(7.2, 'Use the optional effect this card offers.')
  }
  if (cards[id].subtypes.includes('current'))
    return r.other.some(t => t.otherZone === 'resolving' && spec(t)?.subtypes.includes('current'))
      ? skip : plan(5.7, 'Use the optional effect this card offers.')
}

const blackmail = 'blackmail'
const concealed = (s: Server) => s.ice.some(t => !t.rezzed)
const publicity = (x: Context) => !!x.v.corp.badPub ||
  x.v.runner.other.some(t => t.id === 'corporate_scandal' && t.otherZone === 'resolving' && !t.suppressed)

// Déjà Vu only returns the event. Price the second click and full run
// with the grip and bank that remain after paying for both events.
// On the actual heap menu the first payment has already happened.
function recoverBlackmail(x: Context, before: boolean): Plan {
  const { v } = x, r = v.runner
  const id = r.discard.find(f => baseDesign(f.id!) === blackmail)?.id
  if (!id || has(r.hand, id) || !publicity(x)) return skip
  const runner = { ...r, credits: r.credits - (before ? cards.deja_vu.cost! : 0),
    clicks: r.clicks - Number(before), hand: [...r.hand] }
  if (runner.clicks < 1 || runner.credits < cards[id].cost!) return skip
  if (before) {
    const payment = runner.hand.findIndex(t => t.id === 'deja_vu')
    if (payment < 0) return skip
    runner.hand.splice(payment, 1)
  }
  runner.hand.push({ id, uid: '' })
  const sites = v.servers.filter(s => concealed(s) && (!before || v.actions.some(a => a.kind === 'run' && a.server === s.id)))
  const route = bestRun({ ...x, v: { ...v, runner, phase: 'action' } }, id, sites.map(s => s.id))
  return { ...route, score: route.score - (before ? 1.4 : 0) }
}

function replayValue(x: Context, id: string, clicks: number) {
  const v = x.v, r = v.runner
  if ((cards[id].cost ?? 0) > r.credits) return 0
  if (baseDesign(id) === blackmail && !publicity(x)) return 0
  if (x.skirmish && resetStack(id)) return resetPriority(x)
  if (resetStack(id) && r.deck < 5) return 9
  if (cards[id].subtypes.includes('run')) {
    // Reconstruct a single event click from the resources left after
    // paying for Same Old Thing. The event does not come out of grip.
    const runner = { ...r, clicks: clicks + 1, hand: [...r.hand, { id, uid: '' }] }
    return bestRun({ ...x, v: { ...v, runner, phase: 'action' } }, id).score
  }
  if (id === 'sure_gamble' || id === 'lucky_find' && clicks) return r.credits < moneyGoal(x) ? 6 : 2
  return 0
}

export function historicalAbility(x: Context, a: Action, f: Face): Plan | undefined {
  const id = f.id!
  if (!historicalIds.has(baseDesign(id))) return
  const { v } = x, r = v.runner, n = counters(f, 'credit'), virus = counters(f, 'virus')
  const need = r.credits < moneyGoal(x)
  const refill = r.deck > 0 && r.hand.length < r.handSize
  const click = a.singleClick || a.clickCost
  const replay = cardHints[id]?.heapEvent
  if (replay && 'replayClicks' in replay) {
    // Save the only heap play if the shuffle must wait for more cash.
    const last = !v.rig.some(t => t.uid !== f.uid && !t.facedown && !t.suppressed && cardHints[t.id!]?.heapEvent)
    if (x.skirmish && last && !r.hand.some(t => resetStack(t.id!)) &&
        r.discard.some(t => resetStack(t.id!) && (!resetPriority(x) || (spec(t).cost ?? 0) > r.credits))) return skip
    let best = 0
    for (const event of new Set(r.discard.filter(t => spec(t)?.type === 'event').map(t => t.id!)))
      best = Math.max(best, replayValue(x, event, r.clicks - replay.replayClicks))
    return best >= 6 ? plan(best - 1, search) : skip
  }
  switch (baseDesign(id)) {
    case 'kati_jones':
      if (a.abilityMode === 'load') return n < 9 ? plan(need ? 5.6 : 2, economy) : skip
      return n >= 6 || n >= 3 && r.credits < 2 ? plan(need ? 8 : 2.5, economy) : skip
    case 'professional_contacts': return plan(refill ? 7 : need ? 3.6 : 0, economy)
    case 'mr_li': case 'blockade_runner': return refill ? plan(5, search) : skip
    case 'aaron_marron': return r.tags || refill ? plan(15, search) : skip
    case 'cache': return virus ? plan(15, economy) : skip
    case 'all_nighter': case 'upya': return plan(9, setupReason)
    case 'zer0': return refill && r.deck >= 2 && r.hand.length > 0 ? plan(6, search) : skip
    case 'clan_vengeance': return counters(f, 'power') >= 3 && v.corp.hand.length >= 3 ? plan(8, search) : skip
    case 'hemorrhage': return v.corp.hand.length ? plan(4.6, search) : skip
    case 'minds_eye': return plan(6.8, pressure)
    case 'trope': return r.deck < 4 && counters(f, 'power') >= 3 ? plan(8, search) : skip
    case 'assimilator': return v.rig.some(t => t.facedown && t.id && spec(t).type !== 'event') ? plan(6, search) : skip
    case 'the_supplier': case 'personal_workshop':
      if (!click || f.hosted?.length) return skip
      return r.hand.some(t => ['hardware', baseDesign(id) === 'the_supplier' ? 'resource' : 'program'].includes(spec(t)?.type) &&
        (spec(t).cost ?? 0) >= 2 && !has(v.rig, t.id!)) ? plan(7.5, setupReason) : skip
    case 'data_dealer': return skip
    case 'fall_guy': return designCount(v.decklist, 'data_leak_reversal') ? skip : plan(5, economy)
    case 'gorman_drip_v1': case 'consume': case 'technical_writer': case 'bankroll':
      return n + virus * (id === 'consume' ? 2 : 1) >= 4 && need ? plan(7, economy) : skip
    case 'crypsis': return click && !virus ? plan(6.3, search) : skip
    case 'rook': case 'bishop': case 'pawn': case 'knight':
      return click && v.rig.includes(f) ? plan(7, search) : skip
    case 'spy_camera':
      return a.abilityMode === 'look-rd' && r.clicks && v.corp.deck &&
        (!x.rd?.[0] || has(v.rig, 'tech_trader')) ? plan(9, 'Look at the top card of R&D') : skip
    case 'djinn': return stackTutor(x, 'virus')
    case 'clone_chip': return r.discard.some(t => spec(t)?.type === 'program' && tutorValue(x, t.id!) >= 6 &&
        (spec(t).cost ?? 0) <= r.credits) ? plan(6.5, search) : skip
    case 'street_peddler': return f.hosted?.some(t => t.id && spec(t).type !== 'event' &&
      (spec(t).cost ?? 0) <= r.credits + 1 && tutorValue(x, t.id) >= 3) ? plan(7, search) : skip
    case 'gravedigger': case 'data_leak_reversal': return v.corp.deck ? plan(v.corp.deck <= r.clicks ? 40 : 6.1,
      'A single successful breach lets you check every card in Archives.') : skip
    case 'keyhole': case 'sneakdoor_beta': return bestRun(x, id, a.runTargets)
    case 'armitage_codebusting': case 'magnum_opus': case 'tri_maf_contact':
    case 'liberated_account': return plan(need ? (baseDesign(id) === 'liberated_account' ? 7.8 : 5.6) : 1, economy)
  }
  if (a.runTargets?.length) return bestRun(x, id, a.runTargets)
  if (a.terms?.creditGain && a.singleClick) return plan(need ? 5.1 : 1, economy)
}

// The bank at success bounds both denial and income. These credits
// cannot fund the trip in, or contribute to an ordinary steal.
export function drainPayoff(x: Context, via: string, bank: number, hand: number, clicks: number, offer = bank): Plan {
  const fx = cardHints[via]?.breachDrain
  if (!fx) return skip
  const amount = Math.min(fx.limit, bank, offer)
  if (amount <= 0) return skip
  const tags = has(x.v.rig, 'paparazzi') || x.runnerStyle().tags ? 0 : fx.tags ?? 0
  if (clicks < tags && (!x.opponent?.list || lethalTagOperation(x, hand, bank - amount + 2, tags))) return skip
  // Clearing each tag costs two credits and a click. As for other run
  // income, additional credits have diminishing value.
  const income = fx.gain * amount
  const value = amount * 1.1 + 0.7 * Math.min(3, income) + income * 0.65 - tags * (clicks >= tags ? 2.5 : 3.5)
  const delay = delayScore(x, bank, bank - amount)
  return value + delay.score > 0 ? { ...plan(value + delay.score, economy), window: delay.window } : skip
}

// Vamp spends our own bank. Empty theirs only with enough left to
// remove the tag and run against defenses they can no longer rez.
function vampValue(x: Context, clicks: number) {
  const { runner, corp, servers } = x.v
  if (clicks < 2 || corp.credits < 3 || runner.credits < corp.credits + 5) return -2
  return corp.identity.id === 'cerebral_imaging_infinite_frontiers' ||
    servers.some(s => s.id !== 'hq' && s.ice.some(t => !t.rezzed) &&
      (s.id === 'rd' || remote(s) && s.root.length)) ? 5 : -2
}

export function historicalIncome(x: Context, s: Server) {
  const step = centralStep(x, s)
  let n = step === 1 ? 2 : 0
  if (!x.m.reached?.hq && s.id === 'hq' && !x.v.runner.identity.suppressed)
    n += cardHints[x.v.runner.identity.id!]?.firstHQIncome ?? 0
  for (const f of x.v.rig) {
    if (f.suppressed || f.facedown) continue
    if (f.id === 'temujin_contract' && x.m.marks?.[f.uid] === s.id) n += Math.min(4, counters(f, 'credit'))
    n += cardHints[f.id!]?.runIncome?.success ?? 0
  }
  return n
}

export function historicalRun(x: Context, s: Server, via: string, repeat: boolean, extra = 0) {
  const { v } = x
  let bonus = runEventBonus(x, s, via, extra)
  if (!v.corp.identity.suppressed && !v.successfulRun && !x.m.success)
    bonus += cardHints[v.corp.identity.id!]?.advanceIfNoSuccess ?? 0
  const runner = v.runner.identity.suppressed ? undefined : cardHints[v.runner.identity.id!]
  if (runner?.firstHQExpose && s.id === 'hq' && !x.m.reached?.hq && x.roots.some(t => !t.id && !t.seenId))
    bonus += 0.9
  if (runner?.firstCentralCorpDraw && !remote(s) && v.corp.deck <= runner.firstCentralCorpDraw &&
      !['rd', 'hq', 'archives'].some(id => x.m.reached?.[id])) bonus += 12
  if (runner?.trashFirstOperationAccess && !v.successfulRun && !cardHints[via]?.skipsCentralAccess &&
      (s.id === 'rd' || s.id === 'hq')) bonus += 0.5
  if (!repeat && !via && v.runner.hand.some(t => cardHints[t.id!]?.replaceWithInstall?.server === s.id))
    bonus += 1.5
  if (!x.m.reached?.hq && s.id === 'hq' && v.corp.deck)
    for (const t of v.rig)
      if (!t.suppressed && !t.facedown) bonus += (cardHints[t.id!]?.firstHQMill ?? 0) * 1.6
  if (!remote(s)) {
    if (!v.runner.identity.suppressed && cardHints[v.runner.identity.id!]?.centralSabotage &&
        v.runner.identity.hosted?.length) bonus += counters(v.runner.identity, 'virus') >= 3 ? 2 : 0.9
    if (s.id === 'rd' && v.rig.some(t => !t.suppressed && !t.facedown &&
        (cardHints[t.id!]?.peekAfterRD ?? 0) > counters(t, 'virus'))) bonus += 1.4
    if (centralStep(x, s) > 1) bonus += 1
    if (s.id === 'rd' && v.rig.some(t => !t.facedown && !t.suppressed &&
        (cardHints[t.id!]?.trashFirstRD || cardHints[t.id!]?.bottomAccess))) bonus += 1.5
  }
  if (s.id === 'rd' && has(v.rig, 'medium')) bonus += repeat ? 2.7 : 2
  if (s.id === 'hq' && hasDesign(v.rig, 'nerve_agent')) bonus += 1.6
  if (s.id === 'hq' && v.corp.credits)
    bonus += 1.2 * Math.min(v.corp.credits, v.rig.reduce((sum, t) =>
      sum + (t.suppressed || t.facedown ? 0 : cardHints[t.id!]?.drainHQ ?? 0), 0))
  if (!remote(s) && has(v.rig, 'datasucker')) bonus += 0.55
  if (!remote(s) && !x.m.success && has(v.runner.hand, 'data_leak_reversal') &&
      !hasDesign(v.rig, 'data_leak_reversal')) bonus += 3
  if (s.id === 'archives' && !repeat && !x.m.runs?.archives && v.choices?.some(t => t.id === 'security_testing' && t.server === s.id)) bonus += 4.8
  const hint = cardHints[via]
  if (hint?.replaceBreach === 'creditsForDrain') return bonus + vampValue(x, runClicks(v, via))
  if (hint?.replaceBreach === 'freeHeapProgram') return bonus + (v.runner.discard.some(f => spec(f)?.type === 'program' &&
    tutorValue(x, f.id!) >= 5) ? 7 : -1)
  if (hint?.rdTop === 'order' && hint.runLane === 'rd')
    return bonus + (x.opponent?.list ? 0 : runClicks(v, via) && v.corp.deck >= 3 ? 3.5 : -1)
  switch (baseDesign(via)) {
    // Keep the Corp's ice facedown for subsequent copies. Where no
    // layer can rez, a basic run saves a card and a credit.
    case blackmail:
      if (s.ice.filter(f => !f.rezzed).length <= (cardHints[via]?.maxIceRezzes ?? 0)) return bonus - 6
      if (!v.corp.credits) return bonus
      return bonus + (remote(s) ? 3.2 : 1.9)
    case 'dirty_laundry': return bonus + 5
    case 'high_stakes_job': case 'hot_pursuit': return bonus + 7
    case 'early_bird': case 'marathon': case 'mobius': return bonus + 2
    case 'stimhack': return bonus - 2
    case 'mad_dash': return bonus + (s.root.some(isAgenda) ? 5 : v.runner.hand.length <= 2 ? -10 : 0)
    case 'keyhole': return bonus + (v.corp.deck >= 3 ? 2.6 : 0)
    case 'divide_and_conquer': return bonus + 8
    case 'feint': return bonus - 5
    case 'singularity': return bonus + (s.root.length > 1 ? 4 : -4)
    case 'exploratory_romp': return bonus + (s.root.some(t => counters(t) > 1) ? -4 : -18)
    case 'run_amok': case 'leave_no_trace': return bonus + (s.ice.some(t => !t.rezzed) ? 2.5 : -1)
    default: return bonus
  }
}

export function historicalChoice(x: Context, a: Action, design: string, id: string, f?: Face): Plan | undefined {
  const effect = eventChoice(x, a, design, id, f)
  if (effect) return effect
  const { v } = x, r = v.runner, mode = a.mode
  if (cardHints[design]?.breachDrain && v.run && v.actions.some(t => t.amountOffer?.replaces)) {
    if (typeof mode === 'number') return drainPayoff(x, design, v.corp.credits, r.hand.length, r.clicks, mode)
    const site = x.server(v.run.server)!
    const budget = { hand: r.hand.length, clicks: r.clicks, credits: r.credits, runCredits: v.run.credits ?? 0, afterRun: 0 }
    const known = centralPrizes(x, site, design, budget)
    const width = Math.min(v.corp.hand.length, accessWidth(x, site, design, budget))
    const value = width ? 3.65 + 1.45 * (width - 1) +
      (known?.score ?? closingValue(x, site, design, budget) + 24 * Math.max(0, hqDensity(x, budget) - 0.25)) : 0
    return plan(Math.max(0, value), known?.reason ?? 'HQ can hold agendas the Corp cannot safely install.')
  }
  const source = baseDesign(design)
  if (!historicalIds.has(source)) return
  if (source === 'infiltration' && a.kind === 'choice' && !v.funding)
    return plan(v.actions.indexOf(a) === 0 ? 9 : 0, economy)
  if ((cardHints[design]?.removeIce === 'forceRez' || source === 'social_engineering') && f && a.kind === 'select') {
    const site = v.servers.find(s => s.ice.includes(f))
    if (site) return plan((site.root.some(isAgenda) ? 12 : site.id === 'rd' || site.id === 'hq' ? 8 : 4) -
      Math.min(site.ice.length, 3), 'Use the optional effect this card offers.')
  }
  if (cardHints[design]?.replaceBreach === 'creditsForDrain' && typeof mode === 'number')
    return mode === v.corp.credits ? plan(vampValue(x, r.clicks), msg('Corp loses {0} credits', mode)) : skip
  if (source === 'leela_patel_trained_pragmatist' && a.kind === 'select' && f) {
    const hq = x.server('hq')!
    if (hq.ice.length === 1 && hq.ice[0] === f &&
        (has(r.hand, 'account_siphon') || has(r.hand, 'legwork'))) return plan(12, 'Run HQ')
  }
  if (source === 'rook' && a.kind === 'select' && f) {
    const site = v.servers.find(s => s.ice.includes(f))
    if (site) {
      const central = site.id === 'hq' ? (has(r.hand, 'account_siphon') || has(r.hand, 'legwork') ? 4 : 2)
        : site.id === 'rd' ? 3 : remote(site) && site.root.length ? 2 : 0
      return plan(central + 3 * site.ice.filter(t => !t.rezzed).length, search)
    }
  }
  if (typeof mode === 'number') {
    if (source === 'medium' || source === 'nerve_agent') return plan(extraVirusAccess(x, source, mode) + 1, pressure)
    if (source === 'bank_job') {
      const site = x.server(v.run?.server)
      return site?.root.some(t => isAgenda(t) || (!t.id && counters(t))) ? skip : plan(mode, economy)
    }
  }
  if (source === 'quest_completed' && f) return plan(isAgenda(f) ? 20 : !f.id ? 7 + counters(f) : 1, search)
  const boost = source && cardHints[source]?.chooseBreakerStrength
  if (boost && f && classes[id]) {
    const site = x.server(v.run?.server)
    if (site) return plan(1 + strengthValue(x, f, site, boost, v.runSource?.id ?? ''), search)
  }
  if (source === 'the_turning_wheel') return plan(v.run?.server === mode ? 8 : 0, pressure)
  if (source === 'deuces_wild')
    return plan(mode === 'tag' && r.tags ? 9 : mode === 'gain' ? 8 : mode === 'draw' && r.deck ? 7 : 0, economy)
  if (source === 'temujin_contract' || source === 'security_testing') {
    const site = typeof mode === 'string' && x.server(mode)
    if (!site) return
    const cost = site.ice.reduce((n, ice) => n + (ice.rezzed ? price(x, ice, site) : 2), 0)
    if (source === 'security_testing') return site.id === 'archives' && cost < 2 &&
      !v.corp.discard.some(isAgenda) ? plan(6, economy) : skip
    return plan(8 - Math.min(9, cost) + (remote(site) ? -4 : site.id === 'archives' ? 0 : 1), economy)
  }
  if (source === 'aesops_pawnshop' && a.card && f) {
    const spent = f.facedown || id === 'cache' && !counters(f, 'virus') ||
      id === 'imp' && !counters(f, 'virus') || id === 'daily_casts' && counters(f, 'credit') <= 2 ||
      baseDesign(id).startsWith('cerberus_') && !counters(f, 'power')
    return spent && !f.hosted?.length ? plan(8, economy) : skip
  }
  if ((source === 'keyhole' || source === 'indexing') && cards[id]?.side === 'corp') {
    if (cards[id].type === 'agenda') return plan(10 + stealValue(id, source === 'keyhole'), pressure)
    return plan(source === 'keyhole' && cards[id].type === 'operation' ? 4 : 1, pressure)
  }
  if (source === 'deja_vu' && baseDesign(id) === blackmail) {
    const replay = recoverBlackmail(x, false)
    if (replay.score >= 6) return replay
  }
  const recovery = cardHints[design]?.heapEvent, reset = cardHints[id]?.resetStack
  if (a.kind === 'select' && x.skirmish && recovery && reset && resetPriority(x))
    return plan(16 - (reset.remove ?? 0) / 100, 'Recycle the heap before running out of cards.')
  if (recovery && 'replayClicks' in recovery && cards[id]?.type === 'event')
    return plan(replayValue(x, id, r.clicks), search)
  // Older pickers expose the prints in a search without an explicit
  // install/recover purpose. Only rank the candidates the seat can see.
  if (a.kind === 'select' && cards[id]?.side === 'runner' && !a.pickPurpose &&
      ['special_order', 'djinn', 'deja_vu', 'hostage', 'express_delivery', 'logos',
        'tyson_observatory', 'district_99', 'levy_advanced_research_lab'].includes(source))
    return plan(tutorValue(x, id), search)
  if ((source === 'personal_workshop' || source === 'the_supplier') && a.kind === 'select' && f &&
      !a.pickPurpose && r.hand.includes(f)) return plan(installValue(x, id), setupReason)
  if (source === 'knight' || source === 'parasite' || source === 'emergency_shutdown') {
    const site = v.servers.find(s => s.ice.some(t => t.uid === a.card))
    if (!site || !f) return
    if (source === 'parasite' && cardHints[f.id!]?.untrashable && !iceBlank(f)) return skip
    const tax = f.rezzed ? Math.min(6, price(x, f, site)) : 1
    const adjustment = source === 'parasite' ? -strength(f) * 1.1 - (has(f.hosted ?? [], source) ? 10 : 0)
      : source === 'emergency_shutdown' ? (spec(f)?.cost ?? 0) : strength(f) > 7 ? -10 : 0
    return plan(6 + tax + adjustment, 'Put the tool on the ice that would otherwise stop this run.')
  }
}
