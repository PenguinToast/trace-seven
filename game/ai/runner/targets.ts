import { publicRunCredits } from '../runEconomy.ts'
import { corpTraits } from '../traits.ts'
import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Face, Server, View } from '../../types.ts'
import { perimeterCredits } from '../../heist/systems.ts'
import type { Context } from '../context.ts'
import { backupDraw, systemReady } from './systems.ts'
import { bank, counters, firstAgendaDamage, has, isAgenda, left, plan, remote, spec, stealValue, threat, visitRig } from '../shared.ts'

const fixed: Record<string, string> = {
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
  return hint?.access?.when === 'source' ? hint.access.server : hint?.alternateAccess?.from ?? fixed[id]
}
export function suitable(x: Context, id: string, s: Server) {
  const target = runTarget(id)
  if (target) return target === s.id
  if (id === 'red_team') return !remote(s) && !x.m.runs?.[s.id]
  if (id === 'hannah_wheels_pilintra') return remote(s)
  if (id === 's_dobrado') return !remote(s)
  if (cardHints[id]?.access?.when === 'source' || id === 'take_a_dive') return s.id === 'hq' || s.id === 'rd'
  if (id === 'bravado' || id === 'kompromat') return s.ice.length > 0
  return true
}

function swiftRefund(v: View, via: string) {
  return v.phase === 'action' && !v.runner.playedRunEvent &&
    !!cards[via]?.subtypes.includes('run') && has(v.rig, 'swift')
}

// By the target choice both the play cost and Swift's refund have resolved.
export function runClicks(v: View, via: string) {
  if (v.phase !== 'action' || swiftRefund(v, via)) return v.runner.clicks
  return v.runner.clicks - (cardHints[via]?.alternateAccess?.clicks ?? 1)
}

export function bypassCount(v: View, via: string) {
  if (via !== 's_dobrado') return 0
  return threat(v) >= 4 && runClicks(v, via) > 0 ? 2 : 1
}

export function centralBonus(x: Context, s: Server, via: string) {
  const { v, m } = x,
    rig = v.rig
  const alternate = cardHints[via]?.alternateAccess
  const pile = x.opponent?.list && alternate ? alternate.breach : s.id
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
      return Number(swiftRefund(v, id))
  }
}

export function valuable(id: string) {
  const q = cards[id]
  if (!q) return 0
  if (q.type === 'asset') {
    if (corpTraits.priorityAssets.has(id)) return 8
    if (corpTraits.swarmAssets.has(id) || corpTraits.utilityAssets.has(id)) return 5.7
    return 3
  }
  if (q.type === 'upgrade') return corpTraits.priorityUpgrades.has(id) ? 7 : 3
  return 0
}

export const facingBangun = (v: View) => v.corp.identity.id === 'bangun_when_disaster_strikes'

const traps = Object.keys(cardHints).filter(id => cardHints[id]?.accessDamage)
const damagingAgendas = Object.keys(cardHints).filter(id => cardHints[id]?.stealDamage)

function accessDamage(x: Context, id: string, installed?: Face) {
  const rule = cardHints[id]?.accessDamage
  if (!rule || x.v.corp.credits < rule.cost || (rule.installedOnly && !installed)) return 0
  const amount = rule.base + (rule.perAdvancement ? counters(installed) : 0)
  return rule.core && amount > x.v.runner.handSize ? Infinity : amount
}

function stealDamage(x: Context, id: string) {
  const rule = cardHints[id]?.stealDamage
  if (!rule) return 0
  return rule.base + (rule.perCorpCopy ? x.v.corp.scored.filter(f => f.id === id).length : 0)
}

// An installed Cipher can flatline even if the Corp has no credits.
// Reserve cards through the last ice, using only public evidence. A
// revealed agenda shares its root only with upgrades, never this asset.
export function ambushBuffer(x: Context, s?: Server) {
  if (!s || !remote(s)) return 0
  if (x.v.heist?.job === 'hq' && x.v.heist.systems && x.v.corp.credits >= 3 &&
      (x.v.heist.plan === 'overwrite' || has(s.root, 'cerebral_overwriter'))) {
    const core = Math.max(0, ...s.root.map(f => f.id === 'cerebral_overwriter' || !f.id ? counters(f) : 0))
    // A negative hand limit flatlines at discard even if the grip survives.
    return core > x.v.runner.handSize ? Infinity : core
  }
  const known = s.root.find(f => f.id && cardHints[f.id]?.accessDamage)
  if (known) return accessDamage(x, known.id!, known)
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
      if (x.opponent.possible(id)) damage = Math.max(damage, accessDamage(x, id, f))
    }
  }
  // A facedown agenda can also deal damage after a nonwinning steal.
  // It cannot share a root with an asset, so reserve the larger hit.
  if (x.opponent?.list && s.root.some(f => !f.id && !x.m.checked?.includes(f.uid))) {
    for (const id of damagingAgendas)
      if (x.opponent.possible(id) && stealValue(id) < x.v.runner.goal - x.v.runner.points)
        damage = Math.max(damage, stealDamage(x, id) + scoreDamage(x))
  }
  return damage
}

const tagOperations = Object.keys(cardHints).filter(id => cardHints[id]?.tagDamage)
const successTags = Object.keys(cardHints).filter(id => cardHints[id]?.avoidSuccessTag)
const successHits = Object.keys(cardHints).filter(id => cardHints[id]?.successDamage)

export function lethalTagOperation(x: Context, grip: number, budget: number) {
  const { opponent } = x
  return !!opponent?.list && tagOperations.some(id => {
    const hit = cardHints[id]!.tagDamage!
    return !hit.onScore && grip < (hit.perTag ? 1 : hit.max) && opponent.possible(id) &&
      (cards[id].cost ?? 0) <= budget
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
  return x.hard && successHits.some(id => {
    const hit = cardHints[id]!.successDamage!
    return grip < hit.damage && credits < hit.preventCost && level >= hit.threat &&
      (opponent ? opponent.threat(id) : spec(c.identity)?.faction === cards[id].faction || has(c.discard, id))
  })
}

// Divide the remaining clicks between basic draws and credits. A card
// above the hand limit won't survive the discard phase. Run credits
// expire even earlier, before the Corp can play a response.
export function canRecover(x: Context, hand: number, credits: number, clicks: number, deck = x.v.runner.deck) {
  const limit = x.v.runner.handSize
  const draws = Math.max(0, Math.min(clicks, deck, limit - hand))
  for (let n = 0; n <= draws; n++)
    if (!responseRisk(x, Math.min(limit, hand + n), credits + clicks - n)) return true
  return false
}

export function tagPunishment({ v, opponent }: Context) {
  if (opponent) return opponent.threat('end_of_the_line')
  return v.corp.identity.id === 'au_co_the_gold_standard_in_clones' || spec(v.corp.identity)?.faction === 'weyland_consortium' ||
    has(v.corp.discard, 'end_of_the_line') || has(v.corp.discard, 'oppo_research')
}

// Estimate one hit. A scored agenda needs a viable scoring window.
// A known installed copy is already outside the hidden pool.
function canScoreNextTurn(x: Context, id: string) {
  if (!x.opponent?.list) return false
  const unknown = x.opponent.possible(id) > 0
  return x.v.servers.some(s => remote(s) && s.root.some(f => {
    if (f.id ? f.id !== id : !unknown || x.m.checked?.includes(f.uid)) return false
    const advances = Math.max(0, (cards[id].advancement ?? 0) - counters(f))
    return advances + Math.max(0, advances - x.v.corp.credits) <= 3
  }))
}

export function tagDamage(x: Context, tags: number) {
  if (!tags) return 0
  if (!x.opponent) return tagPunishment(x) ? 4 : 0
  let damage = 0
  for (const id of tagOperations) {
    const rule = cardHints[id]!.tagDamage!
    if (rule.onScore ? !canScoreNextTurn(x, id) : !x.opponent.threat(id)) continue
    damage = Math.max(damage, rule.perTag ? Math.min(tags, rule.max) : rule.max)
  }
  return damage
}

export function scoreDamage(x: Context) {
  let damage = 0
  for (const card of x.roots)
    if (card.rezzed) damage += firstAgendaDamage(card)
  return damage
}

// Jinteki's heist ice and agendas deal net damage. AirbladeX covers either
// during a run. DreamNet draws after ice and only on the first success.
export function runShield(x: Context) {
  if (x.v.heist?.job !== 'hq' || spec(x.v.corp.identity)?.faction !== 'jinteki') return 0
  return x.v.rig.reduce((n, f) => n + (f.id === 'airbladex_jsrf_ed' ? counters(f, 'power') : 0), 0)
}

export function successDraw(x: Context) {
  if (x.v.heist?.job !== 'hq' || x.m.success) return 0
  return Math.min(x.v.runner.deck, x.v.rig.filter(f => f.id === 'dreamnet').length)
}

export const stingDamage = (opponent: Face[]) => 1 + opponent.filter(f => f.id === 'sting').length

function backupDamage(v: View) {
  const systems = v.heist?.systems
  return Number(!!systems?.corp.includes('backup') && !systems.used.includes('backup'))
}

// Estimate possible damage from an unknown access. The winning steal
// ends play before scored/stolen triggers, but access ambushes fire first.
export function centralRisk(x: Context, s: Server, grip: number, via: string): 'steal' | 'access' | undefined {
  const { corp: c, runner: r } = x.v
  const jinteki = spec(c.identity)?.faction === 'jinteki'
  if (remote(s) || !r.deck || (!x.opponent?.list && !jinteki && !backupDamage(x.v))) return
  if (via === 'stargate' || via === 'chastushka' || via === 'pinhole_threading') return
  const archives = s.id === 'archives' && !cardHints[via]?.alternateAccess && via !== 'maintenance_access'
  if (archives && !c.discard.some(f => !f.id || isAgenda(f))) return
  const draws = via === 'bahia_bands' ? 2 : Number(via === 'jailbreak')
  const drawn = Math.min(draws + successDraw(x), r.deck)
  const remaining = grip + runShield(x) + drawn
  const pointsLeft = r.goal - r.points
  if (x.opponent?.list) {
    // Only triggers from a nonwinning steal can flatline the Runner.
    // A known card in Archives is already outside the unknown pool.
    for (const id of damagingAgendas) {
      if (stealValue(id, archives) >= pointsLeft) continue
      const possible = x.opponent.possible(id) > 0
      if (archives ? !has(c.discard, id) && !(possible && c.discard.some(f => !f.id)) : !possible) continue
      if (remaining < stealDamage(x, id) + scoreDamage(x)) return 'steal'
    }
    if (pointsLeft > 1 && remaining < scoreDamage(x)) return 'steal'
    if (!archives && traps.some(id => x.opponent!.possible(id) && remaining < accessDamage(x, id)))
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
  return x.roots.reduce((n, f) => n + (f.rezzed && f.id === 'magistrate_revontulet' ? 3 : 0), 0)
}

// Before the next card is revealed, only reserve the fee common to all agendas.
export function stealFee(x: Context, advancement = 0) {
  const cordon = x.v.corp.other.some(f => f.id === 'napd_cordon' && f.otherZone === 'resolving')
  return magistrateCost(x) + (cordon ? 4 + 2 * advancement : 0)
}

export type StealBudget = { hand: number; clicks: number; credits: number; runCredits: number; afterRun: number }

export function paySteal(x: Context, budget: StealBudget, id: string, fee: number) {
  const cost = cardHints[id]?.stealCost
  if (cost?.trashProgram && !installedProgram(x.v)) return
  const clicks = budget.clicks - (cost?.clicks ?? 0)
  const cash = budget.credits - Math.max(0, fee + (cost?.credits ?? 0) - budget.runCredits)
  if (clicks >= 0 && cash >= 0) return { clicks, cash }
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
  const payment = paySteal(x, budget, agenda.id!, stealFee(x, counters(agenda)))
  if (!payment) return
  const { clicks, cash } = payment
  let hand = budget.hand - ambushBuffer(x, s) - (has(s.root, 'daniela_jorge_inacio') ? 2 : 0)
  if (hand < 0) return

  const points = stealValue(agenda.id!, s.id === 'archives')
  const total = r.points + points
  if (total >= r.goal) return plan(48, 'Take the winning points before the Corp has another turn.')
  hand += backupDraw(v, successDraw(x))
  if (x.opponent?.list || v.heist?.job === 'hq' || agenda.id === 'fujii_asset_retrieval')
    hand -= stealDamage(x, agenda.id!)
  hand -= backupDamage(v) + scoreDamage(x)
  if (hand < 0) return
  const deniesWin = remote(s) && c.points + (spec(agenda).points ?? 0) >= c.goal && left(agenda) <= 3
  let bonus = points + (deniesWin ? 24 : 0)
  const tags = (r.tags || 0) + Number(facingBangun(v) && !agenda.facedown) +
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
  if (responseRisk(x, safeGrip, safeBank, Math.max(total, c.points))) bonus -= 5
  return plan(bonus, deniesWin ? 'Deny the Corp the points it needs to win.' : 'Steal the visible agenda.')
}

export function runFunding(v: View, s: Server, id: string) {
  let total = id === 'trick_shot' || id === 'aircheck' ? 4 : cardHints[id]?.runIncome?.funding ?? 0
  if (id === 'trick_shot' && v.focus?.id === id && v.phase !== 'action')
    total = counters(v.focus, 'credit')
  if (id === 'debbie_downtown_moreira') total += bank(v, id)
  if (remote(s) && s.ice.length && systemReady(v, 'perimeter')) total += perimeterCredits(s.ice.length)
  return total + publicRunCredits(v, s)
}
