import { english, type Message } from '../../messages.ts'
import { abilityDisplay, type AbilityLabel } from './abilityDisplay.ts'
import { activated, type Requirement } from '../../activated.ts'
import type { Definition, Effect } from '../../api.ts'

// Only a sole click cost can be paid directly from the board. An ability
// with an extra cost or another mode still spends a click in the same way.
export function click(
  label: AbilityLabel, badge: Message | undefined, effect: Effect, need?: Requirement,
  { markUsed, additionalCost, dynamic }: {
    markUsed?: boolean
    additionalCost?: boolean
    dynamic?: 'resource-action'
  } = {},
): NonNullable<Definition['abilities']> {
  const display = abilityDisplay(label, 1)
  return activated({ ...display.action, need }, (g, p, side) => {
    const offer = display.offer(g, p)
    const verb = badge ?? offer.terms?.effect ?? offer.labelMessage
    return [{
      kind: 'ability',
      ...offer,
      pickVerb: english(verb), pickVerbMessage: verb,
      ...(!additionalCost && { singleClick: true as const }),
      ...(dynamic && { dynamic }),
      ...(effect.runTargets && { runTargets: effect.runTargets(g, 1) }),
      exec: function* () {
        g.spendClicks(side, 1, p)
        if (markUsed) p.marks.used = g.serial
        yield* effect(g, p)
      },
    }]
  })
}
