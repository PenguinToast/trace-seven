import type { Action, View } from '../../types.ts'
import type { cardChoices } from '../table/board.ts'

// Share one draft between the mat and the chooser. Only groups the engine
// identifies as uninterrupted selections can be edited before committing.
export function pickDraft(view: View, choices: ReturnType<typeof cardChoices>, draft: string[] | undefined, edit: (keys: string[]) => void) {
  const group = view.pickGroup, progress = view.pickProgress
  if (!group || !progress || !choices) return
  const fixed = (progress.orderedPrints ?? progress.picked).length
  const limit = progress.limit - fixed
  if (limit <= 1) return
  const ordering = !!progress.orderedPrints
  const byKey = new Map(choices.items.map(item => [item.a.key, item]))
  const optional = choices.alternatives.some(a => a.mode === 'decline')
  const original = Array.from(byKey.keys())
  const keys = draft ?? (ordering || !optional && limit === original.length ? original : [])
  const selected = keys.map(key => byKey.get(key)!)
  const full = keys.length === limit
  const canCommit = full || optional && keys.length > 0
  const refund = selected.reduce((n, item) => n + (item.a.pickGain ?? 0), 0)
  const label = ordering ? keys.some((key, i) => original[i] !== key) ? group.commit : 'Keep order'
    : canCommit ? group.commit + ' ' + (keys.length + fixed) + (refund && !fixed ? ' · +' + refund + '₡' : '')
    : 'Select ' + (limit - keys.length) + (keys.length ? ' more' : '')
  const picked = (a: Action) => keys.includes(a.key)
  const duplicate = (a: Action) => !!group.distinct && selected.some(item => item.a.id === a.id)
  const blocked = (a: Action) => !picked(a) && (full || duplicate(a))
  function toggle(a: Action) {
    if (ordering || blocked(a) || !byKey.has(a.key)) return
    edit(picked(a) ? keys.filter(k => k !== a.key) : [...keys, a.key])
  }
  return { group, ordering, limit, fixed, keys, selected, full, canCommit, label, picked, duplicate, blocked, toggle, edit }
}

export type PickDraft = NonNullable<ReturnType<typeof pickDraft>>
