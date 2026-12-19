import { display } from '../i18n/slots.ts'
import { cards } from '../../catalog.ts'
import type { View } from '../../types.ts'
import { cardLocations } from './choiceLabels.ts'
import { remainingCards } from './deckInventory.ts'
import type { Language } from '../i18n/translator.ts'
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
  return { warning: !!lost.length, lost }
}

export function breakerAdvice(lost: readonly { type: typeof breakerPairs[number]['type']; ice: typeof breakerPairs[number]['plural'] }[], { t, list }: Language) {
  if (!lost.length) return t('Check which ice your breakers can break.')
  if (lost.length === 1) {
    const { type, ice } = lost[0]
    return t('Keep a {0} for {1}. None left to draw.', { 0: t(type), 1: t(ice) })
  }
  return t('No more {0} to draw.', { 0: display(list(lost.map(r => t(`${r.type}s` as const)), 'disjunction')) })
}

export function lessonAdvice(required: string[], missing: string[], { locale, title, t, list }: Language) {
  const names = (missing.length ? missing : required).map(id => title({ id }))
  if (missing.length === 1) return t('Keep one {card}. Unmark a copy.', { card: names[0] })
  if (locale === 'en') return 'Keep one ' + names.join(' and one ') + '.'
  return t('Keep one copy of each of these cards: {cards}.', { cards: display(list(names)) })
}
