import { native } from './native.ts'
import { InvalidDiscard } from './errors.ts'
import type { Option } from './api.ts'

export { InvalidDiscard }

// Validate the whole choice before leaving the action window or
// picking a single card. A saved midway discard can offer only the unpicked IDs.
export function validateDiscards(d: { options: Pick<Option, 'card'>[] },
  first: Pick<Option, 'kind' | 'card' | 'discardCount'>, hand: { uid: string }[], ids: string[]) {
  const end = first.kind === 'end-turn'
  if (native && Array.isArray(ids) && ids.every(uid => typeof uid === 'string')) {
    const result = native<'count' | 'selection' | 'ok'>('discard', {
      required: first.discardCount, first: first.card, ids, end,
      eligible: end ? hand.map(p => p.uid) : d.options.map(a => a.card),
    })
    if (result === 'ok') return
    if (result === 'selection') throw new InvalidDiscard('Invalid discard selection')
    throw new InvalidDiscard('Choose exactly the required number of cards to discard')
  }
  if (
    !first.discardCount || !Array.isArray(ids) || ids.length !== first.discardCount ||
    new Set(ids).size !== ids.length || (!end && first.card !== ids[0])
  ) throw new InvalidDiscard('Choose exactly the required number of cards to discard')
  const eligible = new Set(end ? hand.map(p => p.uid) : d.options.map(a => a.card))
  if (!ids.every(uid => eligible.has(uid))) throw new InvalidDiscard('Invalid discard selection')
}
