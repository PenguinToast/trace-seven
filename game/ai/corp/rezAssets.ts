import { cardHints } from '../../registry.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { counters, iceBlank, isAgenda, left, plan, type Plan, printedScoreDamage, skip, spec, stealValue } from '../shared.ts'
import { iceEffects } from '../encounters.ts'
import { agendaRisk, centralAccesses } from './agendaRisk.ts'
import { rezPrice } from './defense.ts'
import { actionType } from './mirrormorph.ts'
import { missionAction } from './mission.ts'
import { neededInArchives } from './recycling.ts'
import { exposesTop, winningDraw } from './research.ts'
import { spendsLastTurns } from './drawCount.ts'
import { preserveArchives } from './regenesis.ts'
import { stealRisk, stoppedByUpgrade } from './rezUpgrades.ts'
import { canConcealAgenda, findScoringLine, plausibleDecoy, scoringPosition, type ScoringPosition } from './scoring.ts'
import { agendasInArchives, damage, economy, tags } from './tactics.ts'

const decoy = (x: Context, f: Face) =>
  canConcealAgenda(x) && x.v.servers.some(s => plausibleDecoy(s) && s.root.includes(f))

const installable = (p: Face) => ['ice', 'asset', 'upgrade', 'agenda'].includes(spec(p)?.type)
const active = (x: Context, id?: string) => x.roots.some(t => t.rezzed && t.id === id)
const threatened = (x: Context, f: Face) =>
  x.v.window === 'approach-server' && x.server(x.v.run?.server)?.root.includes(f)

function netOnApproach(x: Context, ice: Face) {
  if (iceBlank(ice)) return false
  // These public previews include damage without a type. The Fairchild
  // choices deal core damage and Flare deals meat damage.
  switch (ice.id) {
    case 'fairchild': case 'fairchild_3_0': case 'flare': return false
    // Variable amounts and delayed triggers have no fixed damage preview.
    case 'thoth': case 'kakugo': case 'chum': return true
    case 'chetana': return !!x.v.runner.hand.length
  }
  return iceEffects(ice, x.server(x.v.run?.server), x.v).some(fx =>
    fx && !fx.core && (fx.damage || (fx.damagePerTag && x.v.runner.tags)))
}

function netOnAccess(x: Context, target: Face, credits: number) {
  if (target.suppressed) return false
  switch (target.id) {
    case 'breached_dome': case 'city_works_project': return false // meat
    case 'project_junebug': return credits >= 1 && counters(target) > 0
    case 'esca': return !!x.v.runner.tags
    case 'mavirus': return target.rezzed
  }
  const hint = cardHints[target.id!]
  const access = hint?.accessDamage
  return !!hint?.stealDamage || (access && !access.core && credits >= access.cost &&
    (access.base > 0 || (access.perAdvancement && counters(target) > 0)))
}

function netOnScore(x: Context, id: string) {
  if (id === 'viral_weaponization') return true // at the end of this turn
  const hint = cardHints[id]
  return (hint?.scoreDamage?.type ?? hint?.tagDamage?.type ?? 'net') === 'net' &&
    printedScoreDamage(x.v, id) > 0
}

function stopWithTag(x: Context, f: Face) {
  return tags(x) && x.v.window === 'approach-server' && !threatened(x, f) &&
    stealRisk(x) && !stoppedByUpgrade(x)
    ? plan(18, 'Spend a tag to prevent access after the Runner has passed the ice.') : skip
}

// Use the same valuation for opening a click asset and using it. In a
// combined action menu this lets a better play go first, leaving the asset hidden.
function clickAsset(x: Context, position: ScoringPosition, f: Face, mode?: string): Plan {
  const { corp: c, runner: r } = x.v
  const reserve = Math.max(position.fullBudget, x.hard ? 14 : 9)
  switch (f.id) {
    case 'working_prototype':
      return plan(c.credits < 12 ? (mode === 'return-resource' ? 14 : 13) : 1, economy)
    case 'nanoetching_matrix':
      return plan(c.credits < 15 ? 8 : 1, economy)
    case 'regolith_mining_license':
      return plan(c.credits < reserve ? 8.4 : c.credits < 16 ? 3.6 : 0.9,
        'Take three credits from the mine for one click.')
    case 'roughneck_repair_squad':
      return c.clicks >= 3 && (c.badPub || c.credits < reserve)
        ? plan(c.badPub ? 10 : 7.3, 'Gain six credits and remove bad publicity.') : skip
    case 'humanoid_resources':
      return c.clicks >= 3 && c.deck > 3 && !spendsLastTurns(x, 3)
        ? plan(x.hard && !position.installed && c.deck > 5 ? 18 : 8.2,
            'Use three clicks for credits, cards and free plays.') : skip
    case 'calvin_b4l3y':
      return c.deck > 2 && c.hand.length <= c.handSize - 2 ? plan(6, 'Draw two cards into HQ.') : skip
    case 'prana_condenser':
      return c.clicks >= 2 && counters(f, 'power') > r.hand.length ? plan(80, damage) : skip
    case 'storgotic_resonator':
      return counters(f, 'power') ? plan(r.hand.length ? 5 : 80, damage) : skip
    default:
      return skip
  }
}

// Hide the fewest agendas that minimize the chance of losing this breach.
// Multiaccess can win on a pair even when neither agenda is lethal alone.
export function hqRescue(x: Context, capacity: number) {
  const { v } = x
  const hq = x.server('hq')
  let risk = hq && x.strategy.breach(hq)?.win
  if (!hq || !risk) return []
  const c = v.corp
  const slots = capacity - c.discard.filter(t => t.facedown && isAgenda(t)).length
  const agendas = c.hand.filter(isAgenda).sort((a, b) => stealValue(b.id!) - stealValue(a.id!))
  const accesses = centralAccesses(v, hq)
  let count = 0
  for (let n = 1; n <= slots && n <= agendas.length && risk; n++) {
    const hidden = agendas.slice(0, n)
    const hand = c.hand.filter(t => !hidden.includes(t))
    const after = agendaRisk({ ...v, corp: { ...c, hand } }, hq, accesses)!
    if (after.win < risk) {
      count = n
      risk = after.win
    }
  }
  return agendas.slice(0, count)
}

export function rezAsset(x: Context, position: ScoringPosition, f: Face): Plan {
  const { v } = x
  const { corp: c, runner: r } = v
  const own = v.active === 'corp'
  const action = own && (v.phase === 'action' || v.window === 'response')
  const beforeRun = own && v.window === 'end-window'
  const breach = v.window === 'approach-server' && !stoppedByUpgrade(x)
  const site = x.server(v.run?.server)
  const rescue = cardHints[f.id!]?.recycleArchives
  if (rescue) {
    const { count, drawOnRez } = rescue
    const free = v.actions.some(a => a.kind === 'rez' && a.card === f.uid && !rezPrice(a, f))
    if (action && free && winningDraw(x, drawOnRez, c.clicks))
      return plan(33, 'Draw the card that completes the win this turn.')
    if (c.deck < drawOnRez || (c.deck === drawOnRez && !c.discard.length)) return skip
    if (breach && ((site?.id === 'archives' && agendasInArchives(x)) || threatened(x, f)))
      return plan(16, 'Draw and recycle cards before the Runner can access them.')
    if (!action || !c.clicks || decoy(x, f)) return skip
    if (x.opponent?.list && free) {
      if (exposesTop(x, 1, drawOnRez)) return skip
      const overflow = c.hand.length + drawOnRez - c.handSize
      if (c.deck > drawOnRez + 2 && overflow < c.clicks &&
          (overflow <= 0 || c.hand.filter(isAgenda).length < count))
        return plan(15, 'Refill HQ while you still have clicks to play the cards.')
    }
    if (c.hand.length + drawOnRez <= c.handSize)
      return plan(9, 'Refill HQ while you still have clicks to play the cards.')
    if (x.hard && x.strategy.planFromDeck && !position.installed &&
        c.hand.filter(isAgenda).length > count && c.deck > drawOnRez + 4 && !agendasInArchives(x))
      return plan(7.5, 'Draw for options and recycle excess agendas at discard.')
    return skip
  }
  switch (f.id) {
    case 'front_company':
      return beforeRun ? plan(6, 'Force the first run onto a central server.') : skip
    case 'tiered_subscription':
      return beforeRun && !decoy(x, f)
        ? plan(6, 'Collect a credit when the first run begins.') : skip
    case 'b_1001':
      return stopWithTag(x, f)
    case 'magistrate_revontulet':
      return breach && stealRisk(x) ? plan(8, 'Add three credits to the cost of stealing.') : skip
    case 'vera_ivanovna_shuyskaya':
      return breach && stealRisk(x) && r.hand.length
        ? plan(4, 'Trash a card from the grip if the Runner steals an agenda.') : skip
    case 'hostile_architecture':
      return breach && site?.root.some(t => spec(t).trash != null &&
          spec(t).trash! <= r.credits + (v.run?.credits ?? 0))
        ? plan(5, 'Threaten meat damage for trashing an installed card.') : skip
    case 'trieste_model_bioroids': {
      const ice = x.face(v.run?.ice)
      return v.window === 'approach-ice' && ice?.rezzed && spec(ice).subtypes.includes('bioroid')
        ? plan(12, 'Prevent breakers from breaking the approaching bioroid.') : skip
    }
    case 'moon_pool':
      if (!f.rezzed && x.roots.some(t => t.id === f.id && t.rezzed && !t.suppressed)) return skip
      if (x.hard && x.strategy.planFromDeck && breach && site?.id === 'hq' &&
          hqRescue(x, cardHints[f.id]?.recycleAdvance ?? 0).length)
        return plan(10, 'Recycle agendas before the Runner can win from HQ.')
      return breach && site?.id === 'archives' && c.discard.some(t => t.facedown && isAgenda(t))
        ? plan(10, 'Recycle facedown agendas before the Archives breach.') : skip
    case 'drago_ivanov':
      return own && counters(f) >= 2 ? plan(20, 'Spend the advancements to tag the Runner.') : skip
    case 'prana_condenser': {
      const ice = x.face(v.run?.ice)
      const rez = v.actions.find(a => a.kind === 'rez' && a.card === f.uid)
      const credits = c.credits - (rez ? rezPrice(rez, f) : 0)
      if ((v.window === 'approach-ice' && ice?.rezzed && netOnApproach(x, ice)) ||
          (breach && site?.root.some(t => netOnAccess(x, t, credits))) ||
          (own && v.window === 'start-window' &&
            (active(x, 'reaper_function') || (active(x, 'bladderwort') && c.credits <= 4))))
        return plan(4, 'Convert net damage into credits and a power counter.')
      break
    }
    case 'calvin_b4l3y':
    case 'nanoetching_matrix':
    case 'vaporframe_fabricator':
      if (breach && threatened(x, f) && (f.id === 'nanoetching_matrix' ||
          (f.id === 'calvin_b4l3y' ? c.deck > 2 : c.hand.some(installable))))
        return plan(8, 'Enable the benefit if the Runner trashes this asset.')
      break
    case 'regolith_mining_license':
    case 'roughneck_repair_squad':
    case 'humanoid_resources':
      if (active(x, f.id)) return skip
      break
  }
  // Ambushes fire on access while facedown. Bass and Moon Pool are
  // rezzed by the scoring planner; other triggered assets wait for a play.
  if (!action || !c.clicks || position.line || position.scoreNow || decoy(x, f)) return skip
  return clickAsset(x, position, f)
}

export function assetAbility(x: Context, position: ScoringPosition, a: Action, f: Face): Plan {
  const { v } = x
  const c = v.corp
  if (cardHints[f.id!]?.recycleArchives) {
    // Against repeatable milling, wait for the access window. Clearing
    // one prize early can strand the next with no way to recycle it.
    if (x.opponent?.list && c.deck > 4 && v.run?.server !== 'archives' && !threatened(x, f) &&
        c.discard.filter(isAgenda).length < cardHints[f.id!]!.recycleArchives!.count &&
        Object.keys(x.opponent.list).some(id => cardHints[id]?.rdTop === 'trashOne'))
      return skip
    if (c.deck && v.run?.server !== 'archives' && !threatened(x, f) &&
        (preserveArchives(x) || neededInArchives(x))) return skip
    return c.discard.length && (agendasInArchives(x) || c.deck <= 4 || threatened(x, f))
      ? plan(17, 'Shuffle accessible cards back into R&D.') : skip
  }
  switch (f.id) {
    case 'cybersand_harvester':
      return counters(f, 'credit') && (threatened(x, f) || (c.credits < 3 && counters(f, 'credit') >= 4))
        ? plan(15, 'Cash out the credits stored on the harvester.') : skip
    case 'b_1001':
      return stopWithTag(x, f)
    case 'drago_ivanov':
    case 'moon_pool':
      return rezAsset(x, position, f)
    default:
      return v.active === 'corp' ? clickAsset(x, position, f, a.abilityMode) : skip
  }
}

function beforeScore(x: Context, id: string) {
  const { corp: c, runner: r } = x.v
  if (cardHints[id]?.firstAgendaDamage) return !x.m.success
  switch (id) {
    case 'magistrate_revontulet': return r.credits > 0
    case 'vera_ivanovna_shuyskaya': return r.hand.length > 0
    case 'the_powers_that_be': return c.hand.some(installable) || c.discard.some(installable)
    default: return false
  }
}

// React to the action that actually won the menu. A legal ice rez,
// double or score might never be chosen, or spend the same credits.
type Pick = Plan & { action: Action }
export function prepareAsset(x: Context, best: Pick): Pick {
  const { v } = x
  const a = best.action
  if (best.score <= 0 || (v.phase !== 'action' && !v.window)) return best
  const c = v.corp
  const target = x.face(a.card)
  const score = a.kind === 'score'
  if (score && c.points + (spec(target).points ?? 0) >= c.goal) return best
  // An Archives recycler may occupy the only defended scoring remote.
  // Use it before replacing it if the shuffle covers its compulsory draws.
  if (x.opponent?.list && a.kind === 'play' && a.server && target && isAgenda(target) && c.discard.length) {
    const site = x.server(a.server)
    const asset = site?.root.find(f => cardHints[f.id!]?.recycleArchives)
    if (site && asset && !findScoringLine(x, site, target, true) &&
        target.id !== 'regenesis' && !neededInArchives(x)) {
      const { count, drawOnRez } = cardHints[asset.id!]!.recycleArchives!
      const action = v.actions.find(t => t.card === asset.uid && (asset.rezzed
        ? t.kind === 'ability'
        : t.kind === 'rez' && !rezPrice(t, asset) && c.deck >= drawOnRez &&
          Math.min(count, c.discard.length) >= drawOnRez))
      if (action) return { ...best, action, reason: 'Recycle cards from Archives to free the remote for an agenda.' }
    }
  }
  const ice = a.kind === 'rez' && spec(target).type === 'ice'
  const collect = ice || (a.kind === 'rez' && v.active === 'corp' && c.clicks > 0)
  const layer = a.kind === 'play' && a.server && spec(target).type === 'ice' && !!a.serverInstall?.cost
  const operation = a.kind === 'play' && !a.server
  const repeat = v.phase === 'action' && x.m.wageActions && wageKey(a)
  const times = repeat ? (x.m.wageActions![repeat] ?? 0) + 1 : 0
  const hit = target?.id && (score ? netOnScore(x, target.id) : operation && (
    cardHints[target.id]?.directDamage?.type === 'net' || target.id === 'complete_image' ||
    (target.id === 'neurospike' && x.m.success) || (target.id === 'mindscaping' && best.score >= 79)))
  if (!score && !collect && !layer && !operation && !times && a.kind !== 'trash-resource') return best
  const cost = a.kind === 'rez' ? rezPrice(a, target)
    : a.kind === 'advance' ? 1 : a.kind === 'trash-resource' ? 2
    : a.creditCost ?? a.serverInstall?.cost ?? 0
  let position: ScoringPosition | undefined
  for (const action of v.actions) {
    if (layer && action.kind === 'ability' && action.id === 'vaporframe_fabricator')
      return { ...best, action, reason: 'Install another layer of ice without paying the install cost.' }
    if (action.kind !== 'rez' || action === a) continue
    const f = x.face(action.card)
    if (!f?.id || spec(f).type !== 'asset' || (spec(f).unique && active(x, f.id))) continue
    const id = f.id
    let reason: string
    if (score && beforeScore(x, id)) reason = 'Rez before scoring to collect this asset’s benefit.'
    else if ((ice && id === 'cybersand_harvester') || (collect && id === 'working_prototype'))
      reason = 'Collect counters from the next rez.'
    else if (times && cardHints[id]?.repeatClick === times) reason = 'Gain a click for repeating this action.'
    else if (layer && id === 'vaporframe_fabricator' && !active(x, id))
      reason = 'Waive the install cost of the next layer of ice.'
    else if (operation && id === 'synchrocyclotron' && !c.playedDouble &&
        spec(target).subtypes.includes('double') && !active(x, id))
      reason = 'Save a click on the first double operation of the turn.'
    else if (hit && id === 'prana_condenser' && best.score < 79 && v.runner.hand.length)
      reason = 'Convert net damage into credits and a power counter.'
    else if (id === 'storgotic_resonator' && (hit || a.kind === 'trash-resource' ||
        (operation && ['trust_operation', 'retribution'].includes(a.id ?? ''))) &&
        !spec(v.runner.identity).faction.startsWith('neutral'))
      reason = 'Collect a counter if you trash a card from the Runner’s faction.'
    else continue
    if ((!score && decoy(x, f)) || missionAction(x, action, f)?.score === skip.score) continue
    const remaining = c.credits - rezPrice(action, f)
    if (remaining < cost) continue
    if (!score) {
      position ??= scoringPosition(x)
      // Keep the scoring plan funded, including any basic advances
      // needed after an operation. An ice rez in that server is budgeted.
      const { line, installed, location, fullBudget } = position
      const reserve = line && installed ? line.cost + Math.max(0, left(installed) - line.amount)
        : fullBudget + (ice && location?.ice.includes(target!) ? 0 : cost)
      if (remaining < reserve) continue
    }
    return { ...best, action, reason }
  }
  return best
}

export function wageKey(a: Action) {
  if (a.kind === 'ability' && ['working_prototype', 'regolith_mining_license', 'storgotic_resonator'].includes(a.id ?? ''))
    return 'ability/' + a.card + '/' + (a.abilityMode ?? '')
  return actionType(a)
}
