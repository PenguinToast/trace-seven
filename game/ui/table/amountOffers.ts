import type { Action, View } from '../../types.ts'
import { minAmountChoices } from '../../engine/amounts.ts'
import { joinMessages, msg, named, opaque } from '../../engine/messages.ts'

// Numeric modes can also represent subroutines or list positions. Keep
// those menus (and decisions with their own controls) out of the stepper.
export function amountOffers(v: View, actions: Action[]) {
  if (v.phase !== 'choice' || v.traceBid || v.psiBid || v.funding || v.effectChoices || v.incomingDamage ||
    actions.length !== v.actions.length) return
  const options: { amount: number; action: Action }[] = []
  const alternatives: Action[] = []
  for (const action of actions) {
    if (action.kind !== 'choice' || (action.pickPurpose && !['recoverAgenda', 'removeTags'].includes(action.pickPurpose)) ||
      action.subEffect || action.card ||
      action.trigger || action.access || action.terms) return
    const message = action.labelMessage
    if (action.mode === 'breach' || action.mode === 'decline' || message?.key === 'Decline' || message?.key === 'Breach HQ') {
      alternatives.push(action)
      continue
    }
    const amount = action.amountOffer?.value ?? action.mode
    if (typeof amount !== 'number' || amount < 0 || !Number.isSafeInteger(amount) || !message ||
      (amount > 0 && !message.args && !action.amountOffer)) return
    options.push({ amount, action })
  }
  const replaces = alternatives.some(a => a.mode === 'breach' || a.labelMessage?.key === 'Breach HQ') ||
    options.some(o => o.action.amountOffer?.replaces)
  if (!options.length || (!replaces && options.length < minAmountChoices && !options.some(o => o.action.amountOffer))) return
  options.sort((a, b) => a.amount - b.amount)
  // Build once per menu. Dragging and typing need only one lookup, even
  // if the player has hundreds of legal bids. Action keys are strings.
  const indices = new Map<string | number, number>()
  let discount = 0, hole: number | undefined
  const min = options[0].amount
  const singleGap = options[options.length - 1].amount - min === options.length
  for (const [i, { amount, action }] of options.entries()) {
    if (indices.has(amount)) return
    indices.set(amount, i)
    indices.set(action.key, i)
    if (singleGap && amount > min + i) hole ??= amount - 1
    discount = Math.max(discount, amount - (action.amountOffer?.pay ?? amount))
  }

  // Suggestions belong to the ability and can only point at offered keys.
  // With no suggestion, take the largest free X or the lowest positive
  // amount. A secret wager needs a deliberate choice, including zero.
  const deliberate = options.some(o => o.action.amountOffer?.deliberate)
  const preferred = options.find(o => o.action.amountOffer?.preferred)
  const free = options.findLast(o => o.amount > 0 && o.action.amountOffer?.pay === 0)
  const initial = deliberate ? undefined :
    (preferred ?? free ?? options.find(o => o.amount > 0) ?? options[0]).action.key
  function heading(n?: number) {
    if (replaces) return msg('Instead of breaching')
    return options[n === undefined ? 0 : indices.get(n) ?? -1]?.action.amountOffer?.heading
  }
  function caption(n: number, action: Action) {
    const label = action.labelMessage!
    if (action.amountOffer?.preview) return action.amountOffer.preview
    if (action.amountOffer?.pay !== undefined)
      return joinMessages([msg('{0}', opaque('X = ' + n)), msg('Pay {0}₡', action.amountOffer.pay)])
    if (v.promptMessage?.key === 'spend how many credits?' ||
      (label.key === '{0}' && label.args?.[0] === n + '₡')) return msg('Pay {0}₡', n)
    if (label.key === '{0}') return named('Choose {amount}', { amount: n })
  }
  return { options, alternatives, replaces, initial, indices, discount, hole, heading, caption }
}
