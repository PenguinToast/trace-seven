/** Replay decisions without asking either pilot to choose a new trajectory.
 * Emit just the seat projections, never the engine state or future outcomes. */
import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { Match } from '../../engine.ts'
import type { Deck } from '../../catalog.ts'
import type { Side } from '../../types.ts'
import type { Memory } from '../../ai.ts'
import { observeDecision, rememberAction } from '../../ai/memory.ts'
import { RunHistory, observation, POLICY_LIMIT, words } from '../rust/tensor.ts'
import { encode } from './encode2.ts'

const [workload, choices, amount, ...flags] = process.argv.slice(2)
const allowed = ['--forced-passes', '--live-ice', '--subroutines', '--captions', '--run-history', '--corp-text', '--access-links']
if (new Set(flags).size !== flags.length || flags.some(f => !allowed.includes(f)))
  throw Error('Invalid replay profile')
const forcedPasses = flags.includes('--forced-passes'), corpText = flags.includes('--corp-text')
const accessLinks = flags.includes('--access-links')
if (corpText && accessLinks) throw Error('Access links and Corp text are separate profiles')
const runHistory = corpText || accessLinks || flags.includes('--run-history')
const captions = runHistory || flags.includes('--captions')
const subroutines = captions || flags.includes('--subroutines')
const liveIce = subroutines || flags.includes('--live-ice')
const spec: { seed: string; games: number; pairs: [Deck, Deck][]; forced_passes?: boolean } =
  JSON.parse(readFileSync(workload, 'utf8'))
const trace: number[][] = JSON.parse(readFileSync(choices, 'utf8'))
const n = Number(amount)
if (!Number.isSafeInteger(n) || n < 1 || n > spec.games || trace.length !== spec.games ||
    (spec.forced_passes !== undefined && typeof spec.forced_passes !== 'boolean'))
  throw Error('Invalid paired replay size')
const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
for (let i = 0; i < n; i++) {
  const [c, r] = spec.pairs[i % spec.pairs.length]
  const game = new Match(spec.seed + '/' + i, c, r, undefined, undefined, false,
    c.format === r.format ? c.format : undefined, timing, 'headless')
  const memory: Record<Side, Memory> = { corp: {}, runner: {} }
  const history = runHistory ? new RunHistory() : undefined
  const rich: Partial<Record<Side, number[]>> = {}, small: typeof rich = {}
  let picked = 0, steps = 0
  while (!game.winner) {
    if (++steps > POLICY_LIMIT) throw Error('Incomplete paired replay')
    const side = game.actingSeat, v = game.project(side)
    const list = side === 'corp' ? r.cards : c.cards
    const x = observeDecision(v, 'hard', memory[side], list)
    const full = encode(v, list, memory[side], rich[side])
    const solePass = v.actions.length === 1 && v.actions[0].kind === 'continue'
    // Keep paired frames aligned even for skipped menus. They must not
    // update the student's run counts, root ages or previous action.
    const bypass = forcedPasses && solePass
    const reduced = observation(v, list, small[side], liveIce, subroutines, captions, bypass ? undefined : history,
      !bypass && corpText, !bypass && accessLinks)
    const skip = spec.forced_passes && solePass
    const j = skip ? 0 : trace[i][picked++]
    if (!Number.isInteger(j) || !v.actions[j]) throw Error('Invalid replay index')
    const a = words(full), b = words(reduced)
    const frame = Buffer.concat([Buffer.from(Uint32Array.of(i, a.length, b.length).buffer),
      Buffer.from(a.buffer), Buffer.from(b.buffer)])
    if (!process.stdout.write(frame)) await once(process.stdout, 'drain')
    // The archive and student have independent bypass settings. The full
    // policy always sees every step, even if the student skips a pass.
    rich[side] = full.actions[j]
    if (!bypass) small[side] = reduced.actions[j]
    rememberAction(x, v.actions[j], memory[side])
    game.apply(side, v.actions[j].key)
  }
  if (picked !== trace[i].length) throw Error('Trailing replay choices')
}
