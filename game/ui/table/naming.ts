import { cards } from '../../catalog.ts'
import { disclosedCards } from '../../matchPrintings.ts'
import type { View } from '../../types.ts'

// Rank only actual offers from the deciding seat. A matching title was
// disclosed in this view, but it needn't still be in the same zone.
export function priorityTitles(view: View) {
  const names = new Set<string>()
  const { naming } = view
  if (!naming || view.side !== view.decision) return names
  const offered = new Set(view.actions.map(a => a.id))
  if (naming === 'heap' || naming === 'archives') {
    const pile = naming === 'heap' ? view.runner.discard : view.corp.discard
    for (const { id } of pile) if (id && offered.has(id)) names.add(id)
  } else {
    disclosedCards(view, id => {
      if (!id || !offered.has(id)) return
      const c = cards[id]
      if (naming === 'agenda' ? c?.type === 'agenda' : c?.side === 'runner' && c.type !== 'identity')
        names.add(id)
    })
  }
  return names
}
