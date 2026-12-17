import { cards } from '../catalog.ts'
import model from '../data/belief.json' with { type: 'json' }
import openModel from '../data/openBelief.json' with { type: 'json' }
import { advanceable } from '../registry.ts'
import type { Server, View } from '../types.ts'
import type { Opponent } from './opponent.ts'
import { remote } from './shared.ts'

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

// A facedown root competes with the Corp's remaining assets and upgrades.
// Only use the registered counts less cards accounted for by the Runner.
function remainingRoots(opponent: Opponent, flood?: { advances: number; points: number }) {
  if (!opponent?.list) throw Error('Expected a registered opponent list')
  let agendas = 0, assets = 0, upgrades = 0, traps = 0, advanceableAlternatives = 0, winningFlood = 0
  for (const id in opponent.list) {
    const card = cards[id], n = opponent.possible(id)
    if (card.type === 'agenda') {
      agendas += n
      if (flood && (card.advancement ?? Infinity) <= flood.advances && (card.points ?? 0) >= flood.points)
        winningFlood += n
    }
    if (card.type === 'asset') assets += n
    if (card.type === 'upgrade') upgrades += n
    if ((card.type === 'asset' || card.type === 'upgrade') && advanceable.has(id)) advanceableAlternatives += n
    if (card.subtypes.includes('ambush')) traps += n
  }
  return { agendas, assets, upgrades, traps, advanceableAlternatives, winningFlood }
}

function listedFeatures(v: View, s: Server, seen: Observed | undefined, counts: ReturnType<typeof remainingRoots>) {
  const { agendas, assets, upgrades, traps } = counts
  const roots = Math.max(1, agendas + assets + upgrades)
  return [
    ...features(v, s, seen),
    agendas / roots, assets / roots, upgrades / roots, traps / roots,
    Math.min(1, agendas / 12), Math.min(1, v.runner.credits / 12),
  ]
}

export function openFeatures(v: View, s: Server, seen: Observed | undefined, opponent: Opponent) {
  return listedFeatures(v, s, seen, remainingRoots(opponent))
}

export function assessRemote(v: View, s: Server, seen: Observed | undefined, opponent: Opponent) {
  const lone = remote(s) && s.root.length === 1 && !s.root[0].id
  const advanced = lone && !!s.root[0].counters?.advancement
  // Flood the Market is a double. Allow a second advancement only with
  // a possible click discount, extra click or two-counter operation.
  const defended = lone && !advanced && s.ice.length && opponent?.possible('flood_the_market')
    ? v.servers.filter(t => remote(t) && t.ice.length && t.root.length).length : 0
  const boost = defended >= 2 && (opponent?.possible('nanomanagement') || opponent?.possible('seamless_launch') ||
    v.servers.some(t => t.id !== s.id && remote(t) && t.root.some(f =>
      f.id ? f.id === 'synchrocyclotron' && !f.suppressed : opponent?.possible('synchrocyclotron'))))
  const counts = remainingRoots(opponent, defended >= 2
    ? { advances: defended + (boost ? 2 : 1), points: v.corp.goal - v.corp.points } : undefined)
  const modeled = probability(listedFeatures(v, s, seen, counts))
  const { agendas, assets, upgrades, advanceableAlternatives, winningFlood } = counts
  let estimate = modeled
  // Only an agenda, asset or upgrade can occupy a remote root. Counters
  // alone prove nothing: Mitosis can place them even on an ordinary asset.
  if (remote(s) && agendas && !assets && !upgrades &&
      s.root.filter(f => !f.id).length === 1 && s.root.every(f => !f.id || cards[f.id].type === 'upgrade'))
    estimate = 1
  // Charlotte and other advanceable roots compete with agendas. Leave
  // room to take a payable central steal before spending on this check.
  else if (advanced && advanceableAlternatives)
    estimate = Math.min(modeled, agendas / (agendas + advanceableAlternatives))
  // Avoid chasing every asset in a wide board. Count only the agendas
  // that could end the game from zero counters next turn.
  else if (winningFlood)
    estimate = Math.max(modeled, winningFlood / (agendas + assets + upgrades))
  return { modeled, estimate, ...counts }
}

export function openProbability(v: View, s: Server, seen: Observed | undefined, opponent: Opponent) {
  return assessRemote(v, s, seen, opponent).estimate
}

// Small MLP fit using supervised targets from local simulations. Training
// does not ship with the game. Only a few hundred scalar weights are needed.
export function probability(x: number[]) {
  const weights = x.length === model.hidden[0].length - 1 ? model : openModel
  if (x.length + 1 !== weights.hidden[0].length) throw Error('Unexpected remote model inputs')
  let logit = weights.bias
  for (let i = 0; i < weights.hidden.length; i++) {
    const w = weights.hidden[i]
    let z = w[x.length]
    for (let j = 0; j < x.length; j++) z += w[j] * x[j]
    logit += weights.out[i] * Math.max(0, z)
  }
  return 1 / (1 + Math.exp(-logit))
}
