import { decide, type Memory } from '../../ai.ts'
import type { Match } from '../../engine.ts'
import type { Decision } from '../../engine/api.ts'
import type { Side } from '../../types.ts'
import { next, type Answer } from '../rulings/rigCases.ts'

// Standalone rule generators yield menus outside Match.apply. Project the
// deciding seat's view without leaving the fixture on that menu.
export function decisionView(g: Match, d: Decision) {
  const previous = g['current']
  g['current'] = d
  try {
    return g.project(d.side)
  } finally {
    g['current'] = previous
  }
}

export function hardPilot(g: Match, side: Side, opponent?: Record<string, number>, memory: Memory = {}): Answer {
  return d => {
    if (d.side !== side) return next(d)
    const v = decisionView(g, d)
    return v.actions.indexOf(decide(v, 'hard', memory, opponent).action)
  }
}
