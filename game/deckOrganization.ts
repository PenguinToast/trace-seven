import type { Deck } from './catalog.ts'
import { library } from './lists.ts'

// Private preferences refer to a saved or preset ID. They never travel
// with a Deck (including copies, exports, room submissions or replays).
export type Organization = Record<string, {
  favorite?: boolean; recent?: number; labels?: string[]; archived?: boolean
}>
// Order sets the initial color. Subsequent edits refer to the label ID.
export const deckLabelPalette = {
  mint: '#74edcc', orange: '#ffb478', purple: '#bca4ff', yellow: '#ffdf84', blue: '#84c9ff', pink: '#ff92ae',
} as const
export type DeckLabelColor = keyof typeof deckLabelPalette
export type LabelColors = Record<string, DeckLabelColor>
export type LabelCatalog = Record<string, { name: string; color: DeckLabelColor }>
export type DeckPrefs = { decks: Organization; labels: LabelCatalog; deleted?: string[] }
// Only the legacy deckOrganization field stores names in membership lists.
export type DeckPreferences = { deckPrefs?: DeckPrefs; deckOrganization?: Organization; deckLabelColors?: LabelColors }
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
// here, then store only current library IDs in compactDeckPrefs.
const maxEntries = 1024
export function validLabelColors(v: unknown): v is LabelColors {
  // NFKC may expand a single character to 18. The final stored keys
  // are looked up only by validated legacy label names.
  return record(v) && Object.keys(v).length <= maxEntries * maxDeckLabels &&
    Object.entries(v).every(([key, color]) =>
      key.startsWith(':') && key.length > 1 && key.length <= 1 + maxDeckLabelLength * 18 &&
      !invalidLabelChars.test(key) && typeof color === 'string' && Object.hasOwn(deckLabelPalette, color))
}

const labelId = /^[ln][a-z0-9]{25}$/
const token = (n: bigint) => n.toString(36).padStart(25, '0')
export function newLabelId() {
  const [hi, lo] = crypto.getRandomValues(new BigUint64Array(2))
  return 'n' + token((hi << 64n) | lo)
}

// Independent upgrades of the same legacy account or offline backup must
// agree on the initial IDs. FNV-1a/128 is only used for this one-time mapping.
function legacyLabelId(key: string) {
  let hash = 0x6c62272e07bb014262b821756295c58dn
  for (const b of new TextEncoder().encode(key))
    hash = BigInt.asUintN(128, (hash ^ BigInt(b)) * 0x1000000000000000000013bn)
  return 'l' + token(hash)
}

export function readDeckPrefs({ deckPrefs, deckOrganization, deckLabelColors }: DeckPreferences): DeckPrefs | undefined {
  if (deckPrefs || !deckOrganization) return deckPrefs
  const labels: LabelCatalog = {}
  const decks: Organization = {}
  const ids = new Map<string, string>()
  for (const [deck, meta] of Object.entries(deckOrganization)) {
    decks[deck] = { ...meta }
    if (meta.labels) decks[deck].labels = meta.labels.map(name => {
      const key = deckLabelKey(name)
      const existing = ids.get(key)
      if (existing) return existing
      const id = legacyLabelId(key)
      ids.set(key, id)
      labels[id] = { name, color: labelColor(name, deckLabelColors) }
      return id
    })
  }
  return { decks, labels }
}

export function editDeckLabel(prefs: DeckPrefs, id: string, to: string | null, color: DeckLabelColor): DeckPrefs {
  if (!Object.hasOwn(prefs.labels, id)) return prefs
  if (to !== null) {
    if (!validDeckLabel(to) || !Object.hasOwn(deckLabelPalette, color)) return prefs
    const key = deckLabelKey(to)
    if (Object.entries(prefs.labels).some(([other, label]) => other !== id && deckLabelKey(label.name) === key))
      return prefs
    return { ...prefs, labels: { ...prefs.labels, [id]: { name: to, color } } }
  }
  const labels = { ...prefs.labels }, decks = { ...prefs.decks }
  delete labels[id]
  for (const [deck, meta] of Object.entries(decks)) {
    if (!meta.labels?.includes(id)) continue
    const remaining = meta.labels.filter(x => x !== id)
    decks[deck] = { ...meta, labels: remaining }
    if (!remaining.length) delete decks[deck].labels
    if (!Object.keys(decks[deck]).length) delete decks[deck]
  }
  // Keep only the opaque token. A late assignment, even after a lost
  // acknowledgment, cannot put this ID back in the catalog.
  return { decks, labels, deleted: [...prefs.deleted ?? [], id] }
}

export function validDeckPrefs(v: unknown): v is DeckPrefs {
  if (!record(v) || Object.keys(v).some(k => !['decks', 'labels', 'deleted'].includes(k))) return false
  const { labels, deleted } = v
  if (!record(labels) || Object.keys(labels).length > maxEntries * maxDeckLabels) return false
  const names = new Set<string>()
  for (const [id, label] of Object.entries(labels)) {
    if (!labelId.test(id) || !record(label) || Object.keys(label).length !== 2 || !validDeckLabel(label.name) ||
        typeof label.color !== 'string' || !Object.hasOwn(deckLabelPalette, label.color)) return false
    const key = deckLabelKey(label.name)
    if (names.has(key)) return false
    names.add(key)
  }
  if (deleted !== undefined && (!Array.isArray(deleted) || deleted.length > 32768 ||
      !deleted.every(id => typeof id === 'string' && labelId.test(id) && !Object.hasOwn(labels, id)) ||
      new Set(deleted).size !== deleted.length)) return false
  return validEntries(v.decks, labels)
}

export function validOrganization(v: unknown): v is Organization {
  return validEntries(v)
}

function validEntries(v: unknown, catalog?: Record<string, unknown>) {
  if (!record(v) || Object.keys(v).length > maxEntries) return false
  return Object.entries(v).every(([id, meta]) => {
    if (!/^[\w-]{1,80}$/.test(id) || Object.hasOwn(Object.prototype, id) ||
        !record(meta) || Object.keys(meta).some(k => !fields.has(k))) return false
    const { favorite, recent, labels, archived } = meta
    return (favorite === undefined || typeof favorite === 'boolean') &&
      (archived === undefined || typeof archived === 'boolean' && (!archived || savedId.test(id))) &&
      (recent === undefined || typeof recent === 'number' && Number.isSafeInteger(recent) && recent > 0) &&
      (labels === undefined || Array.isArray(labels) && labels.length <= maxDeckLabels &&
        (catalog ? labels.every(id => typeof id === 'string' && Object.hasOwn(catalog, id)) && new Set(labels).size === labels.length
          : labels.every(validDeckLabel) && new Set(labels.map(deckLabelKey)).size === labels.length))
  })
}

// Keep inactive preferences sparse. Evicting a recent choice never
// removes its star or labels. Deleting a saved deck removes all its data.
export function compactDeckPrefs(prefs: DeckPrefs, saved: Saved = {}): DeckPrefs {
  const deleted = new Set(prefs.deleted)
  const labels: LabelCatalog = {}
  const current = (id: string) => library[id] ?? (savedId.test(id) ? saved[id] : undefined)
  const entries = Object.entries(prefs.decks).filter(([id]) => current(id))
  const counts = { corp: 0, runner: 0 }
  const recent = new Set(entries.filter(([, meta]) => meta.recent)
    .sort(([a, left], [b, right]) => right.recent! - left.recent! || (a < b ? -1 : 1))
    .filter(([id]) => ++counts[current(id)!.side] <= maxRecentDecks).map(([id]) => id))
  const decks: Organization = {}
  for (const [id, meta] of entries) {
    const entry: Organization[string] = {}
    if (meta.favorite) entry.favorite = true
    if (meta.archived && !library[id]) entry.archived = true
    if (recent.has(id)) entry.recent = meta.recent
    const assigned = new Set<string>()
    for (const key of meta.labels ?? []) {
      if (deleted.has(key) || !Object.hasOwn(prefs.labels, key)) continue
      assigned.add(key)
      labels[key] = prefs.labels[key]
      if (assigned.size === maxDeckLabels) break
    }
    if (assigned.size) entry.labels = [...assigned]
    if (Object.keys(entry).length) decks[id] = entry
  }
  return { decks, labels, ...(deleted.size > 0 && { deleted: [...deleted] }) }
}

// Concurrent creations or renames can collide even though each device
// checked uniqueness. Never transfer memberships between distinct IDs.
function uniqueNames(labels: LabelCatalog, synced: LabelCatalog) {
  const taken = new Set(Object.values(labels).map(l => deckLabelKey(l.name)))
  const used = new Set<string>()
  // Prefer the spelling already accepted by the server.
  const priority = (id: string) => synced[id]?.name === labels[id].name ? 0 : 1
  for (const id of Object.keys(labels).sort((a, b) => priority(a) - priority(b))) {
    const label = labels[id]
    const key = deckLabelKey(label.name)
    if (used.has(key)) {
      let i = 2, name: string
      do {
        const suffix = ' (' + i++ + ')'
        name = label.name.slice(0, maxDeckLabelLength - suffix.length).replace(/[\uD800-\uDBFF]$/, '').trimEnd() + suffix
      } while (taken.has(deckLabelKey(name)))
      labels[id] = { ...label, name }
      taken.add(deckLabelKey(name))
    } else used.add(key)
  }
}

// Three-way merge by ID. Unassigning a label from its last deck prunes
// unused metadata, but only an explicit global delete retires the ID.
export function mergeDeckPrefs(saved: Saved, base: DeckPreferences, local: DeckPreferences, remote: DeckPreferences) {
  const previous = readDeckPrefs(base)
  const here = readDeckPrefs(local) ?? previous, there = readDeckPrefs(remote) ?? previous
  if (!here || !there) {
    const only = here ?? there
    return only && compactDeckPrefs(only, saved)
  }
  const deleted = [...new Set([...there.deleted ?? [], ...here.deleted ?? [], ...previous?.deleted ?? []])]
  const labels = { ...there.labels }
  for (const [id, edit] of Object.entries(here.labels)) {
    const synced = labels[id], before = previous?.labels[id]
    if (!synced || !before) {
      labels[id] = synced ?? edit
      continue
    }
    // A legacy backup may put a different spelling first after moving
    // a label. A spelling change must not undo an independent rename.
    const renamed = edit.name !== before.name &&
      (synced.name === before.name || deckLabelKey(edit.name) !== deckLabelKey(before.name))
    labels[id] = {
      name: renamed ? edit.name : synced.name,
      color: edit.color !== before.color ? edit.color : synced.color,
    }
  }
  const decks = { ...there.decks }
  for (const id of Object.keys({ ...previous?.decks, ...here.decks })) {
    const before = previous?.decks[id] ?? {}, edit = here.decks[id] ?? {}, synced = there.decks[id] ?? {}
    const members = new Set(synced.labels)
    for (const key of before.labels ?? []) if (!edit.labels?.includes(key)) members.delete(key)
    for (const key of edit.labels ?? []) if (!before.labels?.includes(key)) members.add(key)
    decks[id] = {
      favorite: edit.favorite !== before.favorite ? edit.favorite : synced.favorite,
      archived: edit.archived !== before.archived ? edit.archived : synced.archived,
      recent: edit.recent === before.recent ? synced.recent : synced.recent === before.recent ? edit.recent
        : Math.max(edit.recent ?? 0, synced.recent ?? 0),
      labels: [...members],
    }
  }
  const result = compactDeckPrefs({ decks, labels, deleted }, saved)
  uniqueNames(result.labels, there.labels)
  return result
}
