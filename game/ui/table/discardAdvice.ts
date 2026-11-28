import { cards } from '../../catalog.ts'
import type { View } from '../../types.ts'
import { cardLocations } from './choiceLabels.ts'
import { remainingCards } from './deckInventory.ts'
import { breakerPairs } from './breakerPairs.ts'

// Only warn about a missing specialist. An AI or a way to recover
// cards from the heap might still get the Runner through the ice.
export function discardAdvice(
  v: View, decklist: Record<string, number> | undefined,
  available: Set<string>, count: number, marked: string[],
) {
  if (available.size <= count) return
  const stack = remainingCards(v, 'runner', decklist)
  if (!stack) return
  const { hand, discard } = v.runner
  const elsewhere = Object.keys(stack)
  for (const { face } of cardLocations(v).values()) {
    if (face.id && !hand.includes(face) && !discard.includes(face) && face.otherZone !== 'removed')
      elsewhere.push(face.id)
  }
  const roles = breakerPairs.flatMap(({ type, plural: ice }) => {
    const matches = (id: string) => cards[id]?.subtypes.includes(type)
    if (elsewhere.some(matches)) return []
    // Unavailable copies in the grip were already chosen for this discard.
    const copies = hand.filter(f => available.has(f.uid) && f.id && matches(f.id))
    if (!copies.length || copies.length > count) return []
    return [{ type, ice, lost: copies.every(f => marked.includes(f.uid)) }]
  })
  if (!roles.length) return
  const lost = roles.filter(r => r.lost)
  if (!lost.length) return { warning: false, text: 'Check which ice your breakers can break.' }
  if (lost.length === 1) {
    const { type, ice } = lost[0]
    return { warning: true, text: 'Keep a ' + type + ' for ' + ice + '. None left to draw.' }
  }
  const names = new Intl.ListFormat('en', { type: 'disjunction' }).format(lost.map(r => r.type + 's'))
  return { warning: true, text: 'No more ' + names + ' to draw.' }
}
