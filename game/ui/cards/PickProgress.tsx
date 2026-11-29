import { Glyph } from '../icons.tsx'
import { cards } from '../../catalog.ts'
import type { View } from '../../types.ts'
import type { PickDraft } from './pickDraft.ts'
import { pickedCards } from '../table/choiceLabels.ts'

export function PickProgress({ view, draft, disabled }: { view: View; draft?: PickDraft; disabled?: boolean }) {
  const progress = view.pickProgress
  if (!progress) return null
  const picks = pickedCards(view)
  if (draft) picks.push(...draft.selected.map(({ a }) => ({ id: a.id, name: a.label })))
  const ordered = !!progress.orderedPrints
  return <div className="pickProgress" role="status">
    <small>{ordered ? 'Order from top' : draft ? 'Selected' : 'Chosen'} · {picks.length} / {progress.limit}</small>
    {picks.length > 0 && <div>
      {picks.map(({ id, name }, i) => {
        const art = id && cards[id]?.art
        const item = draft?.selected[i - draft.fixed]
        return draft && item && !ordered
          ? <button key={item.a.key} data-preview={art} disabled={disabled} aria-label={'Deselect ' + name}
              onClick={() => draft.toggle(item.a)}><Glyph name="minus" />{name}</button>
          : <span key={i} data-preview={art}>{ordered && <b>{i + 1}</b>}{name}</span>
      })}
    </div>}
  </div>
}
