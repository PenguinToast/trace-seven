/** Compare two real moves in the same sampled positions. No rollout policy. */
import type { Context } from '../../ai/context.ts'
import { observeDecision, rememberAction, type Memory } from '../../ai/memory.ts'
import type { OpponentList } from '../../ai/opponent.ts'
import { branch } from '../../ai/simulation/position.ts'
import type { Action, Side, View } from '../../types.ts'
import type { World } from './worlds.ts'

// Terminal payoffs are already signed for the root seat. Non-terminal
// observations belong to the player facing the next decision.
export type Leaf = 1 | -1 | { row: string; same: boolean; forced?: string[] }
type Features = (v: View, list: OpponentList, m: Memory, previous?: number[]) => {
  actions: number[][]; pack: () => string
}

function advance(x: Context, world: World, move: Action, features: Features): Leaf | undefined {
  if (!world.info.evidence.registered) return
  const start = branch(x, world)
  if (!start) return
  const { g, mem, synthetic } = start
  const selected = start.resolve(move)
  if (!selected) return
  const me = x.v.side
  const lists = { corp: world.runner.cards, runner: world.corp.cards }
  const other: Memory = {}
  const previous: Partial<Record<Side, number[]>> = {}
  const history: Record<Side, string[]> = { corp: [], runner: [] }
  // Engine keys and addresses belong to one position. Use the matched
  // synthetic move for both the engine and this seat's action history.
  const root = observeDecision(synthetic, 'hard', mem, lists[me])
  previous[me] = features(synthetic, lists[me], mem).actions[synthetic.actions.indexOf(selected)]
  rememberAction(root, selected, mem)
  g.apply(me, selected.key)
  for (let forced = 0; ; forced++) {
    if (g.winner) return g.winner === me ? 1 : -1
    const side = g.actingSeat, view = g.project(side)
    const memory = side === me ? mem : other
    const context = observeDecision(view, 'hard', memory, lists[side])
    const row = features(view, lists[side], memory, previous[side])
    // A quoted break can expand one engine key into several legal plans.
    if (row.actions.length > 1) {
      // Only this seat's simulated observations can update its critic.
      // The root was already consumed by live inference.
      const path = history[side]
      return { row: row.pack(), same: side === me, ...(path.length ? { forced: path } : {}) }
    }
    if (forced >= 128 || view.actions.length !== 1 || row.actions.length !== 1) return
    const action = view.actions[0]
    history[side].push(row.pack())
    previous[side] = row.actions[0]
    rememberAction(context, action, memory)
    g.apply(side, action.key)
  }
}

export function leaves(x: Context, samples: World[], moves: [Action, Action], features: Features) {
  const pairs: [Leaf, Leaf][] = []
  for (const world of samples) {
    const a = advance(x, world, moves[0], features)
    const b = advance(x, world, moves[1], features)
    if (a !== undefined && b !== undefined) pairs.push([a, b])
  }
  return { pairs, rejected: samples.length - pairs.length }
}
