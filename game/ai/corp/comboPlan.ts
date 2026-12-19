import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { counters, has, isAgenda, left, plan, type Plan, remote, skip, spec } from '../shared.ts'
import { scoringBlocked, scoringPoints } from './scoring.ts'
import { scoringDefense } from './defense.ts'
import { acceleration, economy } from './tactics.ts'

const committee = 'efficiency_committee'
const imaging = 'cerebral_imaging_infinite_frontiers'
const labor = 'biotic_labor'
const ship = 'shipment_from_sansan'
const titan = 'titan_transnational_investing_in_your_future'
const atlas = 'project_atlas'
const diagnostics = 'accelerated_diagnostics'
const couriers = 'red_planet_couriers'
const trick = 'trick_of_light'
const built = 'weyland_consortium_because_we_built_it'
const spaceIce = new Set(['asteroid_belt', 'nebula', 'orion', 'wormhole'])
const retrieve = 'Retrieve the card most useful for your next score.'
const bank = 'Bank the credits and keep the agenda in HQ for a score next turn.'
const advance = 'Use this accelerator to finish the agenda before the Runner has another turn.'

type Line = { fee: number; biotics: number; agendaClicks: number; basic: number }

// Biotic creates one net click. Committee needs a click to activate and
// forbids subsequent basic advances, but Shipment still *places* counters.
// Enumerate payment counts instead of permutations of identical copies.
function sequence(need: number, clicks: number, install: boolean, locked: boolean,
    biotics: number, shipments: number, agendaClicks: number) {
  if (need < 1 || clicks < 1) return
  let best: Line | undefined
  for (let s = 0; s <= Math.min(shipments, Math.ceil(need / 2)); s++) {
    const basic = Math.max(0, need - 2 * s)
    if (locked && basic) continue
    for (let b = 0; b <= Math.min(biotics, need); b++) {
      const spare = clicks + b - Number(install) - basic
      const gain = Math.max(0, 2 * s - spare)
      if (gain > agendaClicks || (gain && basic > 0 && spare < 1)) continue
      const fee = 4 * b + basic
      if (!best || fee < best.fee) best = { fee, biotics: b, agendaClicks: gain, basic }
    }
  }
  return best
}

const menus = new WeakMap<Context, Map<Action, Plan>>()
function schedules(x: Context) {
  const { v, m } = x, { corp: c, actions } = v
  const result = new Map<Action, Plan>()
  const offer = (a: Action | undefined, score: number, reason: string) => {
    if (a && (result.get(a)?.score ?? -Infinity) < score) result.set(a, plan(score, reason))
  }
  const play = (id: string) => actions.find(a => a.kind === 'play' && a.id === id && !a.secondary)
  const committees = c.scored.filter(f => f.id === committee && !f.suppressed)
  const reserve = committees.reduce((n, t) => n + counters(t, 'agenda'), 0)
  const locked = committees.some(t => m.usedTools?.includes(t.uid))
  const laborCount = c.hand.filter(f => f.id === labor).length
  const shipments = c.hand.filter(f => f.id === ship).length
  const extra = actions.find(a => a.kind === 'ability' && a.id === committee)
  const agendas = x.roots.filter(isAgenda)
  if (!agendas.length) agendas.push(...c.hand.filter(isAgenda))
  for (const f of agendas) {
    const install = c.hand.includes(f)
    if (scoringBlocked(x, f, install)) continue
    const place = actions.find(a => a.kind === 'play' && a.card === f.uid && a.server === 'new')
    const add = actions.find(a => a.kind === 'advance' && a.card === f.uid)
    const award = scoringPoints(x, f)
    const win = award + c.points >= c.goal
    const need = left(f)
    const line = sequence(need, c.clicks, install, locked, laborCount, shipments, reserve)
    // Spending CI's last credits also discards HQ at turn end. Never
    // start that sequence for two points while another agenda is stranded.
    const floor = install && !win && c.identity.id === imaging && !c.identity.suppressed && c.deck > 2
      ? Math.min(12, Math.max(4, c.hand.length - 3)) : 0
    const fresh = install && c.deck && !win ? sequence(need, 3, true, false, laborCount, shipments, reserve) : undefined
    if (line && c.credits >= line.fee + floor && !(fresh && fresh.biotics < line.biotics)) {
      // Avoid opening a server with a line that cannot start. Set up
      // the click supply before spending the last click on the install.
      const a = line.biotics ? play(labor) :
        line.agendaClicks && !line.basic ? extra :
        install ? place : line.basic ? add : play(ship)
      offer(a, (win ? 47 : 29) + award + Number(f.id === committee && !reserve) - line.fee * 0.06, advance)
      continue
    }
    if (!install || !c.deck) continue
    const next = fresh || sequence(need, 3, true, false, laborCount, shipments, reserve)
    if (next && (next.fee <= c.credits + c.clicks || floor)) {
      // Bank now instead of installing early. A next-turn plan uses
      // only the cards already held and surviving agenda counters.
      if (next.fee + floor > c.credits)
        offer(actions.find(a => a.kind === 'credit'), 8.3, bank)
      for (const a of actions) if (a.kind === 'play' && a.card === f.uid) offer(a, 0, bank)
    }
  }
  return result
}

function recycleValue(x: Context, id: string) {
  const { corp: c } = x.v
  const reserve = c.scored.some(f => f.id === committee && counters(f, 'agenda'))
  if (c.identity.id === imaging && c.credits < 13 && !has(c.hand, id)) {
    if (id === 'violet_level_clearance' && c.deck >= 9) return 26
    if (id === 'restructure' && c.credits >= 9 || id === 'hedge_fund' && c.credits >= 4) return 24
    if ((id === 'blue_level_clearance' || id === 'green_level_clearance') && c.deck >= 5) return 23
  }
  if (id === ship && reserve && !has(c.hand, ship)) return 22
  if (id === labor && c.hand.filter(t => t.id === labor).length < 2) return 20
  if (id === 'hedge_fund' || id === 'green_level_clearance') return c.credits >= 12 ? 5 : 11
  return 0
}

function archivePlan(x: Context, a: Action, f?: Face) {
  const { v } = x, { corp: c, focus } = v
  const id = f?.id
  if (a.kind === 'play' && (id === 'archived_memories' || id === 'reclamation_order') &&
      c.discard.some(t => recycleValue(x, t.id!) > 15))
    return plan(c.hand.some(isAgenda) ? 10 : 6, retrieve)
  if ((a.kind === 'select' || a.kind === 'choice') &&
      (focus?.id === 'reclamation_order' || focus?.id === 'archived_memories' || focus?.id === 'project_vitruvius')) {
    if (id && !f?.selected && has(c.discard, id)) {
      const value = recycleValue(x, id)
      if (value) return plan(35 + value, retrieve)
    }
  }
}

function ci(x: Context, a: Action, f?: Face) {
  const { v } = x, { corp: c, focus } = v
  const id = f?.id
  if (v.phase === 'action' && c.clicks) {
    let menu = menus.get(x)
    if (!menu) menus.set(x, menu = schedules(x))
    if (menu.has(a)) return menu.get(a)
    if (id === committee && a.kind === 'ability') return skip
  }
  const recycled = archivePlan(x, a, f)
  if (recycled) return recycled
  if (c.identity.id !== imaging) return
  if (a.discardCount && !f?.selected && (id === 'archived_memories' || id === 'reclamation_order') &&
      c.discard.some(t => recycleValue(x, t.id!) >= 20)) return plan(1, retrieve)
  if (a.kind === 'play') {
    if (id === 'hasty_relocation') return has(c.hand, diagnostics) && c.clicks > 1 && c.deck > 5 && c.credits >= 5
      ? plan(10, retrieve) : skip
    if (id === diagnostics && x.m.relocated) return plan(29, retrieve)
    // HQ size *is* the bank. Prefer transactions and the first two
    // central guards to sinking tempo in an empty scoring remote.
    if (id === 'hedge_fund' || id === 'restructure' || id === 'violet_level_clearance' && c.deck >= 9 ||
        id === 'green_level_clearance' && c.deck > 3 ||
        (id === 'blue_level_clearance' || id === 'ultraviolet_clearance') && c.deck > 7)
      return plan(c.credits < 16 ? 13 : c.credits < 20 ? 9.7 : 6, economy)
    if (id && spec(f)?.type === 'ice' && a.server && !x.roots.some(isAgenda)) {
      const site = x.server(a.server)
      if (!site || !['hq', 'rd'].includes(site.id)) return plan(2, bank)
      if (!site.ice.length) return plan(11 - (spec(f).cost ?? 0) * 0.1, bank)
    }
    if (a.server && f && isAgenda(f) && !x.server(a.server)?.ice.length && c.deck > 3) return skip
  }
  if (a.kind === 'draw' && c.deck > 5 && c.credits > c.hand.length + 2 && !x.roots.some(isAgenda))
    return plan(c.hand.filter(isAgenda).length >= 3 ? 5 : 6.7, retrieve)
  if (a.kind === 'credit' && c.credits <= Math.max(7, c.hand.length) && !x.roots.some(isAgenda))
    return plan(7, bank)
  if (a.kind !== 'choice' && a.kind !== 'select') return
  if (focus?.id === 'fast_track' && id && isAgenda(f!))
    return plan(15 - left(f!) + Number(id === committee && !has(c.scored, committee) &&
      c.hand.filter(o => o.id === labor).length >= 2) * 4, retrieve)
  if (focus?.id === 'hasty_relocation' && id && has(c.hand, diagnostics)) {
    // Draw and shuffle effects displace the remaining diagnostics targets.
    const value = id === labor ? 16 : id === 'hedge_fund' ? 18 :
      id === ship && x.roots.some(isAgenda) ? 15 :
      id === 'reclamation_order' || id === 'archived_memories' ? 12 :
      id === diagnostics || isAgenda(f!) ? -10 : spec(f)?.type === 'operation' ? 4 : 1
    return plan(value, retrieve)
  }
  if (focus?.id === diagnostics && id && spec(f)?.type === 'operation') {
    if (id === ship) return x.roots.some(isAgenda) ? plan(20, advance) : skip
    if (id === 'hedge_fund') return plan(25, economy)
    if (id === labor) return plan(18, acceleration)
    if (id === 'reclamation_order' || id === 'archived_memories') return plan(15, retrieve)
    if (id === 'power_shutdown' || id === diagnostics || id === 'hasty_relocation') return skip
    if (id.includes('level_clearance')) return c.deck > 4 ? plan(7, economy) : skip
  }
}

// A second counter on one card enables Trick; spreading the rest
// feeds Mass Commercialization and the identity on several routes.
function iceCounter(x: Context, f: Face, batch: number) {
  const n = counters(f), c = x.v.corp
  const space = !f.rezzed && spaceIce.has(f.id!)
  if (space && n < 3) return 10
  if (!n && (f.id === 'tyrant' || f.id === 'woodcutter' || f.id === 'swarm')) return 10
  if (has(c.hand, trick) && n < 2 && n + batch >= 2 &&
      !x.v.servers.some(s => s.ice.some(t => counters(t) >= 2))) return 9
  if (!n) return f.id === 'ice_wall' || f.id === 'fire_wall' || f.id === 'colossus' ? 8.1 : 7
  if (f.id === 'colossus' && n < 3) return 6
  return has(c.hand, couriers) ? 4 : 1
}

function builder(x: Context, a: Action, f: Face) {
  const { v } = x, { corp: c } = v
  if (a.kind === 'ability' && f.id === 'firmware_updates') return plan(18, acceleration)
  if (a.kind === 'select' && !a.trigger && !f.selected && spec(f).type === 'ice' &&
      ['firmware_updates', 'dedication_ceremony', 'space_camp', 'shipment_from_kaguya'].includes(v.focus?.id ?? ''))
    return plan(iceCounter(x, f, v.focus?.id === 'dedication_ceremony' ? 3 : 1) + 10, acceleration)
  if (a.kind === 'discard' && f.id === 'space_camp') return plan(21, acceleration)
  if (a.kind === 'advance' && spec(f).type === 'ice' && !x.roots.some(isAgenda)) {
    if (c.deck <= 3 && !has(c.hand, trick) && !has(c.hand, couriers)) return skip
    const value = iceCounter(x, f, 1)
    if (c.identity.id === built && counters(c.identity, 'credit') && value >= 7)
      return plan(value, acceleration)
    if (value >= 7 && (c.credits >= 4 || (value === 10 && c.credits >= 2)))
      return plan(value - 0.7, acceleration)
    if (counters(f) && value <= 4) return skip
  }
  if (a.kind !== 'play') return
  if (f.id === 'shipment_from_kaguya' && !x.roots.some(isAgenda) &&
      v.actions.filter(t => t.kind === 'advance' && spec(x.face(t.card))?.type === 'ice').length >= 2)
    return plan(10.5, acceleration)
  if (c.identity.id === built && spaceIce.has(f.id!) && c.clicks >= 2 &&
      (a.server === 'rd' || a.server === 'hq') && !x.server(a.server)?.ice.length &&
      c.credits >= (spec(f).cost ?? 0) - 3 * (c.clicks - 1) + (c.clicks - 2))
    return plan(8.4, acceleration)
  if (f.id === 'space_camp') return skip
  if (f.id === 'dedication_ceremony') return v.servers.some(s => s.ice.some(t => t.rezzed)) ?
    plan(10, acceleration) : skip
  if (!has(c.hand, couriers) || !isAgenda(f) || left(f) < 5 || !c.deck || x.roots.some(isAgenda)) return
  const site = x.server(a.server)
  if (!site || !remote(site) || !site.ice.length || site.root.some(t => spec(t).type === 'asset')) return
  const stock = v.servers.reduce((sum, s) => sum + s.ice.reduce((n, t) => n + counters(t), 0), 0)
  const basic = Math.max(0, left(f) - stock)
  if (basic >= c.clicks || c.credits < basic + 5) return
  // Couriers consumes a whole turn. Leave the source counters and
  // the five credits intact until the scoring window.
  const guard = scoringDefense(x, site, c.credits - basic - 5)
  if (guard.stop || guard.toll > v.runner.credits + 3)
    return plan(21 + scoringPoints(x, f), acceleration)
}

function atlasTarget(x: Context, id: string) {
  const { corp: c } = x.v
  if (has(c.hand, id)) return
  const target = c.hand.find(f => isAgenda(f) && left(f) === 3)
  if (id === labor && target && c.credits >= 7) return 35
  if (id === 'audacity' && target && c.hand.length >= 3 && c.hand.filter(isAgenda).length === 1) return 26
  if (id === trick && target && x.v.servers.some(s => s.ice.some(f => counters(f) >= 2))) return 34
  const boost = (has(c.hand, labor) && c.credits >= 7) || (has(c.hand, trick) &&
    x.v.servers.some(s => s.ice.some(f => counters(f) >= 2)))
  if (id === atlas && boost) return 33
  if (id === 'hostile_takeover' && (c.points + 1 >= c.goal || c.credits < 7)) return 32
}

export function comboPlan(x: Context, a: Action, f?: Face): Plan | undefined {
  if (x.easy) return
  const { v } = x
  if (f?.id && (a.kind === 'choice' || a.kind === 'select') &&
      [atlas, 'fast_track'].includes(v.focus?.id ?? '') && !a.trigger) {
    const value = atlasTarget(x, f.id)
    if (value) return plan(value, retrieve)
  }
  if (v.corp.identity.id === titan && f?.id === atlas && a.kind === 'ability' &&
      v.active === 'corp' && v.phase === 'action' && v.corp.clicks === 3 && !x.roots.some(isAgenda))
    return plan(19, retrieve)
  if (f?.id && (v.corp.identity.id === built ||
      v.corp.identity.id === 'weyland_consortium_builder_of_nations' || v.decklist?.[couriers]))
    return builder(x, a, f)
  if (v.corp.identity.id === imaging || v.decklist?.[committee] || has(v.corp.scored, committee))
    return ci(x, a, f)
}
