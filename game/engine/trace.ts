import { registry, type Flow, type Game, type Piece } from './api.ts'
import { mechanic } from './effects.ts'

// A source can have several traces, including two with the same base.
// The stakes stay fixed even when the Runner encounters a copied subroutine.
export type TraceOrigin = { print: string; arrow: number } | { print: string }
export type TraceResult = { origin: TraceOrigin; margin: number; bonus?: true }
export type TraceSource = { g: Game; p: Piece; origin: TraceOrigin }

export function traceRule(origin: TraceOrigin) {
  const rule = registry[origin.print]?.traces?.['arrow' in origin ? origin.arrow : 'play']
  if (!rule) throw Error('Missing printed trace')
  return rule
}

const traceBonus = mechanic('trace-bonus', ({ g, p, origin }: TraceSource) =>
  traceRule(origin).success(g, p), (child, { p, origin }) => traceRule(origin).success.during?.(child, p) ?? child.ability)

export function* traceSuccess({ g, p, origin, margin, bonus }: TraceSource & TraceResult): Flow {
  const rule = traceRule(origin)
  if (rule.margin) g.flags.traceMargin = margin
  if (bonus) return yield* traceBonus.resolve({ g, p, origin }, rule.success(g, p))
  return yield* rule.success(g, p)
}
