import type { Face, View } from '../types.ts'
import { runnerStyle } from './decks.ts'
import { activeBreakers } from './encounters.ts'
import type { Memory, Difficulty } from './memory.ts'

// Rebuild from a single seat view for every decision. Estimates are only
// valid for this board, never part of persisted bot memory.
export function context(v: View, difficulty: Difficulty, m: Readonly<Memory>) {
  const faces = new Map<string, Face>()
  function register(c: Face) {
    faces.set(c.uid, c)
    c.hosted?.forEach(register)
  }
  for (const p of [v.runner, v.corp]) {
    ;[p.identity, ...p.hand, ...p.scored, ...p.discard, ...p.other].forEach(register)
  }
  v.rig.forEach(register)
  v.servers.forEach((s) => [...s.root, ...s.ice].forEach(register))
  if (v.focus && !faces.has(v.focus.uid)) register(v.focus)
  return {
    v,
    m,
    easy: difficulty === 'easy',
    hard: difficulty === 'hard',
    faces,
    estimates: new Map<string, number>(),
    breakers: activeBreakers(v),
    style: runnerStyle(v),
    roots: v.servers.flatMap((s) => s.root),
    server: (key?: string) => v.servers.find((s) => s.id === key || s.label === key),
  }
}
export type Context = ReturnType<typeof context>
