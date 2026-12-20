import { cardHints } from '../../registry.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { counters, has, isAgenda, left, plan, type Plan, remote, skip, spec } from '../shared.ts'
import { defaultServer, findScoringLine, scoringBlocked, scoringPoints } from './scoring.ts'
import { acceleration, economy } from './tactics.ts'

const jemison = 'jemison_astronautics_sacrifice_audacity_success'
const oberth = 'oberth_protocol', town = 'corporate_town'
const forfeit = (f: Face) => f.id === oberth || f.id === town
const worth = (f: Face) => spec(f).points ?? 1 // e.g. Public Support
const protect = 'Protect the server that benefits most.'

// Plan a profitable score using one sacrifice. If a tool must be
// installed, install it first. Delay the rez until there's a target for
// Jemison's counters. Only Oberth on this server improves a basic advance.
function sacrificeScore(x: Context, agenda: Face, site: Server, tool: Face) {
  const c = x.v.corp
  const install = c.hand.includes(agenda), setup = c.hand.includes(tool)
  if (scoringBlocked(x, agenda, install) || left(agenda) <= 0 || tool.suppressed ||
      (tool.id === town && (tool.rezzed || site.root.includes(tool)))) return
  const points = scoringPoints(x, agenda)
  const bonus = tool.id === oberth && (setup || site.root.includes(tool)) && !tool.turnLimits?.some(t => t.used)
  const steps = Math.max(0, left(agenda) - (tool.rezzed ? 0 : 2))
  const clicks = steps - Number(bonus && steps >= 2)
  if (!tool.rezzed && (points <= 1 || !c.scored.some(f => worth(f) === 1))) return
  const price = tool.rezzed ? 0 : spec(tool).cost ?? 0
  if (c.clicks < clicks + Number(setup) + Number(install) || c.credits < price + clicks) return
  // A free counter is useful even when another scoring tool could work.
  // Don't forfeit or pay a setup click for a score we can make anyway.
  if (tool.rezzed ? !bonus || clicks === steps : findScoringLine(x, site, agenda, install)) return
  const net = points - Number(!tool.rezzed)
  return plan((net + c.points >= c.goal ? 42 : 25) + net + Number(bonus) * 0.2, acceleration)
}

function jemisonPlay(x: Context, a: Action, f: Face) {
  const { v } = x, c = v.corp
  if (a.kind === 'select' && v.focus?.id === jemison)
    return isAgenda(f) && left(f) > 0 ? plan(16 + worth(f), acceleration)
      : f.id === 'ice_wall' ? plan(5, protect) : skip
  if (a.kind === 'rez' && forfeit(f)) {
    if (v.phase === 'action' && v.active === 'corp') {
      for (const s of v.servers) {
        const t = s.root.find(isAgenda)
        const score = t && sacrificeScore(x, t, s, f)
        if (score) return score
      }
    }
    return skip
  }
  if (a.kind === 'rez' && f.id === 'archer' && !c.scored.some(t => worth(t) === 1)) return skip
  if (v.phase !== 'action' || v.active !== 'corp' || !['play', 'advance'].includes(a.kind)) return
  const s = x.server(a.server) ?? v.servers.find(t => t.root.includes(f)) ?? defaultServer
  const installed = x.roots.find(isAgenda)
  if (isAgenda(f) && (!installed || installed === f)) {
    if (s.root.some(t => spec(t).type === 'asset')) return
    for (const tool of x.roots) if (forfeit(tool) && (a.kind === 'play' || tool.rezzed)) {
      const score = sacrificeScore(x, f, s, tool)
      if (score) return score
    }
  }
  if (a.kind !== 'play') return
  if (forfeit(f)) {
    if (f.id === town ? s.id !== 'new' :
        !remote(s) || has(s.root, oberth) || s.root.some(t => spec(t).type === 'asset') ||
        installed && !s.root.includes(installed)) return skip
    for (const agenda of installed ? [installed] : c.hand.filter(isAgenda)) {
      const score = sacrificeScore(x, agenda, s, f)
      if (score) return score
    }
    return !installed && !has(x.roots, f.id!) ? plan(5 + Number(!!s.ice.length), acceleration) : skip
  }
  if (!installed && f.id === 'public_support' && s.id === 'new') return plan(9, acceleration)
}

const oversight = 'oversight_ai'
const adonis = 'adonis_campaign'
const off = 'off_the_grid', crisium = 'crisium_grid'
const reclaim = (f: Face) => f.hosted?.some(t => t.id === oversight) ? spec(f).cost ?? 0 :
  f.id === adonis && counters(f, 'credit') === 3 ? 4 : 0

// A successful HQ run removes Off the Grid. Crisium there forces at
// least another visit, even if the Runner can pay to trash it.
function scoringGrid(x: Context, a: Action, f: Face) {
  const c = x.v.corp, hq = x.server('hq')
  if (!hq) return
  const shield = hq.root.find(t => t.id === crisium && !t.suppressed)
  if (a.kind === 'play') {
    if (f.id === crisium && a.server === 'hq' && !shield && (has(x.roots, off) || has(c.hand, off)))
      return plan(12, protect)
    const site = x.server(a.server) ?? defaultServer
    if (!shield || !remote(site) || site.root.some(t => spec(t).type === 'asset') || x.roots.some(isAgenda)) return
    if (f.id === off && !has(x.roots, off) && c.credits >= 9)
      return plan(13 + 0.2 * site.ice.length, protect)
    const grid = site.root.find(t => t.id === off && !t.suppressed)
    if (isAgenda(f) && grid && left(f) <= c.clicks + 2 && !findScoringLine(x, site, f, true) &&
        c.credits >= left(f) + (grid.rezzed ? 0 : 6) + (shield.rezzed ? 0 : 3))
      return plan(16 + worth(f), acceleration)
  } else if (a.kind === 'rez' && (f.id === off || f === shield)) {
    const site = x.v.servers.find(s => s.root.some(isAgenda) && has(s.root, off))
    if (f.id === off && !site?.root.includes(f)) return skip
    if (!site || !shield) return
    const agenda = site.root.find(isAgenda)!
    if (x.v.active === 'corp' && findScoringLine(x, site, agenda, false)) return skip
    const cost = (site.root.some(t => t.id === off && t.rezzed) ? 0 : 6) + (shield.rezzed ? 0 : 3)
    if (c.credits >= cost + left(agenda)) return plan(20, protect)
  }
}

function bluePlay(x: Context, a: Action, f: Face) {
  const { v } = x, c = v.corp
  // Return Adonis before its final payout would trash it. Do not pull
  // ordinary ice from a defended server just to pay for it again later.
  if (a.trigger && cardHints[f.id!]?.returnRezzedForCredits && x.roots.some(t => reclaim(t))) return plan(18, economy)
  if (a.kind === 'select' && !a.trigger && cardHints[v.focus?.id!]?.returnRezzedForCredits)
    return reclaim(f) ? plan(10 + reclaim(f), economy) : skip
  if (f.id === crisium || f.id === off || a.kind === 'play' && isAgenda(f)) {
    const grid = scoringGrid(x, a, f)
    if (grid) return grid
  }
  if (a.kind !== 'play' || x.roots.some(isAgenda)) return
  const price = (t: Face) => spec(t).cost ?? 0
  if (f.id === oversight && v.servers.some(s => s.ice.some(t => !t.rezzed && price(t) >= 6)))
    return plan(15, economy)
  if (spec(f).type === 'ice' && price(f) >= 6 && has(c.hand, oversight) && c.clicks >= 2 &&
      (a.poolAfter ?? c.credits) >= 1 && (a.server === 'hq' || a.server === 'rd')) {
    const s = x.server(a.server)!
    return plan(12 + price(f) / 10 - s.ice.length, economy)
  }
  if (f.id === adonis && a.server === 'new' && c.credits >= 4) return plan(8, economy)
}

export function weylandPlan(x: Context, a: Action, f?: Face): Plan | undefined {
  const identity = x.v.corp.identity
  if (x.easy || identity.suppressed || !f?.id || f.selected) return
  if (identity.id !== jemison && !cardHints[identity.id!]?.returnRezzedForCredits) return
  if (a.pickPurpose === 'forfeit')
    return plan(14 - 3 * worth(f) - Math.min(2, counters(f, 'agenda')), acceleration)
  return identity.id === jemison ? jemisonPlay(x, a, f) : bluePlay(x, a, f)
}
