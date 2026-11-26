import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { price } from '../encounters.ts'
import { counters, isAgenda, spec } from '../shared.ts'

// The current legal quote includes modifiers such as Tread Lightly.
export function rezPrice(a: Action, f?: Face) {
  return Number(a.label.match(/· (\d+) cr/)?.[1] ?? spec(f).cost ?? 0)
}

export const trap = (p: Face) => /when the Runner accesses|when the Runner steals/i.test(spec(p).text)

// Judge the *passage*, not the printed rez cost. In particular, a tax
// that can be taken as damage is not a wall against a full grip.
export function iceThreat(x: Context, f: Face, s: Server, cost = price(x, f, s)) {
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
      const { text, subtypes } = spec(f)
      if (subtypes.includes('bioroid')) return Math.min(threat, 3.5)
      if (/end the run unless/i.test(text)) return Math.min(threat, 3.3)
      if (/end the run/i.test(text)) return threat
      const stakes =
        /tag/i.test(text) && x.m.corpStyle?.punish
          ? 4.3
          : /damage/i.test(text)
            ? 3.1
            : /trash .*program/i.test(text)
              ? 2.7
              : 0.9
      return Math.min(threat, stakes)
    }
  }
}
// Pay for the defenses in the order the Runner encounters them. A
// rezzed layer costs nothing. A facedown upgrade still needs a budget.
export function serverDefense(x: Context, s: Server, budget: number) {
  let tax = 0,
    paid = 0,
    stop = false
  for (let i = s.ice.length - 1; i >= 0; i--) {
    const ice = s.ice[i]
    const fee = ice.rezzed ? 0 : (spec(ice).cost ?? 0)
    if (budget - paid < fee) continue
    const cost = price(x, ice, s)
    const value = iceThreat(x, ice, s, cost)
    if (!value) continue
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
