import type { Deck } from './catalog.ts'
import { library } from './lists.ts'

// Private preferences refer to a saved or preset ID. They never travel
// with a Deck (including copies, exports, room submissions or replays).
export type Organization = Record<string, {
  favorite?: boolean; recent?: number; labels?: string[]; archived?: boolean
}>
// Order is part of the original label hash. Only exceptions to this
// palette live in the profile, once per normalized name across all decks.
export const deckLabelPalette = {
  mint: '#74edcc', orange: '#ffb478', purple: '#bca4ff', yellow: '#ffdf84', blue: '#84c9ff', pink: '#ff92ae',
} as const
export type DeckLabelColor = keyof typeof deckLabelPalette
export type LabelColors = Record<string, DeckLabelColor>
export type DeckPreferences = { deckOrganization?: Organization; deckLabelColors?: LabelColors }
const paletteNames = Object.keys(deckLabelPalette) as DeckLabelColor[]
type Saved = Record<string, Deck>
export const maxDeckLabels = 12
export const maxDeckLabelLength = 32
export const maxRecentDecks = 40 // per side
const savedId = /^[a-f0-9]{64}$/

export const cleanDeckLabel = (s: string) => s.trim().normalize('NFC')
export const deckLabelKey = (s: string) => s.trim().normalize('NFKC').toLowerCase()
const invalidLabelChars = /[\p{Cc}\p{Cs}\p{Bidi_Control}\p{Zl}\p{Zp}]/u
export function validDeckLabel(value: unknown): value is string {
  return typeof value === 'string' && value.length <= maxDeckLabelLength &&
    value === cleanDeckLabel(value) && !invalidLabelChars.test(value) &&
    /[^\s\p{Default_Ignorable_Code_Point}]/u.test(value)
}

// Prefix keys so even a literal "__proto__" label is ordinary data.
const colorKey = (name: string) => ':' + deckLabelKey(name)
export function labelColor(name: string, overrides?: LabelColors): DeckLabelColor {
  const key = deckLabelKey(name)
  const override = overrides?.[':' + key]
  if (override) return override
  let hash = 0
  for (const ch of key) hash = (hash * 31 + ch.codePointAt(0)!) >>> 0
  return paletteNames[hash % paletteNames.length]
}

function record(v: unknown): v is Record<string, unknown> {
  return !!v && typeof v === 'object' && !Array.isArray(v)
}
const fields = new Set(['favorite', 'recent', 'labels', 'archived'])
// A client can refer to a recently retired preset. Validate key syntax
// here, then store only current library IDs in compactOrganization.
const maxEntries = 1024
export function validLabelColors(v: unknown): v is LabelColors {
  // NFKC may expand a single character to 18. The final stored keys
  // are rebuilt from the validated labels themselves in compactLabelColors.
  return record(v) && Object.keys(v).length <= maxEntries * maxDeckLabels &&
    Object.entries(v).every(([key, color]) =>
      key.startsWith(':') && key.length > 1 && key.length <= 1 + maxDeckLabelLength * 18 &&
      !invalidLabelChars.test(key) && typeof color === 'string' && Object.hasOwn(deckLabelPalette, color))
}

export function compactLabelColors(org?: Organization, colors?: LabelColors): LabelColors | undefined {
  if (!colors) return
  const used: LabelColors = {}
  for (const meta of Object.values(org ?? {})) for (const label of meta.labels ?? []) {
    const key = colorKey(label)
    if (colors[key] && colors[key] !== labelColor(label)) used[key] = colors[key]
  }
  return used
}

// Operate on the whole library, including decks hidden by the current
// filters. Recheck collisions here against the latest profile revision.
export function editDeckLabel(prefs: DeckPreferences, from: string, to: string | null, color: DeckLabelColor): DeckPreferences {
  if (to !== null && (!validDeckLabel(to) || !Object.hasOwn(deckLabelPalette, color))) return prefs
  const old = colorKey(from), next = to && colorKey(to)
  const org = { ...prefs.deckOrganization }
  let found = false
  for (const [id, meta] of Object.entries(org)) {
    const keys = meta.labels?.map(colorKey)
    if (next && old !== next && keys?.includes(next)) return prefs
    if (!keys?.includes(old)) continue
    found = true
    const labels = meta.labels!.flatMap((name, index) => keys[index] === old ? to ?? [] : name)
    org[id] = { ...meta, labels }
    if (!labels.length) delete org[id].labels
    if (!Object.keys(org[id]).length) delete org[id]
  }
  if (!found) return prefs
  const colors = { ...prefs.deckLabelColors }
  delete colors[old]
  if (to && color !== labelColor(to)) colors[colorKey(to)] = color
  return { deckOrganization: org, deckLabelColors: colors }
}

export function mergeLabelColors(org?: Organization, base?: LabelColors, local = base, remote = base) {
  if (!local && !remote) return
  const colors = { ...remote }
  for (const key of Object.keys({ ...base, ...local })) {
    if (local?.[key] === base?.[key]) continue
    if (local?.[key]) colors[key] = local[key]
    else delete colors[key]
  }
  return compactLabelColors(org, colors)
}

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
