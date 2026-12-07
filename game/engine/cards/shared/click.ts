import { english, labeled, msg, type Message } from '../../messages.ts'
import type { Definition, Effect, Game, Piece } from '../../api.ts'

type Condition = (g: Game, p: Piece) => boolean

// Only a sole click cost can be paid directly from the board. An ability
// with an extra cost or another mode still spends a click in the same way.
export function click(
  label: string, badge: Message, effect: Effect, allowed?: Condition,
  { markUsed, additionalCost, dynamic }: {
    markUsed?: boolean
    additionalCost?: boolean
    dynamic?: 'resource-action'
  } = {},
): NonNullable<Definition['abilities']> {
  return (g, p, side, phase) => {
    if (phase !== 'action' || side !== p.owner || g[side].clicks <= 0 || (allowed && !allowed(g, p))) return []
    return [{
      kind: 'ability',
      ...labeled(msg(label)),
      pickVerb: english(badge), pickVerbMessage: badge,
      ...(!additionalCost && { singleClick: true as const }),
      ...(dynamic && { dynamic }),
      ...(effect.runTargets && { runTargets: effect.runTargets(g, 1) }),
      exec: function* () {
        g.spendClicks(side, 1, p)
        if (markUsed) p.marks.used = g.serial
        yield* effect(g, p)
      },
    }]
  }
}
