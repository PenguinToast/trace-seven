import { cardLabel } from './names.ts'
import { useState } from 'react'
import { cards } from '../../catalog.ts'
import { cardName, msg } from '../../engine/messages.ts'
import type { Action, View } from '../../types.ts'
import { visibleLimit, type NativeDisabled } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'

type Scope = { decision: string; copies: Set<string>; sources: Set<string> }

// Store the draft locally; send only offered keys. In particular a grouped
// title expands to the visible copies on this board, never future copies.
export function useArchivesPicks(view: View, skips: Action[]) {
  const [draft, set] = useState<Scope>()
  const sources = skips.map(a => a.key).sort()
  const discards = new Set(skips.length ? view.corp.discard.filter(p => p.id).map(p => p.uid) : [])
  const cards = discards.size ? view.actions.filter(a => a.pickPurpose === 'access' && a.card && a.id && discards.has(a.card)) : []
  const copies = new Set(cards.map(a => a.key))
  const decision = JSON.stringify([...sources, ...[...copies].sort()])
  const scope = draft?.decision === decision ? draft : undefined
  function toggle(field: 'sources' | 'copies', actions: Action[]) {
    if (!scope) return
    const selected = new Set(scope[field])
    const remove = selected.has(actions[0].key)
    for (const a of actions) {
      if (remove) selected.delete(a.key)
      else selected.add(a.key)
    }
    set({ ...scope, [field]: selected })
  }
  return {
    copies, scope, toggle,
    cancel: () => set(undefined),
    edit: () => set({ decision, copies, sources: new Set(sources) }),
  }
}

export function ArchivesPicks({ skips, plan, disabled, choose, commit }: {
  skips: Action[]
  plan: ReturnType<typeof useArchivesPicks>
  disabled: NativeDisabled
  choose: (a: Action) => void
  commit: (keys: string[]) => void
}) {
  const { t, title, label, quantity, translate } = useLanguage()
  const { scope } = plan
  const selected = skips.filter(a => !scope || scope.sources.has(a.key))
  // The order of names in the footer carries no rules meaning.
  const submit = () => commit([
    ...selected.slice().sort((a, b) => a.accessSource! < b.accessSource! ? -1 : 1).map(a => a.key),
    ...(scope && scope.copies.size !== plan.copies.size ? [...scope.copies].sort() : []),
  ])
  return <div className="pickSkips" data-planning={!!scope || undefined}>
    <div className="archivesHeading">{t('Faceup discards this breach')}</div>
    {skips.map(a => {
      const active = scope?.sources.has(a.key)
      return scope
        ? <button key={a.key} disabled={disabled} aria-pressed={active}
            onClick={() => plan.toggle('sources', [a])}>
            {active && <Glyph name="check" />} {cardLabel(title({ id: a.accessSource! }))}
          </button>
        : <button key={a.key} disabled={disabled} aria-label={label(a)}
            data-action={a.key} data-skip onClick={() => choose(a)}>
            {translate(msg('Skip {0}', cardName(cards[a.accessSource!])))}
          </button>
    })}
    {scope
      ? <button className="primary archivesCommit" disabled={disabled || visibleLimit(!selected.length || !scope.copies.size, 'selection')}
          onClick={submit}>{t('Apply')} · {quantity(scope.copies.size, 'card')}</button>
      : <div className="archivesActions">
          {skips.length > 1 && <button data-skip-abilities disabled={disabled} onClick={submit}>
            {t('Skip these abilities')}
          </button>}
          <button data-archives-plan disabled={disabled} onClick={plan.edit}>{t('Choose skips')}</button>
        </div>}
  </div>
}
