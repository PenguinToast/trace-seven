import { english, joinMessages, msg } from '../../engine/messages.ts'
import type { Action, View } from '../../types.ts'
import { programInstallTotals } from '../../programInstall.ts'
import type { cardChoices } from '../table/board.ts'

// Share one draft between the mat and the chooser. Only groups the engine
// identifies as uninterrupted selections can be edited before committing.
export function pickDraft(view: View, choices: ReturnType<typeof cardChoices>, draft: string[] | undefined, edit: (keys: string[]) => void) {
  const quote = view.programInstall
  const group: View['pickGroup'] = view.pickGroup ?? (quote && { commit: 'Trash', commitMessage: msg('Trash') })
  const progress = view.pickProgress
  if (!group || (!progress && !quote) || !choices) return
  const fixed = (progress?.orderedPrints ?? progress?.picked)?.length ?? 0
  const limit = (progress?.limit ?? choices.items.length) - fixed
  if (limit <= 1 && !quote) return
  const ordering = !!progress?.orderedPrints
  // A pile can still address a specific copy. Keep its key for the
  // submission, and let the shared tile deselect that same copy.
  const byKey = new Map(choices.items.flatMap(item => item.copies.map(a => [a.key, item] as const)))
  const optional = group.minimum !== undefined || choices.alternatives.some(a => a.mode === 'decline')
  const required = optional ? Math.max(1, (group.minimum ?? 0) - fixed) : limit
  const original = choices.items.map(item => item.a.key)
  const target = quote?.target && choices.items.find(item => item.face.uid === quote.target)
  const keys = draft ?? (target ? [target.a.key] : ordering || !quote && !optional && limit === original.length ? original : [])
  const selected = keys.map(key => byKey.get(key)!)
  const full = keys.length === limit
  const programs = quote && programInstallTotals(quote, selected.map(item => item.face.uid))
  const canCommit = programs ? programs.valid : full || optional && keys.length >= required
  const refund = selected.reduce((n, item) => n + (item.a.pickGain ?? 0), 0)
  const commit = group.commitMessage ?? msg('@legacy', group.commit)
  const labelMessage = programs ? keys.length ? msg('Trash {0} & Install', keys.length) : msg('Keep all & install')
    : ordering ? keys.some((key, i) => original[i] !== key) ? commit : msg('Keep order')
    : canCommit ? joinMessages([
      msg('{0} {1}', commit, keys.length + fixed),
      ...(refund && !fixed ? [msg('+{0}₡', refund)] : []),
    ])
    : keys.length ? msg('Select {0} more', required - keys.length) : msg('Select {0}', required)
  const label = english(labelMessage)
  const picked = (a: Action) => selected.includes(byKey.get(a.key)!)
  const duplicate = (a: Action) => !!group.distinct && selected.some(item => item.a.id === a.id)
  const blocked = (a: Action) => !picked(a) && (full || duplicate(a))
  function toggle(a: Action) {
    if (ordering || blocked(a) || !byKey.has(a.key)) return
    edit(picked(a) ? keys.filter(k => byKey.get(k) !== byKey.get(a.key)) : [...keys, a.key])
  }
  return { group, ordering, limit, fixed, keys, selected, full, canCommit, label, labelMessage, picked, duplicate, blocked, toggle, edit, programs }
}

export type PickDraft = NonNullable<ReturnType<typeof pickDraft>>
