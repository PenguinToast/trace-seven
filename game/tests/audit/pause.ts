import type { Match } from '../../engine.ts'
import type { Position } from '../../engine/effects.ts'
import { validateInterruption } from '../../engine/restore/obligations.ts'

type Context = { g?: Match }
function gameOf(value: Context & { state?: Context; reactions?: Context; breach?: Context; trigger?: Context }) {
  return value.g ?? value.state?.g ?? value.reactions?.g ?? value.breach?.g ?? value.trigger?.g
}

// Native iterators can run a real encounter or turn without Match.apply.
// Check the actual owners at the pause, before the answer unwinds them.
export function checkPause(position: Position) {
  const { active, selection } = position
  if (!active.length) return
  const game = gameOf(selection) ?? active.find(a => a.control)?.control?.g ?? gameOf(active[0].state)
  if (!game) throw Error('Missing match at interruption')
  // The isolated AI action-phase driver deliberately cannot be saved.
  // Its children still have the same obligations as a real turn.
  const outer = active[0].owner
  if ('mechanic' in outer && outer.mechanic === 'phase-analysis')
    position = { ...position, active: active.slice(1) }
  validateInterruption(game, position)
}
