import type { RuleChoice } from './api.ts'
import type { Message } from './messages.ts'

// Short plain quantity menus have direct buttons. Replacements and menus
// with a quoted price or other explicit presentation can use the picker sooner.
export const minAmountChoices = 5

// Annotate existing quantities without changing rule identities or making
// short lists of direct actions take an extra confirmation.
export function suggestAmount<T extends RuleChoice>(choices: T[], preferred: number | undefined,
  preview?: (n: number) => Message): T[] {
  if (!choices.some(o => o.mode === 'breach') &&
      choices.filter(o => typeof o.mode === 'number').length < minAmountChoices) return choices
  for (const o of choices) {
    const value = o.mode
    if (typeof value !== 'number' || (!preview && value !== preferred)) continue
    o.amountOffer = { ...o.amountOffer, value, preferred: value === preferred, ...(preview && { preview: preview(value) }) }
  }
  return choices
}
