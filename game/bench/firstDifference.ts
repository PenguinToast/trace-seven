import { dirname, resolve } from 'node:path'
import type { Memory } from '../ai.ts'
import { loadPilot, type Pilots } from './skirmish.ts'

type Hooks = typeof import('../ai/memory.ts')

// On the common prefix, maintain each pilot's own history. At the
// first disagreement, commit only the other action with the original
// pilot's memory hooks. All subsequent decisions are its own.
export async function firstDifference(pilot: Pilots['corp'], path: string | undefined, alternative: string) {
  const other = await loadPilot(alternative)
  const hooks: Hooks = path ? await import(resolve(dirname(path), 'ai/memory.ts')) : await import('../ai/memory.ts')
  return () => {
    const shadow: Memory = {}
    const evidence: { swap?: { turn: number; before: string; after: string } } = {}
    const corp: Pilots['corp'] = (view, level, memory, ...args) => {
      if (evidence.swap) return pilot(view, level, memory, ...args)
      const predicted = pilot(view, level, structuredClone(memory), ...args)
      const alternate = other(view, level, shadow, ...args)
      if (predicted.action.key === alternate.action.key) return pilot(view, level, memory, ...args)
      const { action } = alternate
      evidence.swap = { turn: view.turn, before: predicted.action.label, after: action.label }
      const x = hooks.observeDecision(view, level, memory, args[0], args[1])
      hooks.rememberAction(x, action, memory)
      return { action, score: alternate.score, reason: 'First different Corp decision' }
    }
    return { corp, evidence }
  }
}
