import type { Action, View } from '../../types.ts'
import { joinMessages, msg, named, opaque } from '../../engine/messages.ts'

// Numeric modes can also represent subroutines or list positions. Keep
// those menus (and decisions with their own controls) out of the stepper.
export function amountOffers(v: View, actions: Action[]) {
  if (v.phase !== 'choice' || v.traceBid || v.psiBid || v.funding || v.effectChoices || v.incomingDamage ||
    actions.length !== v.actions.length) return
  const source = v.focus?.id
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
    source === 'diversion_of_funds'
  if (!options.length || (!replaces && options.length < 5 && !options[0].action.amountOffer)) return
  const initial = options[0].action.key
  options.sort((a, b) => a.amount - b.amount)
  if (options.some((o, i) => o.amount === options[i - 1]?.amount)) return
  function caption(n: number, action: Action) {
    const label = action.labelMessage!
    if (action.amountOffer?.pay !== undefined)
      return joinMessages([msg('{0}', opaque('X = ' + n)), msg('Pay {0}₡', action.amountOffer.pay)])
    if (source === 'wanton_destruction') {
      const count = Math.min(n, v.corp.hand.length)
      return count ? msg('{0}[click] · Trash {1} at random', n, count)
        : joinMessages([msg('{0}', opaque(n + '[click]')), msg('Trash {0} from HQ', 0)])
    }
    if (source === 'power_shutdown') return msg('Trash {0} from R&D', n)
    const loss = () => named('Corp loses {credits}', { credits: opaque(Math.min(v.corp.credits, n) + '₡') })
    if (source === 'diversion_of_funds') return joinMessages([loss(), msg('Gain {0}₡', n)])
    if (source === 'account_siphon') return joinMessages([loss(), label])
    if (source === 'vamp') return n ? joinMessages([msg('Pay {0}₡', n), loss(), msg('Take 1 tag')]) : msg('Pay {0}₡', 0)
    if (source === 'brain_rewiring' || source === 'push_your_luck' ||
      v.promptMessage?.key === 'spend how many credits?' ||
      (label.key === '{0}' && label.args?.[0] === n + '₡')) return msg('Pay {0}₡', n)
    if (label.key === '{0}') return named('Choose {amount}', { amount: n })
  }
  return { options, alternatives, replaces, initial, caption }
}
