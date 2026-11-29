import type { DamageHit } from '../../types.ts'

// Compare the card's quote with resolved damage, including prevention.
export function damageCalculation({ formula, amount }: DamageHit) {
  if (!formula) return
  const { base, bonus, reason } = formula
  const change = amount - base - bonus
  return base + ' base + ' + bonus + ' from ' + reason +
    (change < 0 ? ' − ' + -change + ' prevented' : change > 0 ? ' + ' + change + ' extra' : '')
}
