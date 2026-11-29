import { cards } from '../../catalog.ts'
import type { View } from '../../types.ts'
import { pickedCards } from '../table/choiceLabels.ts'

export function PickProgress({ view }: { view: View }) {
  const progress = view.pickProgress
  if (!progress) return null
  const picks = pickedCards(view)
  const ordered = !!progress.orderedPrints
  return <div className="pickProgress" role="status">
    <small>{ordered ? 'New order from top' : 'Chosen'} · {picks.length} / {progress.limit}</small>
    {picks.length > 0 && <div>
      {picks.map(({ id, name }, i) => <span key={i} data-preview={id && cards[id]?.art}>
        {ordered && <b>{i + 1}</b>}{name}
      </span>)}
    </div>}
  </div>
}
