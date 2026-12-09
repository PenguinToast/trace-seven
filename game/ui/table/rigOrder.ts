import { cards } from '../../catalog.ts'
import type { Face } from '../../types.ts'

// The keys are visible card types, plus a separate layout when grouping is
// off. Save only the projected handles, never card titles or hidden ids.
export type RigOrder = Partial<Record<string, string[]>>

export function rigSections(rig: Face[], grouped: boolean, order: RigOrder) {
  const sections = new Map<string, Face[]>()
  for (const f of rig) {
    const type = !grouped ? 'all' : f.facedown || !f.id ? 'facedown' : cards[f.id].type
    if (!sections.has(type)) sections.set(type, [])
    sections.get(type)!.push(f)
  }
  const types = ['program', 'hardware', 'resource']
  const rank = (type: string) => types.includes(type) ? types.indexOf(type) : types.length
  for (const [type, faces] of sections) {
    const saved = order[type]
    if (Array.isArray(saved)) {
      // Absent handles are harmless. New installs follow the arranged cards.
      const positions = new Map(saved.map((uid, i) => [uid, i]))
      faces.sort((a, b) => (positions.get(a.uid) ?? saved.length) - (positions.get(b.uid) ?? saved.length))
    } else if (type === 'program') {
      const breaker = (f: Face) => Number(cards[f.id!].subtypes.includes('icebreaker'))
      faces.sort((a, b) => breaker(b) - breaker(a))
    }
  }
  return [...sections].sort(([a], [b]) => rank(a) - rank(b))
}

// A stack stays together while its copy numbers continue to reflect the
// original rig. The drop index refers to a gap in the original row.
export function moveStack(stacks: string[][], from: number, gap: number) {
  if (from < 0 || from >= stacks.length || gap < 0 || gap > stacks.length || gap === from || gap === from + 1) return
  const next = stacks.slice()
  const [stack] = next.splice(from, 1)
  next.splice(gap > from ? gap - 1 : gap, 0, stack)
  return next.flat()
}
