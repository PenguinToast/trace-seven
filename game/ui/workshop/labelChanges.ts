import { deckLabelKey, maxDeckLabels, type Organization } from '../../deckOrganization.ts'

export type LabelChange = { name: string; checked: boolean }

// A mixed field cycles all -> none -> mixed. Returning to its initial
// state removes the edit, preserving each deck's original membership.
export function nextMembership(initial: boolean | undefined, pending: boolean | undefined) {
  if (initial === undefined && pending === false) return
  const next = !(pending ?? initial)
  return next === initial ? undefined : next
}

// Apply only explicit changes to the latest metadata, preserving the
// order and spelling of existing labels. Reject an over-limit batch whole.
export function applyLabels(before: Organization, ids: string[], changes: ReadonlyMap<string, LabelChange>, favorite?: boolean) {
  const next = { ...before }
  for (const id of ids) {
    const item = before[id]
    const names = new Map((item?.labels ?? []).map(s => [deckLabelKey(s), s]))
    for (const [key, { name, checked }] of changes) {
      if (!checked) names.delete(key)
      else if (!names.has(key)) names.set(key, name)
    }
    if (names.size > maxDeckLabels) return
    next[id] = { ...item, labels: [...names.values()] }
    if (favorite !== undefined) next[id].favorite = favorite
  }
  return next
}
