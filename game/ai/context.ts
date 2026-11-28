import type { Face, Server, View } from '../types.ts'
import { runnerStyle } from './decks.ts'
import { activeBreakers } from './encounters.ts'
import type { Memory, Difficulty } from './memory.ts'
import { features, probability } from './remoteBelief.ts'

function indexFaces(v: View) {
  const faces = new Map<string, Face>()
  function register(c: Face) {
    faces.set(c.uid, c)
    c.hosted?.forEach(register)
  }
  for (const p of [v.runner, v.corp]) {
    register(p.identity)
    p.hand.forEach(register)
    p.scored.forEach(register)
    p.discard.forEach(register)
    p.other.forEach(register)
  }
  v.rig.forEach(register)
  for (const s of v.servers) {
    s.root.forEach(register)
    s.ice.forEach(register)
  }
  if (v.focus && !faces.has(v.focus.uid)) register(v.focus)
  return faces
}

// Build lookups only when needed. Hypothetical plays can vary the rig,
// hand and budget, but share reads of the original seat's observation.
export function context(v: View, difficulty: Difficulty, m: Readonly<Memory>) {
  let faces: Map<string, Face> | undefined
  let style: ReturnType<typeof runnerStyle> | undefined
  let estimates: Map<string, number> | undefined
  return {
    v,
    m,
    easy: difficulty === 'easy',
    hard: difficulty === 'hard',
    face: (uid?: string) => (uid ? (faces ??= indexFaces(v)).get(uid) : undefined),
    breakers: activeBreakers(v),
    runnerStyle: () => (style ??= runnerStyle(v)),
    roots: v.servers.flatMap((s) => s.root),
    server: (key?: string) => (key ? v.servers.find((s) => s.id === key) : undefined),
    agendaProbability(s: Server) {
      const known = estimates?.get(s.id)
      if (known !== undefined) return known
      const estimate = probability(features(v, s, m.seen))
      estimates ??= new Map()
      estimates.set(s.id, estimate)
      return estimate
    },
  }
}
export type Context = ReturnType<typeof context>
