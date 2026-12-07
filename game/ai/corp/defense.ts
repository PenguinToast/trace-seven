import { breakPool, spend } from '../breakDiscounts.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { iceEffects, planBreak } from '../encounters.ts'
import { counters, isAgenda, spec } from '../shared.ts'

// The current legal quote includes modifiers such as Tread Lightly.
export function rezPrice(a: Action, f?: Face) {
  return a.creditCost ?? spec(f).cost ?? 0
}

export const trap = (p: Face) => !!spec(p)?.subtypes.includes('ambush')

// Judge the *passage*, not the printed rez cost. In particular, a tax
// that can be taken as damage is not a wall against a full grip.
export function iceThreat(x: Context, f: Face, s: Server, cost = planBreak(x, f, s).cost) {
  const r = x.v.runner
  const threat = Math.min(9, cost)
  switch (f.id) {
    case 'tithe':
      return 0.6
    case 'diviner':
      return Math.min(threat, 1.9)
    case 'karuna':
      return Math.min(threat, r.hand.length >= 4 ? 3 : 5)
    case 'bran_1_0':
      return Math.min(threat, 4.5)
    case 'funhouse':
      return Math.min(threat + 1.3, 2.3)
    case 'whitespace':
      return r.credits >= 7 ? Math.min(threat, 2.6) : threat
    case 'n_pot': {
      // Even without a decoder the Runner can pay 3 per live subroutine.
      const level = Math.max(x.v.corp.points, r.points)
      return Math.min(threat, level >= 4 ? 9 : level >= 2 ? 6 : 3)
    }
    case 'ping':
      return threat + (!f.rezzed ? 0.6 : 0)
    case 'sandstone':
      return Math.max(1, threat - 0.75)
    case 'afshar':
      return s.id === 'hq' ? Math.max(3, threat) : threat
    case 'envelopment':
      return f.rezzed && !counters(f, 'power') ? 0 : threat
    default: {
      const effects = iceEffects(f, s)
      if (spec(f).subtypes.includes('bioroid')) return Math.min(threat, 3.5)
      if (effects.some(fx => fx?.end && fx.end !== 'unless')) return threat
      if (effects.some(fx => fx?.end === 'unless')) return Math.min(threat, 3.3)
      if (x.m.corpStyle?.punish && effects.some(fx => fx?.tag)) return Math.min(threat, 4.3)
      if (effects.some(fx => fx?.damage || fx?.damagePerTag)) return Math.min(threat, 3.1)
      if (effects.some(fx => fx?.trash)) return Math.min(threat, 2.7)
      return Math.min(threat, 0.9)
    }
  }
}
// Pay for the defenses in the order the Runner encounters them. A
// rezzed layer costs nothing. A facedown upgrade still needs a budget.
export function serverDefense(x: Context, s: Server, budget: number) {
  const pool = breakPool(x)
  let tax = 0,
    paid = 0,
    stop = false
  for (let i = s.ice.length - 1; i >= 0; i--) {
    const ice = s.ice[i]
    const fee = ice.rezzed ? 0 : (spec(ice).cost ?? 0)
    if (budget - paid < fee) continue
    const { cost, used } = planBreak(x, ice, s, '', pool, { rezBudget: budget - paid - fee })
    const value = iceThreat(x, ice, s, cost)
    spend(pool, used)
    // Even a free passage can consume a tool needed farther in.
    if (!value && !Object.keys(used).length) continue
    paid += fee
    tax += value
    if (ice.id !== 'n_pot' && value >= 7 && !Number.isFinite(cost)) stop = true
  }
  const gate = s.root.find((f) => f.id === 'manegarm_skunkworks')
  if (gate && (gate.rezzed || budget - paid >= 2)) {
    if (!gate.rezzed) paid += 2
    tax += 3
  }
  for (const t of s.root) {
    const fee = t.rezzed ? 0 : (spec(t).cost ?? 0)
    if (budget - paid < fee) continue
    if (t.id === 'anoetic_void') {
      // Every stop buys another trip through the ice and costs the Runner
      // a click. They can still get through once credits or HQ run out.
      const cards = x.v.corp.hand.filter((card) => !isAgenda(card)).length
      const uses = Math.floor(Math.min(cards, budget - paid - fee) / 2)
      if (uses) {
        tax += (tax + 3) * uses
        paid += fee + 2 * uses
      }
    }
    if (t.id === 'reduced_service') {
      const toll = t.rezzed ? counters(t, 'power') : Math.min(4, budget - paid)
      tax += 2 * toll
      if (!t.rezzed) paid += toll
    }
    if (t.id === 'border_control' || t.id === 'daniela_jorge_inacio') {
      paid += fee
      tax += 2
    }
  }
  return { tax, paid, stop }
}
export const protection = (x: Context, s: Server, budget: number) => serverDefense(x, s, budget).tax
