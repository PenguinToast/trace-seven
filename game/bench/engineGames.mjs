// A deal and a fixed command sequence, shared by engine and recording
// timings. Capture once so the Hard chooser stays outside timed work.
import { Match } from '../engine.ts'
import { decks } from '../catalog.ts'
import { choose } from '../ai.ts'

export function* engineGames(lanes, extra) {
  const pairs = [
    ['starter-corp', 'starter-runner'], ['mirror', 'docklands'],
    ['boosted-corp', 'boosted-runner'], ['built', 'conduit'],
  ].map(([c, r]) => [decks[c], decks[r]])
  if (extra) {
    const [corps, runners] = extra
    for (let i = 0; i < 12; i++)
      pairs.push([corps[(i * 99 + 43) % corps.length], runners[(i * 83 + 9) % runners.length], 'unlimited'])
  }
  for (const lane of lanes) for (const [i, [corp, runner, format]] of pairs.entries()) {
    const timing = lane === 'headless' ? { corp: { manualWindows: true }, runner: { manualWindows: true } } : undefined
    const args = ['perf/' + i, corp, runner, undefined, undefined, lane === 'full', format, timing, lane]
    const g = new Match(...args), trace = [], memory = { corp: {}, runner: {} }
    while (!g.winner && trace.length < 500) {
      const seat = g.actingSeat, v = g.project(seat)
      const key = v.actions.length === 1 ? v.actions[0].key : choose(v, 'hard', memory[seat], undefined, true, 0.35)
      trace.push(key)
      g.apply(seat, key)
    }
    yield { args, trace, winner: g.winner }
  }
}
