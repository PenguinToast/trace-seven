import { cards } from '../catalog.ts'
import model from '../data/belief.json' with { type: 'json' }
import type { Server, View } from '../types.ts'

export type Observed = Record<string, number>

export function observe(v: View, prior: Observed = {}): Observed {
  // Opaque handles are useful for matching observations, never as features.
  const seen: Observed = {}
  for (const s of v.servers) for (const p of s.root) seen[p.uid] = prior[p.uid] ?? v.turn
  return seen
}

export function features(v: View, s: Server, seen: Observed = {}) {
  if (v.side !== 'runner') throw Error('Agenda belief requires the Runner perspective')
  const unknown = s.root.filter((t) => !t.id)
  if (!unknown.length) throw Error('Expected at least one unknown root card')
  const remotes = v.servers.slice(3)
  const roots = remotes.flatMap((t) => t.root)
  const observed = [...v.corp.discard, ...roots].flatMap((t) => (t.id ? [cards[t.id]] : []))
  const age = (id: string) => Math.max(0, v.turn - (seen[id] ?? v.turn))
  const recent = Math.min(...unknown.map((f) => age(f.uid)))
  const scale = (x: number, d: number) => Math.min(1, x / d)
  // No seed, hidden identities, decklist, server index, exact card titles,
  // prompts or opponent history. Keep the feature order versioned with weights.
  return [
    scale(s.ice.length, 3),
    scale(s.ice.filter((c) => c.rezzed).length, 2),
    scale(unknown.length - 1, 2),
    scale(s.root.length - unknown.length, 2),
    scale(Math.max(...unknown.map((c) => c.counters?.advancement ?? 0)), 3),
    scale(recent, 4),
    +(recent === 0),
    scale(roots.filter((f) => !f.id && age(f.uid) === 0).length, 3),
    scale(remotes.filter((t) => !t.ice.length && t.root.some((f) => !f.id)).length, 5),
    scale(roots.length, 8),
    scale(observed.filter((c) => c.type === 'asset').length, 5),
    scale(observed.filter((c) => c.subtypes.includes('ambush')).length, 2),
    scale(v.corp.credits, 12),
    scale(v.corp.hand.length, 6),
    scale(v.corp.points, v.corp.goal),
    scale(v.runner.points, v.runner.goal),
    scale(v.turn, 12),
    scale(Math.max(...remotes.map((t) => t.ice.length), 0) - s.ice.length, 3),
  ]
}

// Small MLP fit using supervised targets from local simulations. Training
// does not ship with the game. Only a few hundred scalar weights are needed.
export function probability(x: number[]) {
  let logit = model.bias
  for (let i = 0; i < model.hidden.length; i++) {
    const w = model.hidden[i]
    let z = w[x.length]
    for (let j = 0; j < x.length; j++) z += w[j] * x[j]
    logit += model.out[i] * Math.max(0, z)
  }
  return 1 / (1 + Math.exp(-logit))
}
