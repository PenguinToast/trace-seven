import { cards } from '../../catalog.ts'
import type { Face } from '../../types.ts'

// The keys are visible card types, plus a separate layout when grouping is
// off. Save only the projected handles, never card titles or hidden ids.
export type RigOrder = {
  [type: string]: string[] | string[][] | undefined
  groupedRows?: string[][]
  mixedRows?: string[][]
}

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

// Group labels follow the current projection, even when a previously
// unknown card turns faceup. Empty rows disappear and neighbors of the
// same type share one bracket. Earlier layouts only stored per-type order.
export function rigRows(rig: Face[], grouped: boolean, order: RigOrder,
  layout = grouped ? order.groupedRows : order.mixedRows) {
  const sections = rigSections(rig, grouped, order)
  if (!Array.isArray(layout)) return [sections]
  const remaining = new Map(sections.flatMap(([type, faces]) => faces.map(f => [f.uid, { type, f }] as const)))
  const rows: (typeof sections)[] = []
  const lastGroup = new Map<string, Face[]>()
  for (const uids of layout) {
    if (!Array.isArray(uids)) continue
    const row: typeof sections = []
    for (const uid of uids) {
      const entry = remaining.get(uid)
      if (!entry) continue
      remaining.delete(uid)
      const { type, f } = entry
      const last = row[row.length - 1]
      if (last?.[0] === type) last[1].push(f)
      else {
        const faces = [f]
        row.push([type, faces])
        lastGroup.set(type, faces)
      }
    }
    if (row.length) rows.push(row)
  }
  if (!rows.length) return [sections]
  // Fresh installs join the last existing bracket of their type.
  for (const { type, f } of remaining.values()) {
    const group = lastGroup.get(type)
    if (group) group.push(f)
    else {
      const faces = [f]
      rows[rows.length - 1].push([type, faces])
      lastGroup.set(type, faces)
    }
  }
  return rows
}

// Gap counts projected cards before the destination in the original row.
// Both a stack and a whole bracket move as a single block.
export function moveRig(rows: string[][], moving: string[], row: number, gap: number) {
  if (!moving.length || row < 0 || row > rows.length || gap < 0 || gap > (rows[row]?.length ?? 0)) return
  const keep = (uid: string) => !moving.includes(uid)
  const next = rows.map(ids => ids.filter(keep))
  if (row === rows.length) next.push(moving)
  else next[row].splice(rows[row].slice(0, gap).filter(keep).length, 0, ...moving)
  const filled = next.filter(ids => ids.length)
  if (JSON.stringify(filled) !== JSON.stringify(rows)) return filled
}
