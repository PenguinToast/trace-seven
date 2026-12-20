import type { Action, View } from '../../types.ts'

// Each offered mask names the group containing the first printed effect.
// Its complement is the same split with the group names exchanged.
export function splitOffers(view: View, actions: Action[]) {
  const effects = view.splitEffects
  if (!effects || view.phase !== 'choice' || actions.length !== view.actions.length ||
      effects.length < 2 || effects.length > 30) return
  const all = 2 ** effects.length - 1
  // Don't replace an older, filtered or incomplete menu with an editor
  // that could display a split the player can't submit.
  if (actions.length !== (all - 1) / 2) return
  const offers = new Map<number, Action>()
  for (const action of actions) {
    const mask = action.splitMask
    if (action.kind !== 'choice' || mask === undefined ||
        !Number.isInteger(mask) || mask < 1 || mask >= all || !(mask & 1) || offers.has(mask)) return
    offers.set(mask, action)
  }
  return {
    effects,
    initial: 2 ** Math.ceil(effects.length / 2) - 1,
    choice(first: number) {
      if (!Number.isInteger(first) || first <= 0 || first >= all) return
      const reversed = !(first & 1)
      const action = offers.get(reversed ? all ^ first : first)!
      return { action, reversed }
    },
  }
}
