/** A private compact-9-pass continuation. Clone the Runner's post-root
 * recurrent state, start the Corp empty, and feed each frame to its seat
 * only. No live Match or real opponent history is an input here. */
import { endianness } from 'node:os'
import type { Context } from '../../../ai/context.ts'
import type { OpponentList } from '../../../ai/opponent.ts'
import type { Action, Side, View } from '../../../types.ts'
import { inspectLinks, POLICY_LIMIT, type RunHistory, words } from '../../rust/tensor.ts'
import { seatEvidence, trainingBranch, type World } from '../worlds.ts'

export type TurnFrame =
  | { kind: 'decision'; side: Side; row: string; count: number; turn: number; active: Side; phase: string
      main: boolean; next: boolean; ownTurn: 0 | 1 | 2; steps: number }
  | { kind: 'terminal'; winner: Side; steps: number }
  | { kind: 'invalid'; reason: string; steps: number }

export type TurnBranch = {
  readonly frame: TurnFrame
  step(index: number): TurnFrame
}

function sameList(a: OpponentList | undefined, b: OpponentList) {
  return !!a && Object.keys(a).length === Object.keys(b).length &&
    Object.entries(a).every(([id, n]) => b[id] === n)
}

function main(v: View) {
  return v.phase === 'action' && v.active === v.side && v.decision === v.side &&
    !v.window && !v.run && v[v.side].clicks > 0
}

/** Use a move and worlds() sample from this exact observed context.
 * Missing reconstructions disqualify the whole paired comparison. */
export function turnBranch(x: Context, world: World, move: Action, live: RunHistory): TurnBranch | undefined {
  const root = x.v, evidence = world.info.evidence
  if (root.side !== 'runner' || !main(root) || !root.manualWindows || live.structured ||
      !root.actions.includes(move) || root.actions.length < 2 ||
      evidence.remote !== x.agendaProbability || !sameList(evidence.registered, world.corp.cards) ||
      !sameList(x.opponent?.list, world.corp.cards) || !sameList(root.decklist, world.runner.cards) ||
      world.corp.identity !== root.corp.identity.id || world.runner.identity !== root.runner.identity.id) return
  const start = trainingBranch(x, world, true)
  if (!start || !main(start.synthetic) || !start.synthetic.manualWindows || start.synthetic.turn !== root.turn) return
  const selected = start.resolve(move)
  if (!selected) return
  const { g, synthetic } = start
  const runs = live.branch(root, synthetic)
  const lists = { runner: world.corp.cards, corp: world.runner.cards }
  // Rebind the selected action to sampled addresses without a second
  // recurrent update. Zone 22 remembers each seat's compact 8 selection.
  const initial = inspectLinks(synthetic, lists.runner, undefined, runs)
  const previous: Partial<Record<Side, number[]>> = {
    runner: initial.base.actions[synthetic.actions.indexOf(selected)],
  }
  let steps = 1, sawNext = false, lastOwn = 0
  let menu: Action[] = [], choices: number[][] = []
  g.apply('runner', selected.key)

  function read(): TurnFrame {
    while (!g.winner) {
      if (steps >= POLICY_LIMIT) return { kind: 'invalid', reason: 'step-limit', steps }
      const side = g.actingSeat, v = seatEvidence(g, g.project(side))
      if (!v.manualWindows || v.decision !== side || !v.actions.length)
        return { kind: 'invalid', reason: 'manual-menu', steps }
      if (v.actions.length === 1 && v.actions[0].kind === 'continue') {
        g.apply(side, v.actions[0].key)
        steps++
        continue
      }
      const linked = inspectLinks(v, lists[side], previous[side], runs)
      menu = v.actions
      choices = linked.base.actions
      const packed = words(linked.row)
      const bytes = Buffer.from(packed.buffer, packed.byteOffset, packed.byteLength)
      const row = (endianness() === 'BE' ? bytes.swap16() : bytes).toString('base64')
      // A passive reaction can be the next choice, never a turn start.
      // The round number advances at Corp start. Keep the actual offset
      // so a skipped Runner turn cannot relabel a later one.
      const next = side === 'runner' && !sawNext && menu.length > 1
      if (next) sawNext = true
      const offset = v.turn - root.turn, action = main(v)
      const ownTurn = side === 'runner' && action && offset > lastOwn &&
        (offset === 1 || offset === 2) ? offset : 0
      if (ownTurn) lastOwn = ownTurn
      return { kind: 'decision', side, row, count: menu.length, turn: v.turn, active: v.active, phase: v.phase,
        main: action, next, ownTurn, steps }
    }
    return { kind: 'terminal', winner: g.winner, steps }
  }

  let frame = read()
  return {
    get frame() { return frame },
    step(index) {
      if (frame.kind !== 'decision' || !Number.isSafeInteger(index) || !menu[index])
        throw Error('Invalid synthetic decision index')
      previous[frame.side] = choices[index]
      g.apply(frame.side, menu[index].key)
      steps++
      return frame = read()
    },
  }
}
