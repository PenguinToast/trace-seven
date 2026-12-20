import { baseDesign } from '../../reboot.ts'
import { historicalIds } from '../../catalog.ts'
import { accessDamage } from '../runner/targets.ts'
import { assetTriggers, cardHints } from '../../registry.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { counters, has, isAgenda, left, plan, type Plan, remote, skip, spec } from '../shared.ts'
import { corpTraits } from '../traits.ts'
import { iceFee } from '../encounters.ts'
import { overadvancePoints } from './scoring.ts'
import { spendsLastTurns } from './drawCount.ts'
import { acceleration, damage, economy } from './tactics.ts'

const protect = 'Keep agendas out of vulnerable servers and Archives.'
const search = 'Retrieve the card most useful for your next score.'
const defend = 'Protect the server that benefits most.'
const safeDraw = (x: Context, n: number) => x.v.corp.deck > n && !spendsLastTurns(x, n)
const cash = (x: Context, net: number) => net < 2 ? skip :
  plan((x.v.corp.credits < 12 ? 7 : 3.4) + Math.min(net, 8) * 0.3, economy)
const surplus = (x: Context) => x.v.corp.hand.filter(isAgenda).length >= 2
const recycle = (x: Context) => x.v.corp.discard.some(isAgenda) || x.v.corp.deck < 4 && x.v.corp.discard.length > 0
const ice = (x: Context) => x.v.servers.flatMap(s => s.ice)
const freeRez = (f: Face) => f.rezzed ? 0 : spec(f)?.cost ?? 0
const points = (f: Face) => spec(f)?.points ?? 0

const shutdownCost = (x: Context) => Math.min(Infinity, ...x.v.rig.filter(t =>
  spec(t)?.type === 'program' || spec(t)?.type === 'hardware').map(t => spec(t).cost ?? 0))
const purgeTarget = (x: Context) => x.v.rig.some(t => counters(t, 'virus') >= 2 ||
  t.id === 'clot' && !t.suppressed && (x.roots.some(isAgenda) || x.v.corp.hand.some(isAgenda)))

function mushinTarget(f: Face) {
  if (['project_junebug', 'ronin', 'cerebral_overwriter', 'grndl_refinery', 'plan_b'].includes(baseDesign(f.id!))) return 8
  // The fresh server has no ice. In particular, The Future Perfect
  // loses its psi protection once installed.
  return 0
}

// The legal play already encodes play restrictions. Estimate payouts on
// this board, counting HQ after the operation leaves and terminal clicks.
export function historicalOperation(x: Context, f: Face, installed?: Face): Plan | undefined {
  const id = baseDesign(f.id!)
  if (!historicalIds.has(id)) return
  const { corp: c, runner: r, servers, rig } = x.v
  const { subtypes, cost } = spec(f)
  if (subtypes.includes('terminal') && c.clicks > 1) return skip
  if (subtypes.includes('current'))
    return c.other.some(t => t.otherZone !== 'removed' && spec(t)?.subtypes.includes('current')) ? skip : plan(6.4, defend)
  const hint = cardHints[f.id!]
  const { credits: gain, draw: draws } = hint?.refill ?? {}
  if (draws && !safeDraw(x, draws)) return skip
  switch (id) {
    // These payouts have side effects, so don't offer them as plain
    // funding to the multi-action resource planner.
    case 'medical_research_fundraiser': return cash(x, 8 - (cost ?? 0))
    case 'too_big_to_fail': return cash(x, 7 - (cost ?? 0))
    case 'sweeps_week': return cash(x, r.hand.length - 1)
    case 'celebrity_gift': return cash(x, Math.min(5, c.hand.length - 1) * 2 - 3)
    case 'diversified_portfolio': return cash(x, servers.filter(s => remote(s) && s.root.length).length - 1)
    case 'peak_efficiency': return cash(x, ice(x).filter(t => t.rezzed).length - 1)
    case 'stock_buy_back': return cash(x, r.scored.length * 3 - 1)
    case 'commercialization': return cash(x, Math.max(0, ...ice(x).map(t => counters(t))))
    case 'mass_commercialization': return cash(x, 2 * [...x.roots, ...ice(x)].filter(t => counters(t)).length)
    case 'subliminal_messaging': return plan(10, economy)
    case 'market_forces':
    case 'economic_warfare': return r.credits >= 4 ? plan(9, economy) : skip
    case 'attitude_adjustment': return safeDraw(x, 2) && surplus(x) ? plan(10, protect) : skip
    case 'corporate_shuffle': return safeDraw(x, f.id === id ? 5 : 6) && surplus(x) ? plan(10, protect) : skip
    case 'special_report':
    case 'rework': return surplus(x) ? plan(10, protect) : skip
    case 'preemptive_action':
    case 'distract_the_masses':
    case 'genotyping': return recycle(x) ? plan(12, protect) : skip
    case 'exchange_of_information':
      return r.scored.some(t => c.scored.some(p => points(p) < points(t))) ? plan(34, protect) : skip
    case 'mushin_no_shin': return plan(Math.max(0, ...c.hand.map(mushinTarget)), acceleration)
    case 'aggressive_negotiation':
    case 'consulting_visit': return c.deck ? plan(8, search) : skip
    case 'archived_memories':
      return c.discard.some(t => t.id !== f.id) ? plan(recycle(x) ? 12 : 6, search) : skip
    case 'fast_track':
      return !installed && !c.hand.some(isAgenda) && c.deck ? plan(6, search) : skip
    case 'oversight_ai':
    case 'bioroid_efficiency_research':
      return ice(x).some(t => freeRez(t) >= (cost ?? 0) + 3 &&
        (id === 'oversight_ai' || spec(t).subtypes.includes('bioroid'))) ? plan(9, defend) : skip
    case 'shipment_from_mirrormorph':
      return c.hand.filter(t => spec(t).type !== 'operation').length >= 2 ? plan(9, defend) : skip
    case 'shipment_from_sansan':
    case 'shipment_from_kaguya':
    case 'shipment_from_tennin':
      return installed && left(installed) > 0 ? plan(13, acceleration) : skip
    case 'hunter_seeker':
    case 'best_defense':
    case 'observe_and_destroy':
    case 'self_growth_program':
    case 'threat_assessment': return rig.length ? plan(9, defend) : skip
    case 'the_all_seeing_i':
    case 'freelancer':
    case 'financial_collapse': return rig.some(t => spec(t)?.type === 'resource') ? plan(9, defend) : skip
    case 'cyberdex_trial':
      return purgeTarget(x) ? plan(10, defend) : skip
    case 'election_day': return safeDraw(x, f.id === id ? 5 : 6) && c.hand.length <= 3 && !c.hand.some(isAgenda) ? plan(6, search) : skip
    // Both put cards back after drawing three. Hasty also mills one first.
    case 'heritage_committee':
    case 'hasty_relocation':
      return safeDraw(x, f.id === 'hasty_relocation' ? 4 : 3) && c.hand.length <= c.handSize ? plan(6, search) : skip
    // Keep costly accelerators for a funded scoring line. Avoid optional
    // forfeits and uncontrolled trashing without a specific payoff.
    case '24_7_news_cycle':
    case 'game_changer':
    case 'sacrifice':
    case 'success':
    case 'red_planet_couriers': return skip
    case 'hangeki': {
      const after = { ...x, v: { ...x.v, corp: { ...c, credits: c.credits - (cost ?? 0) } } }
      const hit = Math.max(0, ...x.roots.map(t => isAgenda(t) ? 0 : accessDamage(after, t.id!, t)))
      return hit > r.hand.length ? plan(14, damage) : hit >= 2 ? plan(5, damage) : skip
    }
    case 'ad_blitz': return [...c.hand, ...c.discard].some(t => spec(t)?.subtypes.includes('advertisement') &&
      (spec(t).cost ?? 0) < c.credits) ? plan(5, economy) : skip
    case 'accelerated_diagnostics':
      return safeDraw(x, f.id === id ? 3 : 2) && (x.roots.some(t => baseDesign(t.id!) === 'jackson_howard') || has(x.roots, 'spin_doctor') ||
        x.rd?.[0] && spec({ id: x.rd[0], uid: '' })?.type === 'operation') ? plan(5, search) : skip
    case 'back_channels': return cash(x, (f.id === id ? 3 : 4) * Math.max(0, ...x.roots.filter(t => !isAgenda(t)).map(t => counters(t))))
    case 'liquidation':
      return c.credits < 5 && x.roots.filter(t => t.rezzed && spec(t).type === 'asset').length >= 3
        ? plan(7, economy) : skip
    case 'power_shutdown': return shutdownCost(x) <= 2 && safeDraw(x, shutdownCost(x)) ? plan(7, defend) : skip
    case 'reuse': return c.hand.length >= c.handSize + 2 && c.hand.filter(t => !isAgenda(t)).length >= 4
      ? plan(7, economy) : skip
  }
  if (corpTraits.fastAdvance.has(f.id!) || hint?.forfeitReplayScore) return skip
  if (gain) return cash(x, gain - (cost ?? 0) + Number(!!draws && c.hand.length <= c.handSize))
  if (draws) return c.hand.length <= c.handSize ? plan(6, search) : skip
  if (subtypes.includes('condition') && !ice(x).length) return skip
  // An unmodeled operation gets no bonus for the Runner having cards
  // installed. It could just as easily trash the Corp's own cards.
  return plan(2.8 - (cost ?? 0) * 0.25, defend)
}

const serverStops = new Set(['ash_2x3zb9cy', 'caprice_nisei', 'red_herrings', 'strongbox', 'old_hollywood_grid',
  'ben_musashi', 'giordano_memorial_field', 'off_the_grid'])
const needsIce = new Set(['corporate_troubleshooter', 'experiential_data', 'akitaro_watanabe',
  'midori', 'tyrs_hand', 'midway_station_grid', 'will_o_the_wisp', 'satellite_grid', 'the_twins',
  'valley_grid', 'marcus_batty', 'mumbad_city_grid', 'navi_mumbai_city_grid', 'khondi_plaza',
  'mason_bellamy', 'traffic_analyzer', 'helheim_servers', 'fractal_threat_matrix', 'code_replicator'])
const proactive = new Set(['off_the_grid', 'ruhr_valley', 'expo_grid', 'breaker_bay_grid', 'manta_grid',
  'jinja_city_grid', 'bamboo_dome', 'research_station', 'shell_corporation', 'bryan_stinson', 'arella_salvatore',
  'mason_bellamy', 'embolus', 'neotokyo_grid', 'simone_diego', 'bio_vault'])

export function historicalUpgrade(x: Context, s: Server, f: Face) {
  const id = baseDesign(f.id!)
  if (!historicalIds.has(id)) return
  if (spec(f).subtypes.includes('region') && s.root.some(t => spec(t)?.subtypes.includes('region'))) return skip
  if (id === 'sansan_city_grid' || id === 'calibration_testing')
    return remote(s) && !s.root.some(t => spec(t).type === 'asset')
      ? plan(8.1 + 0.2 * s.ice.length, acceleration) : skip
  if (needsIce.has(id))
    return s.ice.length ? plan(3.5 + Math.min(3, s.ice.length) + Number(remote(s)), defend) : skip
  if (id === 'breaker_bay_grid')
    return s.root.some(t => freeRez(t) > 1) ? plan(8, economy) : remote(s) ? plan(2, economy) : skip
  const scoring = remote(s) && (s.ice.length || s.root.some(isAgenda))
  const central = s.id === 'rd' || s.id === 'hq' && x.v.corp.hand.some(isAgenda)
  return plan(serverStops.has(id) && scoring ? 8 : scoring || central ? 5 : 2, defend)
}

const advanceGoals: Record<string, number> = {
  project_junebug: 3, ghost_branch: 2, aggressive_secretary: 2, shattered_remains: 2, ronin: 4, grndl_refinery: 3,
  ngo_front: 2, thomas_haas: 2, bio_vault: 2, gene_splicer: 3, reversed_accounts: 2, contract_killer: 2,
  haas_arcology_ai: 1, plan_b: 3, false_flag: 7,
}

export function historicalAdvance(x: Context, f: Face) {
  const id = baseDesign(f.id!), n = counters(f)
  if (!historicalIds.has(id)) return
  if (n < advanceGoals[id]) {
    if (id === 'ngo_front' || id === 'grndl_refinery') return plan(8, economy)
    if (id === 'ronin' && n === 3 && x.v.runner.hand.length < 3) return plan(16, damage)
    return plan(n ? 4.4 : 6, 'Advance a card that can use the counters.')
  }
  if (spec(f).type === 'ice') {
    if (n < 3 && !f.rezzed) {
      const server = x.v.servers.find(s => s.ice.includes(f))
      const advanced = { ...f, counters: { ...f.counters, advancement: n + 1 } }
      if (iceFee(x, f, server) - iceFee(x, advanced, server) > 1) return plan(6, economy)
    }
    if (n < 2 && (has(x.v.corp.hand, 'trick_of_light') || x.v.corp.credits >= 10))
      return plan(3.6, 'Advance a card that can use the counters.')
  }
}

const starts = new Set(assetTriggers.turnStart)
const ends = new Set(assetTriggers.turnEnd)
const breach = (x: Context) => x.v.window === 'approach-server'

function threatened(x: Context) {
  const s = x.server(x.v.run?.server)
  if (!s) return false
  if (remote(s)) return s.root.some(isAgenda)
  if (s.id === 'archives') return x.v.corp.discard.some(isAgenda)
  if (s.id === 'hq' && !x.v.corp.hand.some(isAgenda)) return false
  return x.v.runner.points + 2 >= x.v.runner.goal || (x.strategy.breach(s)?.hit ?? 0) >= 0.55
}

function saveArchives(x: Context, f: Face) {
  const s = x.server(x.v.run?.server)
  return recycle(x) && (x.v.corp.deck < 3 || x.v.active === 'corp' ||
    breach(x) && (s?.id === 'archives' || s?.root.includes(f)))
}

export function historicalRez(x: Context, f: Face) {
  const id = baseDesign(f.id!)
  if (!historicalIds.has(id)) return
  const { v } = x
  const at = x.server(v.run?.server)?.root.includes(f)
  const type = spec(f).type
  if (type === 'upgrade') {
    if (spec(f).unique && x.roots.some(t => t.rezzed && t.id === f.id)) return skip
    if (id === 'sansan_city_grid' || id === 'calibration_testing') return skip // activated by scoring line
    if (needsIce.has(id) && !v.servers.some(s => s.ice.length && s.root.includes(f))) return skip
    if (id === 'cyberdex_virus_suite' && purgeTarget(x)) return plan(12, defend)
    const target = x.server(v.run?.server)
    if ((id === 'red_herrings' || id === 'strongbox') && target && remote(target) && !target.root.some(isAgenda)) return skip
    if (proactive.has(id)) return plan(5, defend)
    if (at && id === 'caprice_nisei')
      return (v.window === 'approach-ice' && v.run?.position === 1 || v.window === 'initiation' && !v.run?.position)
        ? plan(16, defend) : skip
    if (!at || (serverStops.has(id) && !breach(x))) return skip
    return plan(id === 'akitaro_watanabe' ? 17 : 8, defend)
  }
  if (id === 'melange_mining_corp')
    return v.active === 'corp' && v.phase === 'action' && v.corp.clicks >= 3 && v.corp.credits < 12
      ? plan(v.corp.credits < 6 ? 8 : 4, economy) : skip
  if (id === 'jackson_howard')
    return saveArchives(x, f) || v.active === 'corp' && v.corp.clicks && safeDraw(x, 2) ?
      plan(9, protect) : skip
  if (id === 'ngo_front' || id === 'thomas_haas')
    return counters(f) >= 2 || counters(f) && (at || !v.corp.credits) ? plan(9, economy) : skip
  if (advanceGoals[id] && counters(f) < advanceGoals[id] && id !== 'haas_arcology_ai') return skip
  if (id === 'rashida_jaheem' && !safeDraw(x, 4)) return skip
  if (starts.has(id) || ends.has(id)) return // let the timing policy collect the first payout
  if (id === 'toshiyuki_sakai' || spec(f).subtypes.includes('ambush') || cardHints[f.id!]?.accessDamage) return skip
  if (id === 'ronin' || id === 'contract_killer') return v.active === 'corp' && v.corp.clicks ? plan(11, damage) : skip
  return plan(6, economy)
}

export function historicalAbility(x: Context, a: Action, f: Face) {
  const id = baseDesign(f.id!)
  if (!historicalIds.has(id)) return
  const { v } = x, { corp: c, runner: r } = v
  const power = counters(f, 'power')
  const held = counters(f, 'credit')
  const at = x.server(v.run?.server)?.root.includes(f)
  const own = v.active === 'corp' && v.phase === 'action'
  switch (id) {
    case 'jinteki_biotech_life_imagined': return x.roots.some(t => isAgenda(t) && left(t) >= 3)
      ? plan(30, acceleration) : skip
    case 'nisei_mk_ii':
    case 'bio_vault':
    case 'embolus': return breach(x) && threatened(x) ? plan(18, 'End the run before access.') : skip
    case 'project_atlas':
    case 'project_vitruvius':
      return own && c.clicks && c.hand.length <= c.handSize ? plan(11, search) : skip
    case 'house_of_knives':
    case 'ryon_knight': return v.run ? plan(r.hand.length ? 10 : 80, damage) : skip
    case '15_minutes': return r.scored.includes(f) ? plan(13, protect) : skip
    case 'elective_upgrade':
    case 'firmware_updates':
    case 'timely_public_release':
    case 'advanced_assembly_lines':
    case 'bioroid_work_crew': return own ? plan(9, acceleration) : skip
    case 'government_contracts':
    case 'government_takeover':
    case 'gila_hands_arcology':
    case 'melange_mining_corp':
    case 'capital_investors':
    case 'private_contracts':
      return plan(c.credits < 5 ? 7.5 : c.credits < 14 ? 4 : 1, economy)
    case 'geothermal_fracking': return cash(x, 7)
    case 'high_risk_investment': return cash(x, r.credits)
    case 'escalate_vitriol': return cash(x, r.tags ?? 0)
    case 'marked_accounts': return held <= 1 ? plan(4.3, economy) : skip
    case 'long_term_investment': return held >= 8 ? plan(10, economy) : skip
    case 'shell_corporation':
      return (a.abilityMode === 'withdraw') === (held >= 6) ? plan(c.credits < 12 ? 5 : 1, economy) : skip
    case 'ngo_front': return plan(a.abilityMode === 'two-counters' ? 14 : 10, economy)
    case 'grndl_refinery':
    case 'thomas_haas': return counters(f) ? plan(11, economy) : skip
    case 'estelle_moon':
    case 'alix_t4lb07':
    case 'nasx':
      return (power >= 3 || power && at) && (f.id !== 'estelle_moon' || safeDraw(x, power)) ? plan(10, economy) : skip
    case 'jackson_howard':
      if (a.abilityMode === 'shuffle') return saveArchives(x, f) ? plan(19, protect) : skip
      return safeDraw(x, 2) && (c.hand.length < c.handSize || surplus(x) && c.hand.length <= c.handSize)
        ? plan(surplus(x) ? 9 : 6, search) : skip
    case 'mca_austerity_policy': return plan(a.abilityMode === 'gain-clicks' ? 17 : 7.7, acceleration)
    case 'chief_slee':
    case 'broad_daylight':
    case 'private_security_force':
    case 'ronin':
    case 'contract_killer': {
      const n = f.id === 'chief_slee' ? 5 : id === 'ronin' ? 3 : f.id === 'private_security_force' ? 1 : 2
      return plan(n > r.hand.length ? 80 : n > 1 || c.clicks > r.hand.length ? 8 : 3, damage)
    }
    case 'gene_splicer':
    case 'echo_chamber':
    case 'lady_liberty':
    case 'false_flag':
    case 'domestic_sleepers': return plan(18, acceleration)
    case 'drudge_work': return recycle(x) || surplus(x) ? plan(9, protect) : skip
    case 'whampoa_reclamation': return surplus(x) || recycle(x) && c.hand.length >= 3 ? plan(8, protect) : skip
    case 'levy_university':
    case 'executive_search_firm':
    case 'mumbad_city_hall':
    case 'bamboo_dome': return c.deck > 2 && c.hand.length < c.handSize ? plan(5, search) : skip
    case 'bryan_stinson': return plan(c.credits < 15 ? 10 : 1.2, economy)
    case 'cyberdex_virus_suite': return purgeTarget(x) ? plan(12, defend) : skip
    case 'sensor_net_activation':
    case 'project_wotan':
    case 'project_kusanagi':
    case 'armored_servers':
    case 'marcus_batty':
    case 'keegan_lane': return v.run && !breach(x) ? plan(10, defend) : skip
    case 'reversed_accounts':
    case 'zealous_judge': return plan(6, defend)
  }
  // Never activate an unpriced repeatable ability speculatively. A click
  // and a fresh target make an install, draw or search a bounded play.
  if (!own || !a.clickCost || x.roots.some(isAgenda) || c.hand.length >= c.handSize) return
  const hint = cardHints[f.id!]
  // Shannon has a separate clickless trash ability.
  const draws = f.id === 'shannon_claire' ? 1 : hint?.clickDraw
  if (draws) return safeDraw(x, draws) ? plan(4, search) : skip
  if (hint?.searchToHand?.ability || f.id === 'lily_lockwell')
    return c.deck > 1 ? plan(4, search) : skip
  if (f.id === 'saraswati_mnemonics_endless_exploration' || id === 'worlds_plaza')
    return plan(4, defend)
}

// Removing a resource while tags last can recover a winning condition,
// protect R&D, or strand a hosted agenda. Respect the live trash price.
export function historicalResource(x: Context, f?: Face) {
  if (!f || f.suppressed) return
  if (cardHints[f.id!]?.hostInsteadOfSteal) return plan(f.hosted?.length ? 16 : 6, protect)
  const c = x.v.corp
  switch (baseDesign(f.id!)) {
    case 'the_black_file': return plan(c.points >= c.goal ? 80 : 8, protect)
    case 'data_leak_reversal': return plan(c.deck <= 6 ? 18 : 10, protect)
    case 'the_turning_wheel':
    case 'kati_jones':
    case 'temujin_contract': return plan(c.credits >= 5 ? 8 : 4, defend)
  }
}

// Searches and recovery share a ranking. Projected search menus can
// identify a candidate by print alone, without a persistent card handle.
function tutor(x: Context, f: Face) {
  const c = x.v.corp
  const agenda = c.hand.some(isAgenda) || x.roots.some(isAgenda)
  const id = baseDesign(f.id!)
  if (isAgenda(f)) {
    if (c.discard.includes(f)) return 18
    if (agenda) return 1
    return 10 + points(f) - Math.max(0, left(f) - 3) + Number(id === 'astroscript_pilot_program')
  }
  if (has(c.hand, f.id!) || has(x.roots, f.id!) || id === 'archived_memories') return 1
  if (id === 'biotic_labor' && agenda && c.credits >= (spec(f).cost ?? 0) + 3) return 16
  if (id === 'jackson_howard' && (surplus(x) || recycle(x))) return 14
  if (corpTraits.tagPayoff.has(id) && x.v.runner.tags) return 13
  if (corpTraits.fastAdvance.has(id)) return 8
  if (spec(f).subtypes.includes('transaction') && (spec(f).cost ?? 0) <= c.credits)
    return c.credits < 6 ? 13 : 6
  if (spec(f).type === 'ice') return c.hand.some(t => spec(t).type === 'ice') ? 4 : 7
  return 3
}

export function historicalChoice(x: Context, a: Action, f?: Face) {
  const { v } = x
  const print = v.focus?.id ?? (typeof a.mode === 'number' ? x.m.variableCost : undefined)
  const id = print && baseDesign(print)
  if (!id || !historicalIds.has(id) || a.trigger) return
  if (a.answer !== undefined && id === 'accelerated_beta_test') {
    const rescue = x.roots.some(t => baseDesign(t.id!) === 'jackson_howard') || has(x.roots, 'spin_doctor')
    const safe = safeDraw(x, print === id ? 3 : 2) && (rescue || v.runner.points + 3 < v.runner.goal)
    return plan(a.answer === safe ? 10 : 0, protect)
  }
  if (typeof a.mode === 'number') {
    if (id === 'shi_kyu') {
      // One more than the visible grip forces an unprotected Runner
      // to concede a point. Any larger payment buys the same result.
      const lethal = v.runner.hand.length + 1
      const affordable = Math.max(1, v.corp.credits - (has(v.corp.hand, 'snare') ? 4 : 2))
      const wanted = lethal <= v.corp.credits ? lethal : affordable
      return plan(12 - Math.abs(a.mode - wanted), damage)
    }
    if (id === 'jinteki_biotech_life_imagined') return plan(a.mode === 2 ? 8 : 0, acceleration)
    if (id === 'power_shutdown') return plan(a.mode === shutdownCost(x) ? 9 : 0, defend)
    if (id === 'ad_blitz' || id === 'recruiting_trip') return plan(a.mode === 1 ? 9 : 0, search)
    if (cardHints[print!]?.placeCounters?.amount === 'payUpToTags') {
      const agenda = x.roots.find(isAgenda)
      if (!agenda) return skip
      const total = a.mode + counters(agenda)
      const bonus = overadvancePoints(agenda, total)
      const useful = Math.min(bonus, Math.max(0, v.corp.goal - v.corp.points - points(agenda)))
      // Buy complete extra points. Otherwise only pay for needed counters.
      return plan(Math.min(a.mode, left(agenda)) + 2 * useful - 0.1 * a.mode, acceleration)
    }
    if (id === 'trick_of_light' || id === 'shipment_from_sansan') return plan(a.mode + 4, acceleration)
  }
  if (!f?.id || !spec(f) || a.server || a.answer !== undefined) return
  switch (id) {
    case 'archived_memories':
    case 'aggressive_negotiation':
    case 'fast_track':
    case 'project_atlas':
    case 'project_vitruvius':
    case 'the_future_is_now':
    case 'consulting_visit':
    case 'graft': return plan(tutor(x, f), search)
    case 'hangeki': return isAgenda(f) ? skip : plan(Math.min(30, accessDamage(x, f.id, f)), damage)
    case 'back_channels': return isAgenda(f) ? skip : plan(3 * counters(f), economy)
    case 'reuse':
    case 'liquidation':
      return !isAgenda(f) && (id !== 'liquidation' || spec(f).type === 'asset') &&
        (v.pickProgress?.picked.length ?? 0) < 3 ? plan(6, economy) : skip
    case 'jinteki_biotech_life_imagined':
    case 'trick_of_light':
    case 'calibration_testing':
    case 'psychographics':
    case 'red_planet_couriers':
    case 'audacity':
    case 'shipment_from_sansan':
    case 'shipment_from_tennin':
      return plan(isAgenda(f) && left(f) > 0 ? 22 : 2 + counters(f), acceleration)
    case 'accelerated_beta_test':
    case 'priority_requisition':
    case 'oversight_ai':
    case 'bioroid_efficiency_research': return plan(6 + freeRez(f), defend)
    case 'commercialization': return plan(3 + counters(f), economy)
    case 'celebrity_gift': return plan(isAgenda(f) ? 5 : 8, economy)
    case 'exchange_of_information':
      return plan(10 + (v.runner.scored.includes(f) ? 1 : -1) * points(f), protect)
    case 'jackson_howard':
    case 'preemptive_action':
    case 'genotyping': return plan(isAgenda(f) ? 21 : tutor(x, f), protect)
    case 'blue_sun_powering_the_future':
      // Reclaim a free rez. Bouncing a normal defense every turn
      // would repeatedly spend the install click for no net income.
      return f.hosted?.some(t => baseDesign(t.id!) === 'oversight_ai') ? plan(12, economy) : skip
    case 'daily_business_show':
    case 'sensie_actors_union':
    case 'rework': return plan(surplus(x) && isAgenda(f) ? 20 : 12 - tutor(x, f) - Number(isAgenda(f)) * 12, protect)
    case 'mushin_no_shin': return plan(mushinTarget(f), acceleration)
  }
}
