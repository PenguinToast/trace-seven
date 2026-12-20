import { deckLabelKey, maxDeckLabels, type DeckPrefs, type LabelCatalog } from '../../deckOrganization.ts'

export type LabelChange = { checked: boolean; create?: LabelCatalog[string] }
type Changes = Map<string, LabelChange>

// A mixed field cycles all -> none -> mixed. Returning to its initial
// state removes the edit, preserving each deck's original membership.
export function nextMembership(initial: boolean | undefined, pending: boolean | undefined) {
  if (initial === undefined && pending === false) return
  const next = !(pending ?? initial)
  return next === initial ? undefined : next
}

// Concurrent creation of the same ID becomes an assignment. If another
// ID takes the name, leave it unselected until the player chooses it.
export function liveChanges(labels: LabelCatalog, changes: Changes, deleted?: string[]) {
  let next: Changes | undefined
  let names: Set<string> | undefined
  for (const [id, change] of changes) {
    if (deleted?.includes(id) || !labels[id] && !change.create) {
      (next ??= new Map(changes)).delete(id)
    } else if (change.create && labels[id]) {
      (next ??= new Map(changes)).set(id, { checked: change.checked })
    } else if (change.create) {
      names ??= new Set(Object.values(labels).map(label => deckLabelKey(label.name)))
      if (names.has(deckLabelKey(change.create.name))) (next ??= new Map(changes)).delete(id)
    }
  }
  return next ?? changes
}

// Apply explicit edits to the latest preferences. Reject an over-limit
// batch whole, including any labels it would have created.
export function applyLabels(before: DeckPrefs, ids: string[], changes: Changes, favorite?: boolean): DeckPrefs | undefined {
  const live = liveChanges(before.labels, changes, before.deleted)
  if (!live.size && favorite === undefined) return before
  const decks = { ...before.decks }
  for (const id of ids) {
    const item = decks[id]
    const assigned = new Set(item?.labels)
    for (const [key, { checked }] of live) {
      if (checked) assigned.add(key)
      else assigned.delete(key)
    }
    if (assigned.size > maxDeckLabels) return
    decks[id] = { ...item, labels: [...assigned] }
    if (favorite !== undefined) decks[id].favorite = favorite
  }
  const labels = { ...before.labels }
  for (const [key, { checked, create }] of live) if (checked && create) labels[key] = create
  return { ...before, decks, labels }
}
