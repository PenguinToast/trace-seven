import { english, type Message } from '../../messages.ts'
import { abilityOffer, type ActionTerms, type OfferLabel } from '../../actionTerms.ts'
import { actionAbility } from '../../api.ts'
import type { Definition, Effect, Game, Piece } from '../../api.ts'

type Condition = (g: Game, p: Piece) => boolean
type Preview = ((g: Game, p: Piece) => OfferLabel) & { printedTerms?: ActionTerms }
export type ClickLabel = OfferLabel | Preview

// Use the printed terms when a live quote depends on a target or balance.
export const previewTerms = (printedTerms: ActionTerms, quote: Preview) => Object.assign(quote, { printedTerms })

export function printedAction(label: ClickLabel, clicks: number, payment?: Message) {
  if (!clicks) return { clicks }
  const printed = typeof label === 'function' ? label.printedTerms : label
  // An unstructured label can describe the entire payment or just the pick verb.
  if (!printed || typeof printed === 'string' || !('terms' in printed || 'effect' in printed)) return { clicks }
  const { cost, effect, detail } = abilityOffer(printed, clicks, payment).terms!
  return { clicks, label: effect, help: [cost, detail].filter(line => line !== undefined) }
}

// Only a sole click cost can be paid directly from the board. An ability
// with an extra cost or another mode still spends a click in the same way.
export function click(
  label: ClickLabel, badge: Message | undefined, effect: Effect, allowed?: Condition,
  { markUsed, additionalCost, dynamic }: {
    markUsed?: boolean
    additionalCost?: boolean
    dynamic?: 'resource-action'
  } = {},
): NonNullable<Definition['abilities']> {
  return actionAbility((g, p, side, phase) => {
    if (phase !== 'action' || side !== p.owner || g[side].clicks <= 0 || (allowed && !allowed(g, p))) return []
    const offer = abilityOffer(typeof label === 'function' ? label(g, p) : label, 1)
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
  }, printedAction(label, 1))
}
