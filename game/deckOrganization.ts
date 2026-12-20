import type { Deck } from './catalog.ts'
import { library } from './lists.ts'

// Private preferences refer to a saved or preset ID. They never travel
// with a Deck (including copies, exports, room submissions or replays).
export type Organization = Record<string, {
  favorite?: boolean; recent?: number; labels?: string[]; archived?: boolean
}>
type Saved = Record<string, Deck>
export const maxDeckLabels = 12
export const maxDeckLabelLength = 32
export const maxRecentDecks = 40 // per side
const savedId = /^[a-f0-9]{64}$/

export const cleanDeckLabel = (s: string) => s.trim().normalize('NFC')
export const deckLabelKey = (s: string) => s.trim().normalize('NFKC').toLowerCase()
export function validDeckLabel(value: unknown): value is string {
  return typeof value === 'string' && value.length <= maxDeckLabelLength &&
    value === cleanDeckLabel(value) && !/[\p{Cc}\p{Cs}\p{Bidi_Control}\p{Zl}\p{Zp}]/u.test(value) &&
    /[^\s\p{Default_Ignorable_Code_Point}]/u.test(value)
}

function record(v: unknown): v is Record<string, unknown> {
  return !!v && typeof v === 'object' && !Array.isArray(v)
}
const fields = new Set(['favorite', 'recent', 'labels', 'archived'])
// A client can refer to a recently retired preset. Validate key syntax
// here, then store only current library IDs in compactOrganization.
const maxEntries = 1024
export function validOrganization(v: unknown): v is Organization {
  if (!record(v) || Object.keys(v).length > maxEntries) return false
  return Object.entries(v).every(([id, meta]) => {
    if (!/^[\w-]{1,80}$/.test(id) || Object.hasOwn(Object.prototype, id) ||
        !record(meta) || Object.keys(meta).some(k => !fields.has(k))) return false
    const { favorite, recent, labels, archived } = meta
    return (favorite === undefined || typeof favorite === 'boolean') &&
      (archived === undefined || typeof archived === 'boolean' && (!archived || savedId.test(id))) &&
      (recent === undefined || typeof recent === 'number' && Number.isSafeInteger(recent) && recent > 0) &&
      (labels === undefined || Array.isArray(labels) && labels.length <= maxDeckLabels &&
        labels.every(validDeckLabel) && new Set(labels.map(deckLabelKey)).size === labels.length)
  })
}

// Keep inactive preferences sparse. Evicting a recent choice never
// removes its star or labels. Deleting a saved deck removes all its data.
export function compactOrganization(org: Organization, saved: Saved = {}): Organization {
  const current = (id: string) => library[id] ?? (savedId.test(id) ? saved[id] : undefined)
  const entries = Object.entries(org).filter(([id]) => current(id))
  const counts = { corp: 0, runner: 0 }
  const recent = new Set(entries.filter(([, meta]) => meta.recent)
    .sort(([a, left], [b, right]) => right.recent! - left.recent! || (a < b ? -1 : 1))
    .filter(([id]) => ++counts[current(id)!.side] <= maxRecentDecks).map(([id]) => id))
  const result: Organization = {}
  for (const [id, meta] of entries) {
    const entry: Organization[string] = {}
    if (meta.favorite) entry.favorite = true
    if (meta.archived && !library[id]) entry.archived = true
    if (recent.has(id)) entry.recent = meta.recent
    const labels = new Map<string, string>()
    for (const label of meta.labels ?? []) {
      const name = cleanDeckLabel(label)
      if (validDeckLabel(name)) labels.set(deckLabelKey(name), name)
      if (labels.size === maxDeckLabels) break
    }
    if (labels.size) entry.labels = [...labels.values()]
    if (Object.keys(entry).length) result[id] = entry
  }
  return result
}

// Apply only local changes since the last acknowledged version. A missing
// profile field means an older client; a missing membership is a removal.
// Concurrent additions share the available slots, already-synced labels first.
export function mergeOrganization(saved: Saved, base?: Organization, local = base, remote = base) {
  if (!local && !remote) return
  const merged: Organization = { ...remote }
  const indexed = (labels?: string[]) => new Map(labels?.map(label => [deckLabelKey(label), label]))
  for (const id of Object.keys({ ...base, ...local })) {
    const before = base?.[id] ?? {}, here = local?.[id] ?? {}, there = remote?.[id] ?? {}
    const previous = indexed(before.labels), edits = indexed(here.labels), labels = indexed(there.labels)
    for (const key of previous.keys()) if (!edits.has(key)) labels.delete(key)
    for (const [key, name] of edits) if (previous.get(key) !== name) labels.set(key, name)
    merged[id] = {
      favorite: here.favorite !== before.favorite ? here.favorite : there.favorite,
      archived: here.archived !== before.archived ? here.archived : there.archived,
      recent: here.recent === before.recent ? there.recent : there.recent === before.recent ? here.recent
        : Math.max(here.recent ?? 0, there.recent ?? 0),
      labels: [...labels.values()],
    }
  }
  return compactOrganization(merged, saved)
}
