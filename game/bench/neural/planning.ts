/** A bounded, open-list hybrid for evaluation only. The live Match never enters search. */
import { choose, type Context, type Memory } from '../../ai.ts'
import { observeDecision, rememberAction } from '../../ai/memory.ts'
import { avoidOptionalLoop } from '../../ai/optionalVisits.ts'
import type { OpponentList } from '../../ai/opponent.ts'
import { rank } from '../../ai/policy.ts'
import type { Pick } from '../../ai/shared.ts'
import { candidates } from '../../ai/simulation/candidates.ts'
import { cards } from '../../catalog.ts'
import { policyRoll } from '../../policyRoll.ts'
import type { Action, Face, Player, View } from '../../types.ts'
import { seatEvidence, trainingBranch, worlds, type World } from './worlds.ts'
import type { StackMemory } from './stackMemory.ts'

type Leaf = string | number
export type Search = { moves: number[]; outcomes: Leaf[][] }
export const counters = () => ({ windows: 0, searched: 0, changed: 0, branches: 0, incomplete: 0, proposed: 0,
  delayed: 0, attacked: 0, switched: 0 })
type Stats = ReturnType<typeof counters>
type Features = (v: View, list: OpponentList, m: Memory, previous?: number[]) => {
  actions: number[][]; pack: () => string
}

// The scripted opponent distinguishes some optional decisions by
// displayed text. Give the hybrid's own loop check just the seat-visible
// game state. Preserve physical accounts, costs and progress through a
// sequence of picks, but never infer an identity from the question.
function progress(f: Face): Face {
  const { uid, id, seenId, otherZone, rezzed, facedown, installedThisTurn, scoreEffect,
    counters, hostedState, suppressesHost, suppressed, strength, iceTypes, advancement, selected, face } = f
  const status = ({ used }: { used: boolean }) => ({ used, label: '' })
  return { uid, id, seenId, otherZone, rezzed, facedown, installedThisTurn, scoreEffect,
    counters, hostedState, suppressesHost, suppressed, strength, iceTypes, advancement, selected, face,
    turnLimits: f.turnLimits?.map(status), runLimits: f.runLimits?.map(status),
    hosted: f.hosted?.map(progress),
    subs: f.subs?.map(({ broken, fired, granted, subEffect }) => ({ broken, fired, granted, subEffect, label: '' })) }
}

function balances(p: Player): Player {
  return { ...p, identity: progress(p.identity), hand: p.hand.map(progress), discard: p.discard.map(progress),
    scored: p.scored.map(progress), other: p.other.map(progress) }
}

export function plannedPick(x: Context, proposed: Pick, memory: Memory) {
  const { v } = x, a = proposed.action
  if (!['ability', 'dynamic-ability', 'runner-ability', 'choice', 'select'].includes(a.kind)) return proposed
  // Two unanchored Yes/No offers can be unrelated. With no typed source,
  // let the proposal stand and rely on the rollout bound.
  if (!(a.card || a.id || v.focus || v.accessing || v.reaction?.source)) return proposed
  const view: View = { ...v, prompt: undefined, promptMessage: undefined,
    corp: balances(v.corp), runner: balances(v.runner), rig: v.rig.map(progress),
    focus: v.focus && progress(v.focus),
    servers: v.servers.map(({ id, marked, root, ice }) =>
      ({ id, marked, label: '', root: root.map(progress), ice: ice.map(progress) })),
    choices: v.choices?.map(({ source, id, card, leavesAtRunEnd, server }) =>
      ({ source, id, card, leavesAtRunEnd, server, effect: '' })),
    pickSteps: v.pickSteps?.map(({ id }) => ({ id, zone: '', task: '' })),
    effectChoices: v.effectChoices && { step: v.effectChoices.step, limit: v.effectChoices.limit,
      rows: v.effectChoices.rows.map(({ mode, taken }) => ({ mode, taken, label: '' })) } }
  return avoidOptionalLoop({ ...x, v: view }, proposed, memory)
}

// Continue on the synthetic boards until the next own turn. Opponents vary
// across worlds, never across alternatives within the same world. Future
// moves get only that acting seat's view and the opposite starting counts.
function trial(x: Context, world: World, move: Action, opponent: 'medium' | 'hard', features: Features): Leaf | undefined {
  const start = trainingBranch(x, world)
  if (!start) return
  const { g, mem, synthetic } = start
  const selected = start.resolve(move)
  const me = x.v.side, lists = { corp: world.runner.cards, runner: world.corp.cards }
  if (!selected || synthetic.phase !== 'action' || synthetic.decision !== me) return
  const root = observeDecision(synthetic, 'hard', mem, lists[me])
  let previous = features(synthetic, lists[me], mem).actions[synthetic.actions.indexOf(selected)]
  rememberAction(root, selected, mem)
  g.apply(me, selected.key)
  const other: Memory = {}
  for (let i = 0; i < 220; i++) {
    if (g.winner) return g.winner === me ? 1 : -1
    const side = g.actingSeat, projected = g.project(side)
    if (side !== me) {
      g.apply(side, choose(projected, opponent, other, lists[side], true, policyRoll(world.seed, projected, g.decisionNumber)))
      continue
    }
    const v = seatEvidence(g, projected)
    const position = observeDecision(v, 'hard', mem, lists[side])
    const row = features(v, lists[side], mem, previous)
    if (g.turn > x.v.turn && g.active === me && v.phase === 'action' && !v.run) return row.pack()
    const preferred = rank(position, undefined, policyRoll(world.seed, v, g.decisionNumber))
    if (!preferred) return
    const { action } = plannedPick(position, preferred, mem)
    previous = row.actions[v.actions.findIndex(a => a.key === action.key)]
    rememberAction(position, action, mem)
    g.apply(side, action.key)
  }
}

export function attack(a: Action) {
  return a.kind === 'run' || !!a.runTargets?.length || !!a.fixedServer ||
    (a.kind === 'play' && !!a.id && cards[a.id]?.subtypes.includes('run'))
}

// Reserve one rollout for the first intended run or the last click. This
// leaves earlier install, draw and income decisions with the base pilot.
export function waitForRun(v: View, preferred: Action) {
  return v.side === 'runner' && v.runner.clicks > 1 && !attack(preferred)
}

export function plan(x: Context, memory: Memory, list: OpponentList, proposal: Action, roll: number | undefined,
  count: number, routes: boolean, tried: Set<number>, stats: Stats, stack: StackMemory, features: Features) {
  const v = x.v
  const available = !tried.has(v.turn) && v.phase === 'action' &&
    v.side === v.active && !v.run && v[v.side].clicks > 0
  const scores = available ? new Map<string, number>() : undefined
  const ranked = rank(x, scores, roll)
  if (!ranked) throw Error('No tactical candidate')
  const preferred = plannedPick(x, ranked, memory).action
  const fallback = { preferred, search: undefined }
  if (!scores || preferred.kind === 'score' || preferred.kind === 'end-turn') return fallback
  if (routes && waitForRun(v, preferred)) {
    stats.delayed++
    return fallback
  }
  const options = candidates(x, preferred, scores, v.actions.length)
  if (options.length < 2) return fallback
  const alternative = options.slice(1).find(a => a.key === proposal.key) ?? options[1]
  tried.add(v.turn)
  stats.windows++
  if (attack(preferred)) stats.attacked++
  if (alternative.key === proposal.key) stats.proposed++
  const moves = [preferred, alternative]
  const outcomes: Leaf[][] = []
  const samples = worlds(x, list, count, 0, stack)
  for (const [j, world] of samples.entries()) {
    const values = moves.map(move => trial(x, world, move, j % 2 ? 'medium' : 'hard', features))
    stats.branches += values.length
    if (values.every(value => value !== undefined)) outcomes.push(values)
  }
  stats.incomplete += count - outcomes.length
  if (outcomes.length < Math.ceil(count * .75)) return fallback
  stats.searched++
  return { preferred, search: { moves: moves.map(a => v.actions.indexOf(a)), outcomes } }
}
