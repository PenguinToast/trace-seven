import { choose, type Difficulty, type Memory } from '../../ai.ts'
import type { Match } from '../../engine.ts'
import type { Decision } from '../../engine/api.ts'
import type { Stop } from '../../engine/timing.ts'
import { next, play } from '../rulings/rigCases.ts'

// Let the Corp see exactly the menu and board its seat would receive.
export function decision(m: Match, d: Decision, level: Difficulty | number = 'hard', memory: Memory = {}) {
  if (d.side !== 'corp') return next(d)
  const previous = m['current']
  m['current'] = d
  const view = m.project('corp')
  m['current'] = previous
  const key = choose(view, level, memory)
  return view.actions.findIndex(a => a.key === key)
}

export function window(m: Match, stop: Stop) {
  const memory: Memory = {}
  play(m.window(stop), d => decision(m, d, 'hard', memory))
}
