import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { breakCost, iceStrength, price } from '../encounters.ts'
import { counters, has, plan, type Plan, remote, skip, spec } from '../shared.ts'

const pieces = new Set(['pawn', 'knight', 'bishop', 'rook'])
const place = 'Put the tool on the ice that would otherwise stop this run.'
const setup = 'Prefer useful tools and breakers for the ice already on the table.'
const deep = 'deep_red'

// Pawn advances on any successful run. Put it on the shortest row
// so it can promote from the heap. Rook taxes the whole server.
// For the other pieces, price both sides of the change to this ice.
function value(x: Context, p: Face, t: Face, s: Server, current: boolean) {
  if (t.rezzed && (t.id === 'magnet' || t.id === 'tithonium')) return 0
  if (p.id === 'pawn') return 7 / s.ice.length
  const { v } = x
  const interest = s.id === 'rd' ? 2 : s.id === 'hq' ?
    (has(v.runner.hand, 'account_siphon') || has(v.runner.hand, 'legwork') ? 2.5 : 1.5)
    : s.root.some(f => counters(f) || spec(f)?.type === 'agenda') ? 3
    : remote(s) && s.root.some(f => !f.rezzed) ? 1 : 0
  if (p.id === 'rook') {
    const waiting = s.ice.filter(f => !f.rezzed).length
    return waiting ? interest + 2 * waiting : 0
  }
  if (!t.id) return (p.id === 'knight' ? 2 : 0.8) + interest
  if (p.id === 'bishop' && !t.suppressed && (t.id === 'lotus_field' || t.id === 'self_adapting_code_wall')) return 0
  const base = iceStrength(v, t, s) + Number(current && p.id === 'bishop') * 2
  const before = price(x, { ...t, strength: base }, s)
  const after = p.id === 'knight' ? breakCost(x, p, { ...t, hosted: [p] }, s)
    : price(x, { ...t, strength: base - 2 }, s)
  if (p.id === 'bishop' && has(t.hosted ?? [], 'parasite') && base <= 2) return interest + 7
  if (!Number.isFinite(after) || before <= after) return 0
  const blocked = s.ice.some(f => f !== t && f.rezzed && !Number.isFinite(price(x, f, s)))
  return (interest + Math.min(7, before - after)) * (blocked ? 0.35 : 1)
}

// Forecast a paid move using the piece's movement rules. The final
// choice always comes from the real host menu. Drop Knight's old
// contribution on both sides so moving it can't look like adding one.
function moves(x: Context, p: Face) {
  const sites = x.v.servers
  const row = sites.find(s => s.ice.some(t => t.hosted?.includes(p)))
  const index = row?.ice.findIndex(t => t.hosted?.includes(p)) ?? -1
  const view = p.id === 'knight' ? { ...x, breakers: x.breakers.filter(b => b.uid !== p.uid) } : x
  const current = row ? value(view, p, row.ice[index], row, true) : 0
  let best = 0
  for (const s of sites) for (let i = 0; i < s.ice.length; i++) {
    const t = s.ice[i]
    if (p.id === 'pawn' ? row || remote(s) || i !== s.ice.length - 1 :
        t.hosted?.some(f => pieces.has(f.id!))) continue
    if (row && (p.id === 'bishop' ? remote(row) === remote(s) :
        p.id === 'rook' ? row !== s && index !== i : row === s && Math.abs(index - i) <= 1)) continue
    best = Math.max(best, value(view, p, t, s, false))
  }
  return { best, gain: best - current, row }
}

export function caissaPlan(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x, list = v.decklist
  if (!x.skirmish || x.easy || !list) return
  const count = (list.knight ?? 0) + (list.bishop ?? 0) + (list.rook ?? 0) + (list.pawn ?? 0)
  if (!count || count < 4 && !list[deep]) return
  if (a.kind === 'select' && f && !f.selected && !a.trigger && !v.funding) {
    const source = v.focus?.id
    if (!source || source !== deep && !pieces.has(source)) return
    if (source === 'pawn' && pieces.has(f.id!))
      return plan((f.id === 'pawn' ? 0 : moves(x, f).best) + Number(v.runner.discard.includes(f)), setup)
    const site = v.servers.find(s => s.ice.includes(f))
    if (!site) return
    const install = source === deep && v.events?.findLast(e => e.kind === 'install' && pieces.has(e.id!))
    const p = install && install.kind === 'install' ? x.face(install.uid) : v.focus
    if (!p || !pieces.has(p.id!)) return
    const view = p.id === 'knight' ? { ...x, breakers: x.breakers.filter(b => b.uid !== p.uid) } : x
    const gain = value(view, p, f, site, false)
    return plan(gain > 0 ? 8 + gain : -1, place)
  }
  if (!f || v.phase !== 'action' || v.run) return
  if (a.kind === 'play' && !a.replaces?.length) {
    if (f.id === deep && v.runner.hand.some(t => pieces.has(t.id!)) &&
        !v.rig.some(t => spec(t)?.subtypes.includes('console'))) return plan(9, setup)
    if (f.id === 'bishop' && moves(x, f).best >= 6) return plan(7, setup)
    if (f.id === 'pawn' && has(v.rig, deep) &&
        v.runner.discard.some(t => t.id !== 'pawn' && pieces.has(t.id!)) && moves(x, f).best >= 3)
      return plan(7, setup)
  }
  if (a.kind === 'ability' && a.singleClick && pieces.has(f.id!)) {
    const { row, gain } = moves(x, f)
    if (row && (v.runner.clicks < 2 || gain < 3)) return skip
    return gain >= 2 ? plan(Math.min(9, 4 + gain), place) : skip
  }
}
