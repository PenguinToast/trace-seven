import { advanceable } from '../../registry.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { iceEffects, price } from '../encounters.ts'
import { counters, has, isAgenda, left, plan, type Plan, remote, skip, spec, threat } from '../shared.ts'
import { rezPrice, serverDefense } from './defense.ts'
import { missionAction } from './mission.ts'
import { seisPriority } from './install.ts'
import { canFeedRegenesis } from './regenesis.ts'
import type { ScoringPosition } from './scoring.ts'

const ice = (f: Face) => spec(f)?.type === 'ice'
const advanced = (f: Face) => counters(f) > 0
const approaching = (x: Context) => x.v.window === 'approach-server'
const installedAt = (x: Context, f: Face) => x.v.servers.find(s => s.root.includes(f))
const quote = (x: Context, f: Face) => x.v.actions.find(a => a.kind === 'rez' && a.card === f.uid)

const replacesUnique = (x: Context, f: Face) =>
  spec(f).unique && x.roots.some(t => t.rezzed && t.id === f.id)

// If an ice is currently unaffordable it has no quote. Include visible
// Runner surcharges before paying for Ozetti to unlock that rez.
export function iceFee(x: Context, f: Face) {
  const gate = (f.iceTypes ?? spec(f).subtypes).includes('code gate')
  return (spec(f).cost ?? 0) + (has(x.v.runner.other, 'tread_lightly') ? 3 : 0) +
    x.v.rig.filter(t => t.id === 'fransofia_ward' || (gate && t.id === 'cats_cradle')).length
}

export function stealRisk(x: Context, s = x.server(x.v.run?.server)) {
  if (!s) return false
  const c = x.v.corp
  if (s.id === 'hq') return c.hand.some(isAgenda)
  if (s.id === 'archives') return c.discard.some(isAgenda)
  if (s.id === 'rd') return c.deck > 0
  return s.root.some(isAgenda)
}

// Use the same test before revealing Void and at its optional payment.
export function useVoid(x: Context, s: Server, credits = x.v.corp.credits) {
  const { corp, runner } = x.v
  if (credits < 2 || corp.hand.length < 2) return false
  if (!x.hard) return true
  const spare = corp.hand.filter(t => !isAgenda(t)).length
  const agenda = s.root.find(isAgenda)
  if (!agenda && remote(s)) return spare >= 4 && credits >= 6
  const points = spec(agenda)?.points ?? 0
  return spare + Number(canFeedRegenesis(x)) >= 2 ||
    corp.points + points >= corp.goal || runner.points + points >= runner.goal
}

// The rig can pay some tolls even with an empty pool. Use an upper bound
// when deciding whether a gate already guarantees a stop.
function outside(x: Context, s: Server) {
  return x.v.rig.reduce((n, f) => {
    const usable = ['penumbral_toolkit', 'methuselah', 'touchstone'].includes(f.id!) ||
      (f.id === 'cezve' && !remote(s)) || (approaching(x)
        ? f.id === 'azimat' || f.id === 'fencer_fueno'
        : f.id === 'trickster_taka' || f.id === 'mantle')
    return usable ? n + counters(f, 'credit') : n
  }, x.v.run?.credits ?? 0)
}

const archiveIce = (x: Context) => x.v.corp.discard.filter(f => ice(f) && f.facedown)
const endsRun = (f: Face) => iceEffects(f).some(effect => effect?.end === 'run')

function stops(x: Context, s: Server, f: Face) {
  const r = x.v.runner
  switch (f.id) {
    case 'manegarm_skunkworks': return r.clicks < 2 && r.credits + outside(x, s) < 5
    case 'cayambe_grid': return r.credits + outside(x, s) < 2 * s.ice.filter(advanced).length
    case 'nanisivik_grid': return archiveIce(x).some(endsRun)
    case 'anoetic_void': return useVoid(x, s)
    default: return false
  }
}

export function stoppedByUpgrade(x: Context) {
  const s = x.server(x.v.run?.server)
  return approaching(x) && !!s?.root.some(t => t.rezzed && stops(x, s, t))
}

export function movePriority(x: Context, s: Server, id?: string) {
  if (id === 'adrian_seis') return seisPriority(x, s)
  if (id === 'isaac_liberdade')
    return s.ice.filter(advanced).length + Number(s.ice.some(t => !advanced(t)) && !has(s.root, id))
  if (id === 'vovo_ozetti') return s.ice.filter(t => !t.rezzed && (spec(t).cost ?? 0) >= 2).length
  return 0
}

function recallTarget(x: Context) {
  const s = x.server(x.v.run?.server)
  if (!s || !approaching(x) || stoppedByUpgrade(x)) return
  // A reveal is public. Avoid paying a second counter for the same title
  // when priority returns after the first activation.
  const events = x.v.events ?? []
  for (let i = events.length - 1; i >= 0; i--) {
    const e = events[i]
    if (e.kind === 'run' && e.start) break
    if (e.kind === 'reveal' && e.side === 'corp') return
  }
  return recallAgenda(x, s)
}

export function recallAgenda(x: Context, s: Server) {
  const c = x.v.corp
  const exposed = s.id === 'hq' ? c.hand : s.id === 'archives' ? c.discard : s.root
  return c.hand.filter(t => isAgenda(t) && has(exposed, t.id!))
    .sort((a, b) => (spec(b).points ?? 0) - (spec(a).points ?? 0))[0]
}

// Reduced Service charges immediately; spending the last four credits
// here can leave an otherwise impenetrable scoring server defenseless.
export function serviceCounters(x: Context, s: Server, bank: number) {
  const room = x.v.servers.find(t => t.root.some(isAgenda))
  if (!room) return Math.min(4, bank)
  const defenses = { ...room, root: room.root.filter(t => t.id !== 'reduced_service') }
  const reserve = serverDefense(x, defenses, bank).paid
  if (room === s && 2 * Math.min(bank, 4) > x.v.runner.credits + 3) return Math.min(bank, 4)
  return Math.min(4, bank - reserve)
}

const toll = 'Make the Runner pay to pass this server after the last chance to jack out.'
const score = 'Rez before scoring to collect the agenda trigger.'
const access = 'Use the upgrade now that the Runner has committed to this server.'
const purge = 'Remove the virus counters before the Runner can spend them.'

function purgeNow(x: Context) {
  return (x.v.window === 'initiation' || approaching(x)) &&
    x.v.rig.some(t => counters(t, 'virus') >= 3 && (t.id !== 'conduit' || x.v.run?.server === 'rd'))
}

export function upgradeAbility(x: Context, f: Face): Plan {
  const s = x.server(x.v.run?.server)
  switch (f.id) {
    case 'the_red_room':
      return s && approaching(x) && stealRisk(x, s) && !stoppedByUpgrade(x)
        ? plan(16, 'Use a stored counter to stop this run after the ice.') : skip
    case 'perfect_recall':
      return recallTarget(x) ? plan(14, 'Reveal an agenda from HQ to prevent stealing its copies.') : skip
    case 'mavirus':
      return purgeNow(x) ? plan(15, purge) : skip
    case 'cold_site_server':
      return installedAt(x, f)?.root.some(isAgenda) && counters(f, 'power') < 3
        ? plan(8, 'Charge an extra click and credit to run on the agenda.') : skip
    default: return skip
  }
}

export function rezUpgrade(x: Context, position: ScoringPosition, f: Face): Plan {
  const { v } = x
  const s = installedAt(x, f)
  if (!s || replacesUnique(x, f)) return skip
  const { corp: c, runner: r } = v
  const end = v.active === 'corp' && v.window === 'end-window'
  const start = v.active === 'corp' && v.window === 'start-window'
  const target = x.server(v.run?.server)
  const fee = quote(x, f)?.creditCost ?? spec(f).cost ?? 0
  const bank = c.credits - fee
  const scoreCost = position.line && position.installed
    ? position.line.cost + Math.max(0, left(position.installed) - position.line.amount) : 0

  switch (f.id) {
    case 'la_costa_grid':
      if (bank < scoreCost - Number(s === position.location))
        return skip
      return start && s.root.some(t => isAgenda(t) ? left(t) > 0 : advanceable.has(t.id!))
        ? plan(32, 'Place a free advancement when your turn begins.') : skip
    case 'cayambe_grid':
      if (start && s.ice.length && bank >= scoreCost)
        return plan(8, 'Advance protecting ice and raise the toll to approach this server.')
      break
    case 'the_holo_man':
      // The scoring planner handles uses in the same root.
      return start && position.location && position.location !== s && bank >= 4 && !position.scoreNow
        ? plan(7, 'Move The Holo Man to the agenda before your turn begins.') : skip
    case 'hype_machine':
      return !fee && v.window === 'end-window'
        ? plan(9, 'Bank a free advancement before the rez discount expires.') : skip
    case 'mercia_b4ll4rd':
      return v.active === 'corp' && !c.clicks && v.window === 'response' && c.hand.some(ice)
        ? plan(7, 'Install an ice when the action phase ends.') : skip
    case 'adrian_seis':
    case 'vovo_ozetti':
    case 'isaac_liberdade':
      if (end && v.servers.some(t => t !== s && movePriority(x, t, f.id) > movePriority(x, s, f.id)))
        return plan(7, 'Move this upgrade to a server where it can protect more cards.')
      break
    case 'cold_site_server':
      return v.active === 'corp' && v.window === 'response' && c.clicks &&
        !position.line && !position.scoreNow && s.root.some(isAgenda)
        ? plan(8, 'Set a click toll before the Runner can run on this agenda.') : skip
    case 'reduced_service':
      return end && stealRisk(x, s) && serviceCounters(x, s, bank) > 0
        ? plan(7, 'Set the run cost before the Runner can initiate a run.') : skip
    case 'mavirus':
      if (purgeNow(x)) return plan(15, purge)
      break
  }

  if (!target) return skip
  if (target === s) {
    if (f.id === 'mitra_aman' && (v.window === 'initiation' || v.window === 'inward') && v.run!.position)
      return plan(18, 'Gain three credits when the Runner approaches the next ice.')
    // Smart can group the remote's encounter defenses with the last
    // chance to rez Mitra, immediately before an already rezzed layer.
    const upcoming = v.window === 'initiation' || v.window === 'inward'
      ? s.ice[v.run!.position - 1] : undefined
    const layer = v.window === 'approach-ice' ? x.face(v.run?.ice) : upcoming?.rezzed ? upcoming : undefined
    if (layer && layer.rezzed) {
      if (f.id === 'isaac_liberdade' && advanced(layer) && Number.isFinite(price(x, layer, s)))
        return plan(12, 'Raise the strength of this advanced ice before the encounter.')
      if (f.id === 'zato_city_grid' && endsRun(layer) && Number.isFinite(price(x, layer, s)))
        return plan(12, 'Use an end-the-run subroutine before the Runner can break it.')
      if (f.id === 'shackleton_grid' && outside(x, s))
        return plan(12, 'Threaten damage for spending hosted or temporary run credits.')
    }
    // Ozetti can make a previously unaffordable ice appear in the menu.
    if (f.id === 'vovo_ozetti' && layer && !layer.rezzed && !quote(x, layer) &&
        (s.id !== 'hq' || c.hand.some(isAgenda) || !x.hard || bank >= 6 || has(v.rig, 'red_team')) &&
        iceFee(x, layer) === bank + 2)
      return plan(14, 'Lower the rez cost of the approached ice into reach.')
  }

  if (!approaching(x) || stoppedByUpgrade(x)) return skip
  if (f.id === 'perfect_recall' && recallTarget(x))
    return plan(14, 'Protect an exposed agenda with a matching copy from HQ.')
  if (f.id === 'the_red_room' && stealRisk(x, target)) return plan(7, access)
  if (target !== s) return skip
  const threatened = stealRisk(x, s)
  switch (f.id) {
    case 'manegarm_skunkworks':
    case 'cayambe_grid':
      if (f.id === 'cayambe_grid' && !s.ice.some(advanced)) return skip
      return plan(stops(x, s, f) ? 19 : 12, toll)
    case 'anoetic_void':
      return useVoid(x, s, bank) ? plan(17, 'End this run for two credits and two cards from HQ.') : skip
    case 'nanisivik_grid':
      return archiveIce(x).length ? plan(stops(x, s, f) ? 18 : 10, access) : skip
    case 'letheia_nisei':
      return s.ice.some(t => t.rezzed) ? plan(10, 'Force another trip through the ice with a Psi bid.') : skip
    case 'flagship':
      return plan(12, 'Prevent successful-run effects and limit central access.')
    case 'adrian_seis':
      return !s.root.some(t => t.rezzed && t.id === 'flagship') &&
        (threatened || s.root.some(t => t !== f)) ? plan(10, access) : skip
    case 'daniela_jorge_inacio':
    case 'amaze_amusements':
      return threatened ? plan(9, access) : skip
    case 'tucana':
      return threatened && c.deck ? plan(9, access) : skip
    case 'angelique_garza_correa':
      return bank >= 2 ? plan(r.hand.length < 2 ? 20 : 7, access) : skip
    case 'mavirus':
      return !r.hand.length || bank >= 5 ? plan(9, access) : skip
    case 'shackleton_grid':
      return outside(x, s) ? plan(11, access) : skip
    case 'mahkota_langit_grid':
      return s.root.some(t => spec(t).type === 'asset') ? plan(8, 'Increase the cost to trash the asset.') : skip
    case 'yakov_erikovich_avdakov':
      return plan(8, 'Collect two credits for each installed card trashed here.')
    // Ganked!, Mr. Hendrik and Increased Drop Rates work facedown.
    // Vladisibirsk is handled by the scoring line. Rez discounts and
    // install payoffs below wait for the specific play they improve.
    default: return skip
  }
}

type Pick = Plan & { action: Action }

function beforeScore(x: Context, best: Pick) {
  const agenda = x.face(best.action.card)
  const c = x.v.corp
  if (!agenda || c.points + (spec(agenda).points ?? 0) >= c.goal) return best
  const s = installedAt(x, agenda)
  for (const f of x.roots) {
    if (f.rezzed || replacesUnique(x, f)) continue
    const red = f.id === 'the_red_room' && !x.m.success
    const local = s?.root.includes(f) && (f.id === 'djupstad_grid' || f.id === 'perfect_recall' ||
      (c.deck > 0 && (f.id === 'tucana' || f.id === 'malapert_data_vault')))
    if (!red && !local) continue
    const action = quote(x, f)
    if (action && missionAction(x, action, f) !== skip)
      return { action, score: best.score + 1, reason: score }
  }
  return best
}

// Precede an actual install or rez with its support. The next menu is
// ranked afresh and cannot offer another rez of the same physical card.
export function prepareUpgrade(x: Context, best: Pick) {
  if (best.action.kind === 'score') best = beforeScore(x, best)
  const a = best.action
  if (best.score <= 0 || (a.kind !== 'rez' && !(a.kind === 'play' && a.server))) return best
  const target = x.face(a.card)
  if (!target) return best
  const s = a.kind === 'play' ? x.server(a.server) :
    ice(target) ? x.server(x.v.run?.server) : installedAt(x, target)
  if (!s) return best
  for (const f of s.root) {
    if (f.rezzed || f === target) continue
    if (!['vovo_ozetti', 'mahkota_langit_grid', 'tranquility_home_grid', 'brasilia_government_grid'].includes(f.id!))
      continue
    const action = quote(x, f)
    if (!action || missionAction(x, action, f) === skip || replacesUnique(x, f)) continue
    const cost = rezPrice(action, f)
    let reason: string | undefined
    if (a.kind === 'play') {
      if (f.id === 'tranquility_home_grid' && !ice(target) && !s.root.some(t => t.installedThisTurn) &&
          !a.serverInstall?.required?.includes(f.uid) && cost < 2)
        reason = 'Collect two credits on the first install in this root.'
    } else {
      const saved = Math.min(2, rezPrice(a, target))
      if (f.id === 'vovo_ozetti' && (ice(target) || threat(x.v) >= 4) && saved > cost)
        reason = 'Lower the rez cost of the next card in this server.'
      if (f.id === 'mahkota_langit_grid' && (ice(target) || spec(target).type === 'asset') &&
          saved > 0 && saved >= cost)
        reason = 'Use recurring credits for this rez and future defenses.'
      if (f.id === 'brasilia_government_grid' && ice(target) && !cost &&
          x.v.servers.some(t => t.ice.some(q => q.rezzed)) && Number.isFinite(price(x, target, s)))
        reason = 'Trade another rez for extra ice strength on this run.'
    }
    if (reason) return { action, score: best.score + 1, reason }
  }
  return best
}
