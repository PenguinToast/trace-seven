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
export type LabelCatalog = Record<string, { name: string; color: DeckLabelColor }>
export type DeckPrefs = { decks: Organization; labels: LabelCatalog; deleted?: string[] }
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

export function labelColor(name: string): DeckLabelColor {
  const key = deckLabelKey(name)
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
const labelId = /^n[a-z0-9]{25}$/

// Devices creating the same name offline must agree on its initial ID.
// Seed with FNV-1a/128 once. Renaming never recomputes the ID. Skip
// every retired ID and any still in use under a different display name.
export function newLabelId(name: string, labels: LabelCatalog, deleted?: string[]) {
  let hash = 0x6c62272e07bb014262b821756295c58dn
  for (const b of new TextEncoder().encode(deckLabelKey(name)))
    hash = BigInt.asUintN(128, (hash ^ BigInt(b)) * 0x1000000000000000000013bn)
  const retired = new Set(deleted)
  for (;;) {
    const id = 'n' + hash.toString(36).padStart(25, '0')
    if (!retired.has(id) && !Object.hasOwn(labels, id)) return id
    hash++
  }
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

function validEntries(v: unknown, catalog: Record<string, unknown>) {
  if (!record(v) || Object.keys(v).length > maxEntries) return false
  return Object.entries(v).every(([id, meta]) => {
    if (!/^[\w-]{1,80}$/.test(id) || Object.hasOwn(Object.prototype, id) ||
        !record(meta) || Object.keys(meta).some(k => !fields.has(k))) return false
    const { favorite, recent, labels, archived } = meta
    return (favorite === undefined || typeof favorite === 'boolean') &&
      (archived === undefined || typeof archived === 'boolean' && (!archived || savedId.test(id))) &&
      (recent === undefined || typeof recent === 'number' && Number.isSafeInteger(recent) && recent > 0) &&
      (labels === undefined || Array.isArray(labels) && labels.length <= maxDeckLabels &&
        labels.every(id => typeof id === 'string' && Object.hasOwn(catalog, id)) && new Set(labels).size === labels.length)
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

// Equal creations already share an ID. If two *different* labels were
// renamed into a collision, prefer their actual names to inventing one.
function resolveRenames(labels: LabelCatalog, previous: LabelCatalog, here: LabelCatalog, there: LabelCatalog) {
  const ids = Object.keys(labels)
  const taken = new Set(ids.map(id => deckLabelKey(labels[id].name)))
  if (taken.size === ids.length) return
  const alternative = (id: string) => [there[id], here[id], previous[id]]
    .find(label => label && !taken.has(deckLabelKey(label.name)))?.name
  const used = new Set<string>()
  // A creation has no old name to restore. Between competing renames,
  // protect the first accepted rename and restore the other if possible.
  const priority = (id: string) => (alternative(id) ? 2 : 0) + (there[id]?.name === labels[id].name ? 0 : 1)
  for (const id of ids.sort((a, b) => priority(a) - priority(b))) {
    const label = labels[id]
    const key = deckLabelKey(label.name)
    if (used.has(key)) {
      // A chain of renames may have consumed *all* previous names.
      // Keep these separate identities and memberships intact.
      let name = alternative(id), i = 2
      while (!name || taken.has(deckLabelKey(name))) {
        const suffix = ' (' + i++ + ')'
        name = label.name.slice(0, maxDeckLabelLength - suffix.length).replace(/[\uD800-\uDBFF]$/, '').trimEnd() + suffix
      }
      labels[id] = { ...label, name }
      taken.add(deckLabelKey(name))
    } else used.add(key)
  }
}

type DeckLibrary = { custom?: Saved; deckPrefs?: DeckPrefs }

// Three-way merge by ID. Unassigning a label from its last deck prunes
// unused metadata, but only an explicit global delete retires the ID.
export function mergeDeckPrefs(saved: Saved, base: DeckLibrary, local: DeckLibrary, remote: DeckLibrary) {
  const previous = base.deckPrefs
  const here = local.deckPrefs ?? previous, there = remote.deckPrefs ?? previous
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
    labels[id] = {
      name: edit.name !== before.name ? edit.name : synced.name,
      color: edit.color !== before.color ? edit.color : synced.color,
    }
  }
  const decks = { ...there.decks }
  for (const id of Object.keys({ ...previous?.decks, ...here.decks })) {
    const before = previous?.decks[id] ?? {}
    // Keeping an edited deck over a competing deletion also keeps its
    // preferences. The deleting device pruned them along with the deck.
    const edit = saved[id] && !local.custom?.[id] ? before : here.decks[id] ?? {}
    const synced = saved[id] && !remote.custom?.[id] ? before : there.decks[id] ?? {}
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
  resolveRenames(result.labels, previous?.labels ?? {}, here.labels, there.labels)
  return result
}
