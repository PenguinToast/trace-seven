import { runIce } from '../../decisionLabels.ts'
import { msg } from '../../engine/messages.ts'
import type { Action, Face, View } from '../../types.ts'

// Keep the exact offered key. The local quote only makes the complementary
// set selectable alongside other breakers. It is never sent as a break plan.
export function exceptionQuotes(v: View, actions: Action[]) {
  if (!actions.some(a => a.exceptSub !== undefined)) return actions
  const ice = runIce(v)
  if (!ice?.subs) return actions
  const live = ice.subs.flatMap((s, i) => s.broken || s.fired ? [] : [i])
  const firstSpent = new Map<string, number>()
  for (const { card, exceptSub: i } of actions) {
    if (card && i !== undefined && (ice.subs[i]?.broken || ice.subs[i]?.fired))
      firstSpent.set(card, Math.min(i, firstSpent.get(card) ?? i))
  }
  return actions.map((a): Action => {
    if (a.exceptSub === undefined || !ice.subs?.[a.exceptSub] || !a.card) return a
    const eligible = live.filter(i => i !== a.exceptSub)
    if (!eligible.length) return a
    // Leaving any broken row alone means breaking all remaining rows.
    // The card's own picker still offers each distinct exception.
    if (eligible.length === live.length && firstSpent.get(a.card) !== a.exceptSub) return a
    return { ...a, breakQuote: { ice: ice.uid, eligible, max: eligible.length, per: eligible.length,
      fixedBatch: true, price: 0, boost: 0, trashSelf: true, otherCostMessage: a.terms?.cost ?? msg('Trash') } }
  })
}

// Firing can target another piece of ice, even one in Archives.
// Only order choices refer to the live encounter. Keep all its rows
// in place while the remaining choices shrink.
export function firingChoices(ice: Face | undefined, actions: Action[]) {
  if (!actions.length) return
  if (ice?.subs && actions.every(a => a.orderSub !== undefined && ice.subs![a.orderSub])) {
    const byIndex = new Map(actions.map(a => [a.orderSub!, a]))
    return ice.subs.map((sub, index) => ({ index, sub, action: byIndex.get(index) }))
  }
  if (!actions.every(a => a.pickPurpose === 'fireSub')) return
  const rows = actions.flatMap(action => {
    if (typeof action.mode !== 'number') return []
    const { label, labelMessage } = action
    return [{ index: action.mode, action, sub: { label, labelMessage, broken: false, fired: false } }]
  })
  return rows.length ? rows : undefined
}

// Incomplete menus, mixed choices and old replays use ordinary controls.
export function breakPrevention(ice: Face | undefined, actions: Action[]) {
  if (!ice?.id || !ice.subs || !actions.length) return
  const skip = actions.filter(a => a.protectSub === undefined)
  if (skip.length !== 1 || skip[0].kind !== 'choice' || skip[0].terms) return
  const offers = actions.filter(a => a.protectSub !== undefined)
  if (!offers.length || !offers.every(a => a.kind === 'choice' && ice.subs![a.protectSub!] && a.terms?.cost)) return
  return { ice, offers, skip: skip[0] }
}
