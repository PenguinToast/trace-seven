import { cards } from '../../../catalog.ts'
import { cardName, creditMessage, english, joinMessages, labeled, msg, named } from '../../messages.ts'

// The legacy caption reader also needs these words without loading any gameplay rules.
export function lampadesTrash(cost: number) {
  const credits = creditMessage(cost, 'stealth')
  const counter = named('{n} power counter', { n: 1 })
  const label = joinMessages([named('Trash with {card}', { card: cardName(cards.lampades) }),
    named('{counter} and {credits}', { counter, credits })])
  const pickVerbMessage = msg('Trash · 1 power + {0}₡ stealth', cost)
  return { ...labeled(label), pickVerb: english(pickVerbMessage), pickVerbMessage }
}
