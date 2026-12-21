import { turnSteals } from '../revealed.ts'
import { runIce } from '../../decisionLabels.ts'
import { coreCost } from './core.ts'
import { flatlineBlocked, canPayHistoricalSteal, historicalMeat, meatBonus, meatShield, operationHit, stealGrip, stolenLastTurn } from '../historicalDamage.ts'
import { traceBoostNeeded } from '../trace.ts'
import { scoreWindow } from './scoreWindow.ts'
import { breakerFunds, publicRunCredits } from '../runEconomy.ts'
import { baseDesign } from '../../reboot.ts'
import { corpTraits } from '../traits.ts'
import { immediateIncome } from '../corp/turnAssets.ts'
import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import { firstRunEvent } from '../../engine/turnLimits.ts'
import type { Face, Server, View } from '../../types.ts'
import { perimeterCredits } from '../../heist/systems.ts'
import type { Context } from '../context.ts'
import { backupDraw, systemReady } from './systems.ts'
import { bank, counters, firstAgendaDamage, has, isAgenda, left, plan, printedScoreDamage, remote, responsesCovered, spec, stealValue, threat, visitRig } from '../shared.ts'

const fixed: Record<string, string> = {
  escher: 'hq', feint: 'hq', wanton_destruction: 'hq',
  cbi_raid: 'hq', information_sifting: 'hq', fear_the_masses: 'hq', rip_deal: 'hq',
  embezzle: 'hq', hot_pursuit: 'hq',
  indexing: 'rd', code_siphon: 'rd', showing_off: 'rd', data_breach: 'rd', mobius: 'rd',
  retrieval_run: 'archives', immolation_script: 'archives', political_graffiti: 'archives',
  glut_cipher: 'archives', divide_and_conquer: 'archives', reboot: 'archives',
  illumination: 'rd',
  joy_ride: 'rd',
  khusyuk: 'rd',
  stargate: 'rd',
  burner: 'hq',
  transfer_of_wealth: 'hq',
  chastushka: 'hq',
  baker: 'archives',
  charm_offensive: 'archives',
  privileged_access: 'archives',
  maintenance_access: 'archives',
}
export function runTarget(id: string) {
  const hint = cardHints[id]
  if (hint?.runLane && hint.runLane !== 'main') return hint.runLane
  return hint?.access?.when === 'source' ? hint.access.server : hint?.alternateAccess?.from ?? fixed[baseDesign(id)]
}
export function suitable(x: Context, id: string, s: Server) {
  const target = runTarget(id)
  if (target) return target === s.id
  if (['marathon', 'singularity', 'because_i_can'].includes(baseDesign(id))) return remote(s)
  if (id === 'high_stakes_job') return s.ice.some(ice => !ice.rezzed)
  if (cardHints[id]?.runLane === 'main' || id === 'severnius_stim_implant') return s.id === 'hq' || s.id === 'rd'
  if (id === 'red_team') return !remote(s) && !x.m.runs?.[s.id]
  if (id === 'hannah_wheels_pilintra') return remote(s)
  if (id === 's_dobrado') return !remote(s)
  if (cardHints[id]?.access?.when === 'source' || id === 'take_a_dive') return s.id === 'hq' || s.id === 'rd'
  if (id === 'bravado' || id === 'kompromat') return s.ice.length > 0
  return true
}

// Use the live offer's server restrictions for both the short setup
// comparisons and the search for longer sequences.
export function offeredRoutes(x: Context, site: Server) {
  const events = x.v.actions.flatMap(a => a.kind === 'play' && !a.secondary && a.id &&
    cards[a.id].subtypes.includes('run') && !a.playWarningMessage && !coreCost(a.id) &&
    (!a.runTargets || a.runTargets.includes(site.id)) && suitable(x, a.id, site) ? [a.id] : [])
  return [...new Set(['', ...events])]
}

function eventRefund(v: View, via: string) {
  if (v.phase !== 'action' || !firstRunEvent(cards[via], v.runner.playedRunEvent ? 2 : 1)) return 0
  let refund = 0
  for (const p of v.rig)
    if (p.id && !p.facedown && !p.suppressed) refund += cardHints[p.id]?.firstRunEventRefund ?? 0
  return refund
}

// By the target choice any refunds have resolved.
export function runClicks(v: View, via: string) {
  if (cards[via]?.subtypes.includes('terminal')) return 0
  if (v.phase !== 'action') return v.runner.clicks
  const clicks = baseDesign(via) === 'early_bird' ? 0 :
    cards[via]?.subtypes.includes('double') || via === 'charlatan' ? 2 : 1
  return v.runner.clicks - (cardHints[via]?.alternateAccess?.clicks ?? clicks) + eventRefund(v, via)
}

export function bypassCount(v: View, via: string) {
  if (via === 'inside_job') return 1
  if (baseDesign(via) === 'feint') return 2
  if (via !== 's_dobrado') return 0
  return threat(v) >= 4 && runClicks(v, via) > 0 ? 2 : 1
}

// Run events with a second, paid bypass charge only when that
// encounter happens. A declined rez doesn't consume either bypass.
export function secondBypassClicks(via: string) {
  const hint = cardHints[via]?.optional
  return hint?.kind === 'bypass' && typeof hint.cost === 'object' && 'clicks' in hint.cost
    ? hint.cost.clicks : 0
}

export function centralBonus(x: Context, s: Server, via: string) {
  const { v, m } = x,
    rig = v.rig
  const alternate = cardHints[via]?.alternateAccess
  const pile = alternate && (x.opponent?.list || alternate.breach === 'hq') ? alternate.breach : s.id
  const redirect =
    via === 'maintenance_access' || (via === 'baker' && bank(v, 'mantle') + bank(v, 'trickster_taka') > 0)
  if (s.id === 'archives' && !redirect && !alternate) {
    const unseen = v.corp.discard.filter((f) => !f.id).length
    return unseen ? Math.min(unseen, 4) * 0.55 + (x.runnerStyle().sabotage ? 0.9 : 0) : 0
  }
  if (remote(s)) return 0
  let access = 0
  if (
    has(rig, 'manuel_lattes_de_moura') &&
    (v.runner.tags || alternate?.tags || ['transfer_of_wealth', 'eye_for_an_eye'].includes(via))
  )
    access++
  if (pile === s.id && has(rig, 'mu_safecracker') && bank(v, 'mantle') >= (s.id === 'rd' ? 2 : 1)) access++
  if (
    pile === 'rd' &&
    counters(
      rig.find((t) => t.id === 'devadatta_drone'),
      'power',
    )
  )
    access++
  if (v.runner.identity.id === 'mercury_chrome_libertador' && !m.usedTools?.includes(v.runner.identity.uid) &&
      s.ice.length <= bypassCount(v, via)) access++
  if (redirect && has(rig, 'docklands_pass')) access++
  if (has(rig, 'rotary') && x.runnerStyle().tags) access++
  access += Math.min(
    2,
    counters(
      rig.find((t) => t.id === 'the_twinning'),
      'power',
    ),
  )
  const refund = s.marked && v.runner.identity.id === 'nyusha_sable_sintashta_symphonic_prodigy' && !m.reached?.[s.id]
  let bonus = access * 1.5 + (refund ? 2.7 : s.marked ? 0.45 : 0)
  if (redirect) bonus += via === 'baker' ? 3.9 : 2.8
  if (pile === 'rd' && x.runnerStyle().rd) bonus += 0.45
  if (!m.success && !x.easy && v.runner.identity.id === 'hoshiko_shiro_untold_protagonist')
    bonus += v.runner.clicks === 1 ? 4.5 : 2.2
  // Keep early clicks available for the second central or piece of evidence.
  if (!m.success && x.hard && v.runner.hand.length >= 3 && v.runner.clicks <= 2 &&
      v.heist?.job !== 'relay' && v.heist?.job !== 'evidence') bonus += 1.35
  if (!m.success && !x.easy) bonus += has(rig, 'dreamnet') ? 1.2 : has(rig, 'leech') ? 0.5 : 0
  return bonus
}

// Count the faceup cards that are actually installed, including programs
// on other programs or on ice. The install discount paid is irrelevant.
export function matchingDepth(v: View, limit: number, chosen?: number) {
  const counts = new Map<number, number>()
  let best = 0
  visitRig(v, f => {
    const card = spec(f), cost = card?.cost
    if (!cost || card.side !== 'runner' || f.facedown || (chosen !== undefined && cost !== chosen)) return
    const count = (counts.get(cost) ?? 0) + 1
    counts.set(cost, count)
    best = Math.max(best, count)
  })
  return Math.min(best, v.corp.deck, limit)
}

export function runBonus(x: Context, s: Server, id: string) {
  const { v, m } = x,
    r = v.runner
  if (
    (!x.hard || v.heist || v.mission) && !v.heist?.centralRuns && x.runnerStyle().deepDive &&
    !remote(s) &&
    !m.reached?.[s.id] &&
    r.hand.some(f => cardHints[f.id!]?.allCentrals)
  ) {
    const needed = ['rd', 'hq', 'archives'].filter((k) => !m.reached?.[k]).length
    if (r.clicks > needed) return s.id === 'archives' ? 7 : 4
  }
  const limit = x.opponent?.list && cardHints[id]?.matchCostLimit
  if (limit) {
    const depth = matchingDepth(v, limit)
    // A shallow search rarely justifies paying for a run event. Inspecting
    // more cards improves selection but still offers only one steal.
    return depth < 3 ? -5 : 1.65 * depth
  }
  switch (id) {
    case 'transfer_of_wealth':
      return Math.min(v.corp.credits, 3) * 1.85 + (x.runnerStyle().tags ? 1 : r.clicks <= 1 ? -2.8 : -1.0)
    case 'clean_getaway':
      return 4.6
    case 'raindrops_cut_stone':
      return 2.9
    case 'finality':
      return r.hand.length < 3 ? -12 : 4.5
    case 'bahia_bands':
      return 3.5
    case 'eye_for_an_eye':
      return x.runnerStyle().tags ? 2.8 : 0.8
    case 'joy_ride':
      return r.hand.length <= 4 ? 4 : 1.8
    case 'illumination':
      return Math.min(3, r.hand.filter((f) => spec(f)?.type !== 'event').length) * 2
    case 'stargate':
      return v.corp.deck > 2 ? 2.3 : 0
    case 'chastushka':
      return x.runnerStyle().sabotage ? 3 : 0
    case 'privileged_access':
      return (x.runnerStyle().tags ? 2 : 0) + (r.discard.some((f) => spec(f)?.type === 'resource') ? 4 : 0)
    case 'eru_ayase_pessoa':
      return x.opponent?.list ? 0 : (threat(v) >= 3 ? 5.4 : 4) + (m.reached?.rd ? -3 : 0)
    case 'hannah_wheels_pilintra':
      return 2.2
    case 'debbie_downtown_moreira':
      return bank(v, id) ? 0.35 : 0
    case 'window_of_opportunity':
      return 2.2
    case 'beta_build':
      return 2.1
    case 'trick_shot':
      return 3.5
    case 'into_the_depths':
      return s.ice.length * 1.5
    case 'pinhole_threading':
      return -5 // Pinhole cannot steal the accessed agenda.
    default:
      return eventRefund(v, id)
  }
}

export function valuable(id: string, installed = false) {
  if (installed && cardHints[id]?.accessOnly) return 0
  const q = cards[id]
  if (!q) return 0
  // A three-advance agenda can leave HQ and score in one turn on
  // SanSan. Trashing it costs less than contesting every new remote.
  if (cardHints[id]?.localScoreDiscount) return 19
  if (['jeeves_model_bioroids', 'ronin', 'dedicated_response_team',
    'bio_ethics_association', 'estelle_moon', 'mumbad_city_hall'].includes(baseDesign(id))) return 12
  if (q.type === 'asset') {
    if (corpTraits.priorityAssets.has(id)) return 8
    if (corpTraits.swarmAssets.has(id) || corpTraits.utilityAssets.has(id)) return 5.7
    return 3
  }
  if (q.type === 'upgrade') return corpTraits.priorityUpgrades.has(id) ? 7 : 3
  return 0
}

export const facingBangun = (v: View) => v.corp.identity.id === 'bangun_when_disaster_strikes'

const traps = new Set(Object.keys(cards).filter(id =>
  cardHints[id]?.accessDamage || baseDesign(id) === 'project_junebug' || baseDesign(id) === 'edge_of_world'))
const centralTraps = Object.keys(cardHints).filter(id => cardHints[id]?.accessDamage && !cardHints[id]!.accessDamage!.installedOnly)
const damagingAgendas = Object.keys(cardHints).filter(id => cardHints[id]?.stealDamage)

export function accessDamage(x: Context, id: string, installed?: Face, from = x.v.accessing?.from) {
  if (installed?.suppressed) return 0
  if (!installed && cardHints[id]?.accessDamage?.installedOrRD && from && from !== 'rd') return 0
  if (baseDesign(id) === 'project_junebug') return installed && x.v.corp.credits >= 1 ? 2 * counters(installed) : 0
  if (baseDesign(id) === 'edge_of_world' && installed && x.v.corp.credits >= 3) {
    const core = x.v.servers.find(s => s.root.includes(installed))?.ice.length ?? 0
    return core > x.v.runner.handSize ? Infinity : core
  }
  const rule = cardHints[id]?.accessDamage
  if (!rule || x.v.corp.credits < rule.cost || (rule.installedOnly && !installed)) return 0
  const amount = rule.base + (rule.perAdvancement ? counters(installed) : 0)
  return rule.core && amount > x.v.runner.handSize ? Infinity : amount
}

// These pools pay the trash cost itself, never the cost to reach or
// access the card. Paricia is restricted to assets.
export function trashCredits(v: View, card?: Face) {
  return v.rig.reduce((n, f) => n + trashPool(f, card), trashPool(v.runner.identity, card))
}

export function trashPool(f: Face, card?: Face) {
  if (f.suppressed || f.facedown) return 0
  return cardHints[f.id!]?.trashCreditPool || f.id === 'azimat' || f.id === 'scrubber' ||
    f.id === 'paricia' && card && spec(card)?.type === 'asset' ? counters(f, 'credit') : 0
}

export function runnerPointTax(x: Context, except?: Face) {
  return x.roots.reduce((n, f) => n + (f.rezzed && !f.suppressed && f.uid !== except?.uid
    ? cardHints[f.id!]?.runnerPointTax ?? 0 : 0), 0)
}

export function trashPoints(x: Context, f: Face) {
  const rule = cardHints[f.id!]
  if (f.suppressed || !rule?.pointsOnAccessTrash) return 0
  const restored = f.rezzed ? (rule.runnerPointTax ?? 0) * x.v.runner.scored.length : 0
  return restored + rule.pointsOnAccessTrash - runnerPointTax(x, f)
}

export function localGripFee(site?: Server, anticipateRez = false) {
  return site?.root.reduce((n, f) =>
    n + ((f.rezzed || anticipateRez) && !f.suppressed ? cardHints[f.id!]?.localGripFee ?? 0 : 0), 0) ?? 0
}

export function stealClicks(id: string, site?: Server) {
  const boxes = site?.root.filter(f => baseDesign(f.id!) === 'strongbox' && f.rezzed && !f.suppressed).length ?? 0
  return (cardHints[id]?.stealCost?.clicks ?? 0) + boxes
}

export function trashPrice(x: Context, card: Face, installed?: Server) {
  const { corp, rig } = x.v, rule = spec(card)
  let price = rule.trash ?? Infinity
  const secret = !corp.identity.suppressed && cardHints[corp.identity.id!]?.trashPerFacedown
  if (secret) price += secret * corp.discard.filter(f => !f.id).length
  if (installed) {
    for (const f of x.roots) if (f.rezzed && !f.suppressed) price += cardHints[f.id!]?.installedTrashCost ?? 0
    for (const f of installed.root) if (f.rezzed && !f.suppressed) {
      const h = cardHints[f.id!]
      price += h?.rootTrash ?? 0
      if (rule.type === 'asset') price += h?.rootAssetTrash ?? 0
      if (f.uid === card.uid) price += (h?.trashPerHosted ?? 0) * (f.hosted?.length ?? 0)
    }
  }
  for (const f of rig) if (!f.facedown && !f.suppressed) price -= cardHints[f.id!]?.trashDiscount ?? 0
  return Math.max(0, price)
}

export function installedTrashDamage(x: Context) {
  return x.roots.filter(f => f.id === 'hostile_architecture' && f.rezzed &&
    !f.suppressed && !f.turnLimits?.[0]?.used).length * 2
}

export function stealDamage(x: Context, id: string) {
  const rule = cardHints[id]?.stealDamage
  if (!rule) return 0
  return rule.base + (rule.perCorpCopy ? x.v.corp.scored.filter(f => f.id === id).length : 0)
}

// An identity can fire on every steal, independently of the agenda
// and first-steal assets. The same click cannot prevent two hits.
export function afterSteal(x: Context, clicks: number, cash: number) {
  if (!x.v.runner.identity.suppressed && cardHints[x.v.runner.identity.id!]?.stealDrainsPool) cash = 0
  const id = x.v.corp.identity
  const damage = !id.suppressed && cardHints[id.id!]?.stealNet
  if (damage) return { clicks, cash, damage }
  const cost = x.opponent?.list && !id.suppressed && cardHints[id.id!]?.eachSteal
  if (!cost) return { clicks, cash, damage: 0 }
  if (clicks >= cost.clicks && cash >= cost.credits)
    return { clicks: clicks - cost.clicks, cash: cash - cost.credits, damage: 0 }
  return { clicks, cash, damage: cost.core }
}

// Use the same budget before the run and at the upgrade's actual
// offer. Spending the last clicks can forfeit a steal or force damage.
export function payToll(x: Context, s: Server, fee: { credits: number; clicks: number },
                        clicks: number, bank: number, hosted: number) {
  if (clicks < fee.clicks) return true
  const cash = bank + hosted
  if (cash < fee.credits) return false
  const prize = s.root.find(isAgenda)
  const cost = prize && cardHints[prize.id!]?.stealCost
  const due = stealFee(x, counters(prize)) + (cost?.credits ?? 0)
  if (cash >= due && cash - fee.credits < due) return false
  const keep = clicks - (cost?.clicks ?? 0)
  if (keep >= 0 && keep < fee.clicks) return true
  if (afterSteal(x, keep - fee.clicks, cash - due).damage &&
      !afterSteal(x, keep, cash - due - fee.credits).damage) return true
  return hosted >= 3 || bank > 8 || (clicks === fee.clicks && responseRisk(x, x.v.runner.hand.length, bank))
}

export function upgradeDamage(x: Context, s: Server, clicks: number) {
  if (!x.opponent?.list) return 0
  let damage = 0, bank = x.v.corp.credits
  for (const f of s.root) {
    const rule = cardHints[f.id!]?.optional
    if (spec(f)?.type !== 'upgrade' || f.suppressed || rule?.kind !== 'ambush' || !rule.base || rule.cost > bank) continue
    bank -= rule.cost
    if (clicks && rule.preventWithClicks) clicks = 0
    else damage += rule.base
  }
  return damage
}

// An installed Cipher can flatline even if the Corp has no credits.
// Reserve cards through the last ice, using only public evidence. A
// revealed agenda shares its root only with upgrades, never this asset.
export function ambushBuffer(x: Context, s?: Server, budget?: { clicks: number; credits: number }) {
  if (!s || !remote(s)) return 0
  if (x.v.heist?.job === 'hq' && x.v.heist.systems && x.v.corp.credits >= 3 &&
      (x.v.heist.plan === 'overwrite' || has(s.root, 'cerebral_overwriter'))) {
    const core = Math.max(0, ...s.root.map(f => f.id === 'cerebral_overwriter' || !f.id ? counters(f) : 0))
    // A negative hand limit flatlines at discard even if the grip survives.
    return core > x.v.runner.handSize ? Infinity : core
  }
  const { clicks, credits } = budget ?? x.v.runner
  const upgrades = upgradeDamage(x, s, clicks)
  const known = s.root.find(f => f.id && (traps.has(f.id) || traps.has(baseDesign(f.id))))
  if (known) return upgrades + accessDamage(x, known.id!, known)
  if (facingBangun(x.v) && s.root.some(f => isAgenda(f) && !f.facedown)) return 2
  if (!x.opponent?.list && (x.opponent ? !x.opponent.threat('urtica_cipher')
    : spec(x.v.corp.identity)?.faction !== 'jinteki' && !has(x.v.corp.discard, 'urtica_cipher'))) return 0
  if (s.root.some((f) => isAgenda(f) || spec(f)?.type === 'asset' || x.m.agendas?.includes(f.uid))) return 0
  // With an empty stack there may never be a safer check. Don't concede
  // match point to an unchecked, advanced card just because it could be bait.
  if (
    !x.v.runner.deck &&
    x.v.corp.points >= x.v.corp.goal - 2 &&
    s.root.some((f) => !f.id && counters(f) > 0 && !x.m.checked?.includes(f.uid))
  )
    return 0
  let damage = 0
  // "Checked" only rules out an agenda. An untrashed ambush fires again.
  for (const f of s.root) if (!f.id) {
    if (!x.opponent?.list) damage = Math.max(damage, 2 + counters(f))
    else for (const id of traps) {
      // City Works is always faceup. Edge of World cannot be advanced.
      if (id === 'city_works_project' || (baseDesign(id) === 'edge_of_world' && counters(f))) continue
      if (x.opponent.possible(id)) damage = Math.max(damage, accessDamage(x, id, f))
    }
  }
  // A facedown agenda can also deal damage after a nonwinning steal.
  // It cannot share a root with an asset, so reserve the larger hit.
  if (x.opponent?.list && s.root.some(f => !f.id && !x.m.checked?.includes(f.uid))) {
    const paid = afterSteal(x, clicks, credits - stealFee(x))
    const retaliation = scoreDamage(x) + paid.damage + upgradeDamage(x, s, paid.clicks) - upgrades
    if (retaliation && Object.keys(x.opponent.list).some(id => cards[id].type === 'agenda' &&
        stealValue(id) < x.v.runner.goal - x.v.runner.points && x.opponent!.possible(id)))
      damage = Math.max(damage, retaliation)
    for (const id of damagingAgendas)
      if (x.opponent.possible(id) && stealValue(id) < x.v.runner.goal - x.v.runner.points)
        damage = Math.max(damage, stealDamage(x, id) + retaliation)
  }
  return upgrades + damage
}

const tagOperations = Object.keys(cardHints).filter(id => cardHints[id]?.tagDamage)
const successTags = Object.keys(cardHints).filter(id => cardHints[id]?.avoidSuccessTag)
const successHits = Object.keys(cardHints).filter(id => cardHints[id]?.successDamage)

const payout = new WeakMap<Context, number>()

// Only visible, active income. Count the payout before pricing the Corp's
// three actions, even when the Runner has just drained its credit pool.
function nextBank(x: Context) {
  let credits = payout.get(x)
  if (credits === undefined) {
    const start = { ...x, v: { ...x.v, active: 'corp' as const, phase: 'start-window' as const } }
    credits = x.v.corp.credits
    for (const f of x.roots)
      if (f.rezzed && !f.suppressed) credits += immediateIncome(start, f)
    payout.set(x, credits)
  }
  return credits
}

// A steal can turn on a response even if neither player started the
// run at threat. Only an unaccounted, nonwinning agenda matters.
export function possibleStealThreat(x: Context) {
  const { opponent, v } = x, level = threat(v)
  if (!opponent?.list || !successHits.some(id => opponent.list![id] &&
      cardHints[id]!.successDamage!.threat > level)) return level
  let next = level
  for (const id in opponent.list) {
    if (cards[id].type !== 'agenda' || !opponent.possible(id)) continue
    const points = v.runner.points + stealValue(id)
    if (points < v.runner.goal) next = Math.max(next, points)
  }
  return next
}

// One piece of a combo in HQ or on the next draw changes how much
// setup to sacrifice. Registered copies alone justify a last-click
// precaution, but seldom spending the entire turn on defense.
function located(x: Context, id: string) {
  return x.opponent?.held?.includes(id) || x.rd?.[0] === id
}

export function extraResponse(x: Context) {
  return successHits.some(id => located(x, id))
}

// Each operation is a separate payment or hit. A charged Spire can
// bring one back from Archives, including the copy just played.
export function successHitRisk(x: Context, grip: number, cash: number, level = threat(x.v), spareClick = false) {
  const { opponent, v: { corp: c } } = x
  if (!opponent?.list || !c.deck) return false
  return successHits.some(id => {
    const hit = cardHints[id]!.successDamage!
    if (level < hit.threat || !opponent.list![id]) return false
    const copies = opponent.possible(id)
    const knownPair = (opponent.held?.filter(t => t === id).length ?? 0) + Number(x.rd?.[0] === id) >= 2
    // When one spare click can buy another complete defense, also
    // cover a second unconfirmed copy. Don't assume it for every run.
    const live = Math.min(copies, c.hand.length + 1, spareClick || knownPair ? 2 : 1)
    const recover = c.scored.filter(f => f.id === 'the_basalt_spire' && !f.suppressed && counters(f, 'agenda')).length
    const available = live + (live || has(c.discard, id) ? Math.min(c.deck - 1, recover) : 0)
    const covered = responsesCovered(hit, grip, cash)
    if (covered >= Math.min(available, 3)) return false
    const money = nextBank(x), price = cards[id].cost ?? 0
    if (money + 2 - covered >= (covered + 1) * price) return true
    // One transaction can fund two responses. Recovering it from
    // Archives uses a counter that cannot also recover a response.
    const hedge = (c.hand.length >= live && opponent.possible('hedge_fund')) ||
      (c.deck > 1 && recover && has(c.discard, 'hedge_fund') && available - 1 > covered)
    return covered === 1 && money >= 5 && money + 4 >= 2 * price && !!hedge
  })
}

export function lethalTagOperation(x: Context, grip: number, budget: number, tags = 1) {
  if (flatlineBlocked(x.v)) return false
  const { opponent } = x
  return !!opponent?.list && tagOperations.some(id => {
    if (!opponent.possible(id) || (cards[id].cost ?? 0) > budget) return false
    const hit = operationHit(id, tags)
    return !!hit && grip < hit + (historicalMeat.has(id) ? meatBonus(x.v) - meatShield(x.v) : 0)
  })
}

// A successful run can enable a tag and a damage operation in the
// same Corp turn. Allow one credit click and one mandatory draw. Both
// pieces must still be possible, even if the Runner is currently clean.
export function responseRisk(x: Context, grip: number, credits: number, level = threat(x.v)) {
  const { opponent, v: { corp: c } } = x
  if (opponent?.list && c.deck && c.hand.length && successTags.some(id =>
    credits < cardHints[id]!.avoidSuccessTag! && opponent.possible(id) &&
    lethalTagOperation(x, grip, c.credits + 1 - (cards[id].cost ?? 0)))) return true
  if (opponent?.list && c.deck) {
    const price = (base: number) =>
      traceBoostNeeded({ ...x.v, run: undefined, runner: { ...x.v.runner, credits } }, base)
    if (c.hand.length && opponent.possible('sea_source')) {
      const bank = nextBank(x) - 2 - price(3)
      if (lethalTagOperation(x, grip, bank + 1)) return true
      if (c.hand.length >= 2 && bank >= 6 && opponent.possible('scorched_earth') >= 2 &&
          grip + meatShield(x.v) < 8 + 2 * meatBonus(x.v)) return true
    }
    if (opponent.possible('neural_emp') && grip < Math.min(3, opponent.possible('neural_emp'),
        c.hand.length + 1, Math.floor((nextBank(x) + 3) / 3))) return true
    if (opponent.possible('punitive_counterstrike')) {
      const points = stolenLastTurn(x.v)
      const copies = Math.min(3, c.hand.length + 1, opponent.possible('punitive_counterstrike'),
        Math.floor((nextBank(x) + 3) / (4 + price(5))))
      if (points && copies * (points + meatBonus(x.v)) > grip + meatShield(x.v)) return true
    }
  }
  if (opponent?.list) return successHitRisk(x, grip, credits, level)
  return x.hard && successHits.some(id => {
    const hit = cardHints[id]!.successDamage!
    return grip < hit.damage && credits < hit.preventCost && level >= hit.threat &&
      (opponent ? opponent.threat(id) : spec(c.identity)?.faction === cards[id].faction || has(c.discard, id))
  })
}

// Divide the remaining clicks between basic draws and credits. A card
// above the hand limit won't survive the discard phase. Run credits
// expire even earlier, before the Corp can play a response.
export function canRecover(x: Context, hand: number, credits: number, clicks: number, deck = x.v.runner.deck, level = threat(x.v), spare = false) {
  const limit = x.v.runner.handSize
  const draws = Math.max(0, Math.min(clicks, deck, limit - hand))
  for (let n = 0; n <= draws; n++) {
    const grip = Math.min(limit, hand + n), cash = credits + clicks - n
    if (!responseRisk(x, grip, cash, level) && (!spare || !successHitRisk(x, grip, cash, level, true))) return true
  }
  return false
}

export function tagPunishment({ v, opponent }: Context) {
  if (opponent) return opponent.threat('end_of_the_line')
  return v.corp.identity.id === 'au_co_the_gold_standard_in_clones' || spec(v.corp.identity)?.faction === 'weyland_consortium' ||
    has(v.corp.discard, 'end_of_the_line') || has(v.corp.discard, 'oppo_research')
}

// A visible copy is already outside the hidden pool. An unrevealed
// copy needs a plausible root or time for an install from HQ.
function canScoreNextTurn(x: Context, id: string, tags = x.v.runner.tags ?? 0) {
  if (!x.opponent?.list) return false
  const { corp: c, runner: r } = x.v, hint = cardHints[id]
  const unknown = x.opponent.possible(id) > 0, rule = hint?.advancement
  const required = rule === 'grip' ? r.hand.length :
    (cards[id].advancement ?? 0) - (rule === 'discountPerTag' ? tags : 0)
  const ready = (advances: number, clicks: number) => advances + Math.max(0, advances - c.credits) <= clicks
  const installed = hint?.scoreTrashInstalled ? x.roots.length + x.v.servers.reduce((n, s) => n + s.ice.length, 0) : Infinity
  if (unknown && installed && (c.hand.length || c.deck) && ready(required, 2)) return true
  if (installed < 2) return false
  for (const s of x.v.servers) {
    if (!remote(s)) continue
    for (const f of s.root) {
      if (f.id ? f.id !== id : !unknown || x.m.checked?.includes(f.uid) ||
          s.root.some(card => isAgenda(card) || spec(card)?.type === 'asset')) continue
      if (ready((f.advancement ?? required) - counters(f), 3)) return true
    }
  }
  return false
}

export function tagDamage(x: Context, tags: number, lastChance = false) {
  if (!tags) return 0
  if (!x.opponent) return tagPunishment(x) ? 4 : 0
  let damage = 0
  for (const id of tagOperations) {
    const rule = cardHints[id]!.tagDamage!
    if (rule.onScore ? !canScoreNextTurn(x, id, tags) : !x.opponent.threat(id)) continue
    let hit = rule.onScore ? rule.max : operationHit(id, tags)
    if (!hit) continue
    if (historicalMeat.has(id)) {
      const clicks = id === 'boom' ? 2 : 1
      const copies = !x.opponent.list ? 1 : Math.min(Math.floor(3 / clicks), x.opponent.possible(id),
        x.v.corp.hand.length + 1, Math.floor((nextBank(x) + 3) / ((cards[id].cost ?? 0) + clicks)))
      hit = Math.max(0, copies * (hit + meatBonus(x.v)) - meatShield(x.v))
    }
    damage = Math.max(damage, hit)
    // Mindscaping leaves even the last tag available to End of the Line.
    if (x.opponent.list && rule.perTag && !historicalMeat.has(id) && !rule.spendsTag && x.v.corp.hand.length && x.v.corp.deck)
      for (const other of tagOperations) {
        const next = cardHints[other]!.tagDamage!
        if (next.spendsTag && x.opponent.possible(other) && (lastChance || located(x, id) || located(x, other)) &&
            (cards[id].cost ?? 0) + (cards[other].cost ?? 0) <= nextBank(x) + 1)
          damage = Math.max(damage, hit + next.max)
      }
  }
  return damage
}

export function scoreDamage(x: Context) {
  let damage = 0
  for (const card of x.roots)
    if (card.rezzed && !(x.opponent?.list && card.turnLimits?.[0]?.used)) damage += firstAgendaDamage(card)
  return damage
}

const hitsOnScore = Object.keys(cardHints).filter(id => cardHints[id]?.scoreDamage || cardHints[id]?.tagDamage?.onScore)
const rigRemoval = Object.keys(cardHints).filter(id => cardHints[id]?.tagTarget === 'hardwareOrProgram')
type ScoreExposure = { clean: number; tagged: number; future: number; limit: number }
const scoreEstimates = new WeakMap<Context, ScoreExposure>()

// Keep this turn's steal trigger separate from the Corp's next score.
// One more turn of charging matters when permanent damage or losing
// hardware would make that later hit impossible to survive.
export function scoreExposure(x: Context) {
  const cached = scoreEstimates.get(x)
  if (cached) return cached
  const { runner: r, corp: c } = x.v
  const risk: ScoreExposure = { clean: 0, tagged: 0, future: 0, limit: r.handSize }
  if (!x.opponent?.list) return risk
  const live = x.roots.filter(f => f.rezzed && firstAgendaDamage(f))
  const identityHit = Number(baseDesign(c.identity.id!) === 'jinteki_personal_evolution' && !c.identity.suppressed)
  const hit = live.reduce((n, f) => n + firstAgendaDamage(f), identityHit)
  const charged = live.reduce((n, f) => n + firstAgendaDamage(f, true), identityHit)
  const candidates = hit ? Object.keys(x.opponent.list).filter(id => cards[id].type === 'agenda') : hitsOnScore
  for (const id of candidates) {
    if (!x.opponent.possible(id) && !has(x.roots, id)) continue
    const amount = printedScoreDamage(x.v, id, 0)
    const modifier = amount && cardHints[id]?.scoreDamage?.type === 'meat'
      ? Math.max(-amount, meatBonus(x.v) - meatShield(x.v)) : 0
    const printed = amount + modifier
    risk.future = Math.max(risk.future, charged + printed)
    if (!canScoreNextTurn(x, id)) continue
    const sacrifice = cardHints[id]?.scoreTrashInstalled && live.length &&
      x.roots.length <= live.length + 1 && x.v.servers.every(s => !s.ice.length) ?
      Math.min(...live.map(f => firstAgendaDamage(f))) : 0
    risk.clean = Math.max(risk.clean, hit + printed - sacrifice)
    risk.tagged = Math.max(risk.tagged, hit + printedScoreDamage(x.v, id, 1) + modifier - sacrifice)
  }
  if (r.tags && clicksToClear(r.tags, r.credits) > r.clicks && rigRemoval.some(id =>
    x.opponent!.possible(id) && (cards[id].cost ?? 0) <= c.credits + 2)) {
    let exposed = 0
    for (const bonus of r.handSizeSources ?? []) {
      const type = cards[bonus.id]?.type
      if (type === 'hardware' || type === 'program') exposed = Math.max(exposed, bonus.amount)
    }
    risk.limit -= exposed
  }
  scoreEstimates.set(x, risk)
  return risk
}

// Jinteki's heist ice and agendas deal net damage. AirbladeX covers either
// during a run. DreamNet draws after ice and only on the first success.
export function runShield(x: Context) {
  if (x.v.heist?.job !== 'hq' || spec(x.v.corp.identity)?.faction !== 'jinteki') return 0
  return x.v.rig.reduce((n, f) => n + (f.id === 'airbladex_jsrf_ed' ? counters(f, 'power') : 0), 0)
}

export function successDraw(x: Context) {
  if ((!x.opponent?.list && x.v.heist?.job !== 'hq') || x.m.success || x.v.successfulRun) return 0
  return Math.min(x.v.runner.deck, x.v.rig.reduce((n, f) =>
    n + (f.suppressed || f.facedown ? 0 : cardHints[f.id!]?.firstSuccessDraw ?? 0), 0))
}

// Damage paid to keep a run going cannot be prevented. A success draw
// can protect the breach, but cannot pay the toll or cover the next ice.
export function canPayDamageToll(
  x: Context, s: Server, via: string, gripAfter: number, shield: number, moreIce: boolean,
  budget?: { clicks: number; credits: number },
) {
  if (gripAfter < 0) return false
  if (!x.hard) return true
  const buffer = gripAfter + shield
  return (!moreIce || buffer >= 1) && buffer + successDraw(x) >= ambushBuffer(x, s, budget) &&
    centralRisk(x, s, buffer - runShield(x), via, budget) !== 'steal'
}

export const stingDamage = (opponent: Face[]) => 1 + opponent.filter(f => f.id === 'sting').length

function backupDamage(v: View) {
  const systems = v.heist?.systems
  return Number(!!systems?.corp.includes('backup') && !systems.used.includes('backup'))
}

// Estimate possible damage from an unknown access. The winning steal
// ends play before scored/stolen triggers, but access ambushes fire first.
export function centralRisk(x: Context, s: Server, grip: number, via: string, budget?: { clicks: number; credits: number }): 'steal' | 'access' | undefined {
  if (flatlineBlocked(x.v)) return
  const { corp: c, runner: r } = x.v
  const jinteki = spec(c.identity)?.faction === 'jinteki'
  if (remote(s) || (!x.opponent?.list && (!r.deck || (!jinteki && !backupDamage(x.v))))) return
  if (via === 'stargate' || via === 'chastushka' || via === 'pinhole_threading') return
  const archives = s.id === 'archives' && !cardHints[via]?.alternateAccess && via !== 'maintenance_access'
  if (archives && !c.discard.some(f => !f.id || isAgenda(f))) return
  const draws = via === 'bahia_bands' ? 2 : Number(via === 'jailbreak')
  const drawn = Math.min(draws + successDraw(x), r.deck)
  const remaining = grip + runShield(x) + drawn
  const pointsLeft = r.goal - r.points
  if (x.opponent?.list) {
    const paid = afterSteal(x, budget?.clicks ?? r.clicks, (budget?.credits ?? r.credits) - stealFee(x))
    // With no draws left, waiting is useful only for a preventable hit.
    // A fresh turn restores the clicks needed to avoid the identity.
    if (!r.deck && !paid.damage) return
    const retaliation = scoreDamage(x) + paid.damage
    // Only triggers from a nonwinning steal can flatline the Runner.
    // A known card in Archives is already outside the unknown pool.
    for (const id of damagingAgendas) {
      if (stealValue(id, archives) >= pointsLeft) continue
      const possible = x.opponent.possible(id) > 0
      if (archives ? !has(c.discard, id) && !(possible && c.discard.some(f => !f.id)) : !possible) continue
      if (remaining < stealDamage(x, id) + retaliation) return 'steal'
    }
    if (pointsLeft > 1 && remaining < retaliation) return 'steal'
    const from = cardHints[via]?.alternateAccess?.breach ?? s.id
    if (!archives && centralTraps.some(id => x.opponent!.possible(id) && remaining < accessDamage(x, id, undefined, from)))
      return 'access'
    return
  }
  const sting = x.v.heist?.job === 'hq' && x.v.heist.plan === 'damage' && pointsLeft > 1 ? stingDamage(c.scored) : 0
  const onSteal = Math.max(sting, jinteki && pointsLeft > 3 ? 2 : 0) +
    (pointsLeft > 1 ? scoreDamage(x) + backupDamage(x.v) : 0)
  if (remaining + backupDraw(x.v, drawn) < onSteal) return 'steal'
  if (jinteki && !archives && c.credits >= 4 && remaining < 3) return 'access' // Byte
}

export const clicksToClear = (tags: number, credits: number) => tags + Math.max(0, tags * 2 - credits)

export function installedProgram(v: View) {
  const program = (f: Face) => spec(f)?.type === 'program'
  return v.rig.some(program) || v.servers.some(s => s.ice.some(ice => ice.hosted?.some(program)))
}

export function magistrateCost(x: Context) {
  return x.roots.reduce((n, f) => n + (f.rezzed && !f.suppressed && f.id === 'magistrate_revontulet' ? 3 : 0), 0)
}

// Before the next card is revealed, only reserve the fee common to all agendas.
export function stealFee(x: Context, advancement = 0, site = x.server(x.v.accessing?.from ?? x.v.run?.server)) {
  const cordon = x.v.corp.other.some(f => f.id === 'napd_cordon' && f.otherZone === 'resolving')
  let fee = magistrateCost(x) + (cordon ? 4 + 2 * advancement : 0)
  for (const f of x.v.corp.scored)
    if (!f.suppressed) fee += (cardHints[f.id!]?.stealTax?.perCounter ?? 0) * advancement
  for (const f of x.v.rig)
    if (!f.facedown && !f.suppressed) fee += cardHints[f.id!]?.stealTax?.credits ?? 0
  for (const f of x.v.corp.other)
    if (!f.suppressed && f.otherZone === 'resolving') fee += cardHints[f.id!]?.stealTax?.credits ?? 0
  for (const f of site?.root ?? [])
    if (baseDesign(f.id!) === 'red_herrings' && f.rezzed && !f.suppressed) fee += 5
  return fee
}

export type StealBudget = { hand: number; clicks: number; credits: number; runCredits: number; afterRun: number }

export function limitedSteals(x: Context, site?: Server) {
  const corp = x.v.corp.identity
  const limit = cardHints[corp.id!]?.oneStealPerTurn
  if (corp.suppressed || (limit === 'nonArchives' && site?.id === 'archives')) return
  return limit
}

export function paySteal(x: Context, budget: StealBudget, id: string, fee: number, site?: Server) {
  const limited = limitedSteals(x, site), canLock = cardHints[id]?.denyCentralSteal
  if (limited || canLock) {
    const history = turnSteals(x.v, x.m)
    if (history?.denied?.includes(id)) return
    const taken = history?.taken === 'ordinary' ? 'ordinary' : x.turnSetup?.taken ?? history?.taken
    if (limited && taken && (limited === 'all' || taken !== 'archives')) return
  }
  const cost = cardHints[id]?.stealCost
  if (cost?.trashProgram && !installedProgram(x.v)) return
  if (site?.root.some(f => f.rezzed && !f.suppressed && cardHints[f.id!]?.stealRequiresCopy) &&
      !x.v.runner.scored.some(f => f.id === id)) return
  if (budget.hand < stealGrip(id, site) + localGripFee(site) || !canPayHistoricalSteal(x.v, id, budget.hand)) return
  const clicks = budget.clicks - stealClicks(id, site)
  const cash = budget.credits - Math.max(0, fee + (cost?.credits ?? 0) - budget.runCredits)
  if (clicks >= 0 && cash >= 0) return { clicks, cash }
}

// Access damage is taken *before* the offer to steal, even on
// match point. paySteal also serves live offers, after paying it.
export function payOnAccess(x: Context, b: StealBudget, id: string, fee: number, site: Server) {
  const damage = id && site.id !== 'archives' && accessDamage(x, id,
    remote(site) ? site.root.find(f => !f.id || f.id === id) : undefined, site.id)
  return paySteal(x, damage ? { ...b, hand: b.hand - damage } : b, id, fee, site)
}

// An advanced card needing three more counters is a natural next-turn
// score. Weight those agendas more, without ruling out shorter ones,
// overadvancement, or an acceleration card. A check still reveals ice
// even if one possible steal is too expensive.
export function fundedSteals(x: Context, site: Server, budget: StealBudget, reach?: Map<string, number>) {
  const o = x.opponent
  if (!o?.list) return 0
  const central = !remote(site)
  const placed = central ? 0 : Math.max(0, ...site.root.map(f => f.id || x.m.checked?.includes(f.uid) ? 0 : counters(f)))
  if (!central && !placed) return 0
  const fee = stealFee(x, placed, site)
  // For blind central accesses compare payment conditional on seeing
  // an agenda. Exclude copies already priced as known rewards.
  const known = central ? [...o.held ?? [], ...x.rd ?? []] : []
  let total = 0, funded = 0
  for (const id in o.list) {
    const agenda = cards[id]
    if (agenda.type !== 'agenda') continue
    const copies = o.possible(id) - (central ? known.filter(t => t === id).length : 0)
    if (copies <= 0) continue
    const weight = copies * (!central && agenda.advancement === placed + 3 ? 3 : 1)
    total += weight
    if (!central && !fee && !cardHints[id]?.stealCost) continue
    funded += weight * (reach ? reach.get(id) ?? 0 : Number(!!payOnAccess(x, budget, id, fee, site)))
  }
  return funded ? (central ? 1 : x.agendaProbability(site)) * funded / total : 0
}

// Check each visible prize separately. A program, click or credit cost
// can put one winning agenda out of reach while leaving another live.
export function winningArchives(x: Context, s: Server, candidates: Face[], budget: StealBudget) {
  for (const f of candidates) {
    if (!isAgenda(f) || x.v.runner.points + stealValue(f.id!, true) < x.v.runner.goal) continue
    const steal = exposedAgenda(x, s, f, budget)
    if (steal) return steal
  }
}

// Only evaluate a known agenda. Public costs apply even to the winning
// steal. Tag cleanup and a potential Corp counterattack come afterwards.
export function exposedAgenda(x: Context, s: Server, agenda: Face, budget: StealBudget) {
  const { v } = x, { corp: c, runner: r } = v
  const payment = paySteal(x, budget, agenda.id!, stealFee(x, counters(agenda), s), s)
  if (!payment) return
  const access = remote(s) ? ambushBuffer(x, s, budget) : s.id !== 'archives' ? accessDamage(x, agenda.id!) : 0
  let hand = budget.hand - access - stealGrip(agenda.id!, s) - localGripFee(s, true)
  if (hand < 0) return

  const points = stealValue(agenda.id!, s.id === 'archives') - runnerPointTax(x)
  const total = r.points + points
  if (total >= r.goal) return { ...plan(48, 'Take the winning points before the Corp has another turn.'), prize: points }
  const { clicks, cash, damage } = afterSteal(x, payment.clicks, payment.cash)
  hand += backupDraw(v, successDraw(x))
  if (x.opponent?.list || v.heist?.job === 'hq' || agenda.id === 'fujii_asset_retrieval')
    hand -= stealDamage(x, agenda.id!)
  hand -= backupDamage(v) + scoreDamage(x) + damage + upgradeDamage(x, s, clicks)
  if (hand < 0) return
  const forecast = x.hard && x.opponent?.list && remote(s) ? scoreWindow(x, s) : undefined
  const deniesWin = forecast ? forecast.wins >= 0.5 : remote(s) && c.points + (spec(agenda).points ?? 0) >= c.goal && left(agenda) <= 3
  let bonus = points + (forecast ? 24 * forecast.wins : deniesWin ? 24 : 0)
  const tags = (r.tags || 0) + Number(facingBangun(v) && remote(s) && !agenda.facedown) +
    Number(agenda.id === 'tomorrows_headline' || agenda.id === 'oracle_thinktank')
  const reserve = cash + budget.afterRun
  const clear = clicksToClear(tags, reserve)
  const canClear = clear <= clicks
  const spare = canClear ? clicks - clear : clicks
  const safeGrip = Math.min(r.handSize, hand + Math.min(spare, r.deck))
  const safeBank = Math.max(0, reserve - (canClear ? tags * 2 : 0)) + spare
  if (tags && !canClear) {
    // A possible kill is worth risking if the Corp can otherwise score out.
    bonus -= safeGrip < tagDamage(x, tags) ? (deniesWin ? 8 : 24) : 3
  }
  const level = Math.max(total, c.points)
  // Against a response that works even without tags, try spending
  // every remaining click on defense before postponing this steal.
  if (!deniesWin && successHitRisk(x, hand, reserve, level) &&
      !canRecover(x, hand, reserve, clicks, r.deck, level)) bonus -= 21
  else if (responseRisk(x, safeGrip, safeBank, level)) bonus -= 5
  return { ...plan(bonus, deniesWin ? 'Deny the Corp the points it needs to win.' : 'Steal the visible agenda.'), prize: points }
}

export function runFunding(v: View, s: Server, id: string) {
  let total = id === 'trick_shot' || id === 'aircheck' ? 4 : cardHints[id]?.runIncome?.funding ?? 0
  if (id === 'trick_shot' && v.focus?.id === id && v.phase !== 'action')
    total = counters(v.focus, 'credit')
  if (!v.run && cardHints[id]?.powerRun) {
    const f = v.rig.find(t => t.id === id && !t.suppressed && !t.facedown)
    total += counters(f, 'power')
  }
  if (id === 'debbie_downtown_moreira') total += bank(v, id)
  if (remote(s) && s.ice.length && systemReady(v, 'perimeter')) total += perimeterCredits(s.ice.length)
  return total + publicRunCredits(v, s)
}

// The projected run balance includes both bad publicity and credits on
// the resolving event. An installed source still holds its own cash.
export function encounterBudget(v: View) {
  const s = v.servers.find(s => s.id === v.run?.server)
  const source = v.rig.find(f => f.uid === v.runSource?.uid)
  const ice = runIce(v)
  return v.runner.credits + (v.run?.credits ?? 0) + breakerFunds(v) + (ice ? breakerFunds(v, ice) : 0) +
    (s ? runFunding(v, s, source?.id ?? '') - (v.corp.badPub ?? 0) : 0)
}
