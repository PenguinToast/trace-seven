import { baseDesign } from '../../reboot.ts'
import { extraVirusAccess, resetPriority, resetStack } from './grinder.ts'
import { cards, historicalIds } from '../../catalog.ts'
import { msg } from '../../engine/messages.ts'
import { cardHints } from '../../registry.ts'
import { runnerTraits } from '../traits.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { classes, price, supports } from '../encounters.ts'
import { remainingDeck } from '../remaining.ts'
import { costlySteal, stealGrip } from '../historicalDamage.ts'
import { counters, has, iceBlank, isAgenda, plan, type Plan, remote, skip, spec, stealValue, strength } from '../shared.ts'
import { breakerValue, installValue, moneyGoal, setupReason } from './cards.ts'
import { bestRun } from './runs.ts'
import { lethalTagOperation, runClicks, stealFee } from './targets.ts'

const economy = 'Fund the next install or run with fewer clicks.'
const search = 'Prefer useful tools and breakers for the ice already on the table.'
const pressure = 'Several accesses in one breach improve your chance of finding an agenda.'

export const stacks = new Set(['r_d_interface', 'hq_interface', 'prepaid_voicepad', 'underworld_contact',
  'data_folding', 'cache', 'technical_writer', 'fall_guy', 'wireless_net_pavilion', 'parasite', 'tech_trader'])

export function lethalInstall(x: Context, design: string, fromGrip: boolean) {
  const id = baseDesign(design)
  const damage = id === 'net_ready_eyes' || id === 'titanium_ribs' ? 2 : id === 'respirocytes' ? 1 : 0
  return damage > 0 && damage > x.v.runner.hand.length - Number(fromGrip) &&
    !x.v.rig.some(t => !t.suppressed && (t.id === 'chrome_parlor' || t.id === 'paparazzi'))
}

export function historicalRig(x: Context, id: string) {
  const { v } = x, r = v.runner
  const facing = (...ids: string[]) => ids.some(key => x.opponent?.list?.[key] || x.opponent?.seen[key])
  if (cardHints[id]?.hostInsteadOfSteal) {
    const costly = Object.keys(x.opponent?.list ?? x.opponent?.seen ?? {}).some(costlySteal) ||
      v.servers.some(s => stealFee(x, 0, s) || stealGrip('', s))
    return costly ? 8.6 : 4
  }
  switch (baseDesign(id)) {
    case 'r_d_interface': case 'hq_interface': case 'medium': case 'nerve_agent':
    case 'sneakdoor_beta': case 'the_turning_wheel': case 'keyhole': case 'gang_sign': return 7.7
    case 'datasucker': case 'ice_carver': case 'net_ready_eyes': case 'sifr':
    case 'desperado': case 'temujin_contract': return 8.2
    case 'xanadu': return v.corp.credits <= 8 && v.corp.points < 4 ? 7 : 3
    case 'rook': return v.servers.some(s => s.ice.some(t => !t.rezzed)) ? 5.8 : 1
    case 'lamprey': {
      const hq = x.server('hq')
      return hq?.ice.every(t => !t.rezzed || price(x, t, hq) <= 1) ? 6.4 : 2
    }
    case 'tech_trader': return r.identity.id === 'armand_geist_walker_tech_lord' ? 8.8 : 4
    case 'spy_camera': return has(v.rig, 'tech_trader') ? 7.1 : 4
    case 'parasite': return v.servers.some(s => s.ice.some(f => f.rezzed &&
      !has(f.hosted ?? [], id))) ? 7.5 : -1
    case 'clot': return x.opponent?.list && facing('biotic_labor', 'sansan_city_grid', 'astroscript_pilot_program') ? 8 : 5
    case 'plascrete_carapace': return facing('boom', 'scorched_earth', 'punitive_counterstrike', 'end_of_the_line') ? 8.4 : x.opponent?.list ? 0 : 4
    case 'prepaid_voicepad': return r.deck >= 8 ? 8.1 : 2
    case 'data_folding': return (r.maxMemory ?? 4) - (r.memory ?? 0) >= 2 ? 7 : 2
    case 'adjusted_chronotype': return has(v.rig, 'wyldside') ? 9 : 4
    case 'wyldside': case 'earthrise_hotel': return r.deck > 4 ? 7.2 : -1
    case 'the_black_file': return v.corp.points >= v.corp.goal - 2 ? 9 : -1
    case 'theophilius_bagbiter': return -5
    case 'data_leak_reversal': return has(v.rig, 'paparazzi') || r.tags ? 9 : v.decklist?.paparazzi ? 7.5 : 3
    case 'wireless_net_pavilion': case 'fall_guy': case 'joshua_b':
      return v.decklist?.data_leak_reversal ? 7.8 : 3.5
    case 'paparazzi': return has(v.rig, 'data_leak_reversal') || has(r.hand, 'data_leak_reversal') ? 8 : 2
    case 'the_supplier': case 'personal_workshop': case 'clone_chip': case 'same_old_thing': case 'street_peddler': case 'aesops_pawnshop':
    case 'hyperdriver': case 'd4v1d': case 'imp': case 'cache': case 'aumakua':
    case 'aaron_marron': case 'technical_writer': case 'turntable': return 6.5
  }
  // Demand for extra MU depends on the programs actually waiting
  // in grip. Printed bonuses are estimates, never proof of eligibility.
  if (!historicalIds.has(baseDesign(id))) return
  const q = cards[id]
  if (q.type === 'hardware' && runnerTraits.historicalMemory.has(id) &&
      r.hand.some(t => (spec(t)?.memory ?? 0) > (r.maxMemory ?? 4) - (r.memory ?? 0))) return 7.1
  if (!q.subtypes.includes('console') && runnerTraits.historicalRecurring.has(id)) return 5.6
  if (q.subtypes.includes('virus') &&
      baseDesign(r.identity.id!) === 'noise_hacker_extraordinaire') return 5.4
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
  if (!historicalIds.has(baseDesign(id))) return
  const { v } = x, r = v.runner
  const draw = cardHints[id]?.refill?.draw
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
    case 'lawyer_up': return plan(r.tags ? 15 : r.deck >= 3 && r.hand.length < r.handSize ? 5 : 0, setupReason)
    case 'amped_up': return plan(r.handSize > 3 && r.hand.length >= 3 ? 7.2 : 0,
      'Exchange damage for extra actions.')
    case 'hostage': return stackTutor(x, 'connection')
    case 'special_order': return stackTutor(x, 'icebreaker')
    case 'test_run': return r.clicks > 1 && (r.deck || r.discard.some(f => spec(f)?.type === 'program')) ? plan(6.8, search) : skip
    case 'modded': case 'career_fair':
      return r.hand.some(f => (baseDesign(id) === 'modded' ? ['hardware', 'program'] : ['resource']).includes(spec(f)?.type) &&
        (spec(f).cost ?? 0) >= 2 && (spec(f).cost ?? 0) <= r.credits + 3 && !has(v.rig, f.id!))
        ? plan(8.4, 'Install a tool at a discount.') : skip
    case 'deja_vu': {
      const replay = recoverBlackmail(x, true)
      if (replay.score >= 6) return replay
      return r.discard.some(f => f.id !== id && tutorValue(x, f.id!) >= 6) ? plan(5.9, search) : skip
    }
    case 'inject': case 'express_delivery': case 'making_an_entrance': case 'frantic_coding':
      return plan(r.deck >= 3 ? 5.4 : 0, search)
    case 'employee_strike': case 'rumor_mill': case 'mining_accident': case 'en_passant':
    case 'emergency_shutdown': return plan(7.2, 'Use the optional effect this card offers.')
    case 'frame_job': return skip
  }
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
  if (!has(r.discard, blackmail) || has(r.hand, blackmail) || !publicity(x)) return skip
  const runner = { ...r, credits: r.credits - (before ? cards.deja_vu.cost! : 0),
    clicks: r.clicks - Number(before), hand: [...r.hand] }
  if (runner.clicks < 1 || runner.credits < cards.blackmail.cost!) return skip
  if (before) {
    const payment = runner.hand.findIndex(t => t.id === 'deja_vu')
    if (payment < 0) return skip
    runner.hand.splice(payment, 1)
  }
  runner.hand.push({ id: blackmail, uid: '' })
  const sites = v.servers.filter(s => concealed(s) && (!before || v.actions.some(a => a.kind === 'run' && a.server === s.id)))
  const route = bestRun({ ...x, v: { ...v, runner, phase: 'action' } }, blackmail, sites.map(s => s.id))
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
    case 'fall_guy': return v.decklist?.data_leak_reversal ? skip : plan(5, economy)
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
    case 'hades_shard': return v.corp.discard.some(isAgenda) || v.corp.discard.filter(t => !t.id).length >= 4
      ? plan(9, 'Check Archives.') : skip
    case 'keyhole': case 'sneakdoor_beta': return bestRun(x, id, a.runTargets)
    case 'armitage_codebusting': case 'magnum_opus': case 'tri_maf_contact':
    case 'liberated_account': return plan(need ? (baseDesign(id) === 'liberated_account' ? 7.8 : 5.6) : 1, economy)
  }
  if (a.runTargets?.length) return bestRun(x, id, a.runTargets)
  if (a.terms?.creditGain && a.singleClick) return plan(need ? 5.1 : 1, economy)
}

function siphonValue(x: Context, amount: number, clicks: number) {
  const { v } = x, r = v.runner
  const tagged = has(v.rig, 'paparazzi') || x.runnerStyle().tags
  if (amount < 2 || !tagged && clicks < 2 && (!x.opponent?.list ||
      lethalTagOperation(x, r.hand.length, v.corp.credits - amount + 2))) return -2
  return amount * 2.2 - (tagged ? 0 : clicks >= 2 ? 5 : 7)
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
  let n = 0
  if (!x.m.reached?.hq && s.id === 'hq' && !x.v.runner.identity.suppressed &&
      x.v.runner.identity.id === 'gabriel_santiago_consummate_professional') n += 2
  for (const f of x.v.rig) {
    if (f.suppressed || f.facedown) continue
    if (f.id === 'temujin_contract' && x.m.marks?.[f.uid] === s.id) n += Math.min(4, counters(f, 'credit'))
    if (baseDesign(f.id!) === 'desperado') n++
  }
  return n
}

export function historicalRun(x: Context, s: Server, via: string, repeat: boolean) {
  const { v } = x
  let bonus = 0
  if (s.id === 'rd' && has(v.rig, 'medium')) bonus += repeat ? 2.7 : 2
  if (s.id === 'hq' && has(v.rig, 'nerve_agent')) bonus += 1.6
  if (s.id === 'hq' && v.corp.credits && has(v.rig, 'lamprey')) bonus += 1.2
  if (!remote(s) && has(v.rig, 'datasucker')) bonus += 0.55
  if (!remote(s) && !x.m.success && has(v.runner.hand, 'data_leak_reversal') &&
      !has(v.rig, 'data_leak_reversal')) bonus += 3
  if (s.id === 'archives' && !repeat && !x.m.runs?.archives && v.choices?.some(t => t.id === 'security_testing' && t.server === s.id)) bonus += 4.8
  switch (baseDesign(via)) {
    // Keep the Corp's ice facedown for subsequent copies. Where no
    // layer can rez, a basic run saves a card and a credit.
    case blackmail:
      if (!concealed(s) || via === 'reboot_blackmail' && s.ice.filter(f => !f.rezzed).length < 2) return bonus - 6
      if (!v.corp.credits) return bonus
      return bonus + (remote(s) ? 3.2 : 1.9)
    case 'account_siphon': return bonus + siphonValue(x, Math.min(v.corp.credits, 5), runClicks(v, via))
    case 'vamp': return bonus + vampValue(x, runClicks(v, via))
    case 'diversion_of_funds': return bonus + Math.min(5, v.corp.credits) * 1.6 - 2
    case 'dirty_laundry': return bonus + 5
    case 'high_stakes_job': case 'hot_pursuit': return bonus + 7
    case 'early_bird': case 'marathon': case 'mobius': case 'demolition_run': return bonus + 2
    case 'stimhack': return bonus - 2
    case 'mad_dash': return bonus + (s.root.some(isAgenda) ? 5 : v.runner.hand.length <= 2 ? -10 : 0)
    case 'keyhole': return bonus + (v.corp.deck >= 3 ? 2.6 : 0)
    case 'indexing': return bonus + (runClicks(v, via) && v.corp.deck >= 3 ? 3.5 : -1)
    case 'divide_and_conquer': return bonus + 8
    case 'retrieval_run': return bonus + (v.runner.discard.some(f => spec(f)?.type === 'program' &&
      tutorValue(x, f.id!) >= 5) ? 7 : -1)
    case 'feint': case 'singularity': return -15
    case 'forked': case 'knifed': case 'spooned':
      return bonus + (s.ice.some(t => spec(t)?.subtypes.includes(via === 'forked' ? 'sentry' : via === 'knifed' ? 'barrier' : 'code gate')) ? 4 : -1)
    case 'run_amok': case 'leave_no_trace': return bonus + (s.ice.some(t => !t.rezzed) ? 2.5 : -1)
    default: return bonus
  }
}

export function historicalChoice(x: Context, a: Action, design: string, id: string, f?: Face): Plan | undefined {
  const source = baseDesign(design)
  if (!historicalIds.has(source)) return
  const { v } = x, r = v.runner, mode = a.mode
  if (source === 'vamp' && typeof mode === 'number')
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
    if (source === 'account_siphon') return plan(siphonValue(x, mode, r.clicks), economy)
    if (source === 'diversion_of_funds') return mode > 0 ? plan(2 * mode, economy) : skip
    if (source === 'bank_job') {
      const site = x.server(v.run?.server)
      return site?.root.some(t => isAgenda(t) || (!t.id && counters(t))) ? skip : plan(mode, economy)
    }
  }
  if (source === 'quest_completed' && f) return plan(isAgenda(f) ? 20 : !f.id ? 7 + counters(f) : 1, search)
  if (source === 'net_ready_eyes' && f && classes[id]) {
    const site = x.server(v.run?.server)
    const fits = site?.ice.some(t => t.rezzed && supports(id, t) && strength(t) > strength(f))
    return plan(fits ? 9 : 1, search)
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
  if (source === 'deja_vu' && id === blackmail) {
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
      ['special_order', 'djinn', 'deja_vu', 'hostage', 'express_delivery', 'logos', 'replicator',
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
