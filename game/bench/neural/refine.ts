/** Compare two real moves in the same sampled positions. No rollout policy. */
import type { Context } from '../../ai/context.ts'
import { observeDecision, rememberAction, type Memory } from '../../ai/memory.ts'
import type { OpponentList } from '../../ai/opponent.ts'
import type { Action, Side, View } from '../../types.ts'
import { inspectLinks, type RunHistory, words } from '../rust/tensor.ts'
import { seatEvidence, trainingBranch, type World } from './worlds.ts'

// Terminal payoffs are already signed for the root seat. Non-terminal
// observations belong to the player facing the next decision.
export type Leaf = 1 | -1 | { row: string; same: boolean; forced?: string[] }
type Features = (v: View, list: OpponentList, m: Memory, previous?: number[]) => {
  actions: number[][]; pack: () => string
}

function advance(x: Context, world: World, move: Action, features: Features, live?: RunHistory): Leaf | undefined {
  if (!world.info.evidence.registered) return
  const start = trainingBranch(x, world, !!live)
  if (!start) return
  const { g, mem, synthetic } = start
  const selected = start.resolve(move)
  if (!selected) return
  const me = x.v.side
  if (live) {
    if (!synthetic.manualWindows || x.v.turn !== synthetic.turn) return
    const runs = live.branch(x.v, synthetic)
    features = (view, opp, _memory, last) => {
      const { row, base } = inspectLinks(view, opp, last, runs)
      // The live compact 9 critic consumes linked actions but remembers
      // the original compact 8 addresses in its previous-action row.
      return { actions: base.actions, pack: () => Buffer.from(words(row).buffer).toString('base64') }
    }
  }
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
    const side = g.actingSeat, view = seatEvidence(g, g.project(side))
    if (live && view.actions.length === 1 && view.actions[0].kind === 'continue') {
      if (forced >= 128) return
      g.apply(side, view.actions[0].key)
      continue
    }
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

export function leaves(x: Context, samples: World[], moves: [Action, Action], features: Features, live?: RunHistory) {
  const pairs: [Leaf, Leaf][] = []
  for (const world of samples) {
    const a = advance(x, world, moves[0], features, live)
    const b = advance(x, world, moves[1], features, live)
    if (a !== undefined && b !== undefined) pairs.push([a, b])
  }
  return { pairs, rejected: samples.length - pairs.length }
}
