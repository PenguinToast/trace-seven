import type { Decision } from './api.ts'
import type { MovePlan, Side } from '../types.ts'
import { InvalidBreak, InvalidDiscard, InvalidInstall, InvalidPick } from './errors.ts'
import { native } from './native.ts'

type Verdict = 'accept' | 'unavailable' | 'install' | 'keep' | 'approach' | 'order' | 'pick' | 'discard' | 'break'

// Only the shape of a bundle belongs here. Its authenticated options, copy
// IDs, prices and targets are verified against the live offer before payment.
function verdict(d: Decision, side: Side, key: string, plan: MovePlan, control: boolean): Verdict {
  const { reviewPrograms, trashInstalled, breakPlan, fundingPlan, discards, pickKeys, orderKeys,
    passOnApproach, keepTurnPass, reverseGroups } = plan
  const runner = side === 'runner'
  const canReverse = !!d.splitEffects && d.splitGroupA === undefined
  const reverse = reverseGroups === undefined ? undefined : reverseGroups === true && Object.keys(plan).length === 1
  if (native) return native<Verdict>('plan', {
    runner, control, canReverse, canOrder: !!d.turnOrder,
    plan: {
      reverseGroups: reverse, reviewPrograms: reviewPrograms !== undefined,
      trashInstalled: trashInstalled !== undefined, breakPlan: breakPlan !== undefined,
      fundingPlan: fundingPlan !== undefined, discards: discards !== undefined,
      pickKeys: pickKeys === undefined ? undefined : pickKeys[0] === key,
      orderKeys: orderKeys === undefined ? undefined : orderKeys[0] === key,
      passOnApproach: passOnApproach === undefined ? undefined : passOnApproach === true,
      keepTurnPass: keepTurnPass === undefined ? undefined : keepTurnPass === true,
    },
  })
  if (reverse !== undefined && (!reverse || control || !canReverse)) return 'unavailable'
  if (reviewPrograms !== undefined && (!runner || control || trashInstalled || breakPlan || fundingPlan ||
      discards || pickKeys || orderKeys || passOnApproach || keepTurnPass)) return 'install'
  if (keepTurnPass !== undefined && (keepTurnPass !== true || control || passOnApproach || orderKeys ||
      pickKeys || discards || breakPlan || trashInstalled)) return 'keep'
  if (passOnApproach !== undefined && (passOnApproach !== true || control || orderKeys || pickKeys ||
      discards || breakPlan || trashInstalled)) return 'approach'
  if (orderKeys !== undefined && (orderKeys[0] !== key || control || !d.turnOrder ||
      pickKeys !== undefined || discards !== undefined || breakPlan !== undefined || trashInstalled !== undefined)) return 'order'
  if (pickKeys !== undefined && (pickKeys[0] !== key || control ||
      discards !== undefined || breakPlan !== undefined || trashInstalled !== undefined)) return 'pick'
  if (discards !== undefined && (breakPlan !== undefined || trashInstalled !== undefined || control)) return 'discard'
  if (breakPlan !== undefined && (trashInstalled !== undefined || control)) return 'break'
  if (trashInstalled !== undefined && control) return 'install'
  if (fundingPlan !== undefined && (control || trashInstalled !== undefined || breakPlan !== undefined ||
      discards !== undefined || pickKeys !== undefined || orderKeys !== undefined ||
      passOnApproach !== undefined || keepTurnPass !== undefined)) return 'unavailable'
  return 'accept'
}

export function validateMovePlan(d: Decision, side: Side, key: string, plan: MovePlan, control: boolean) {
  // Normal single-button decisions are by far the most common case.
  const { reviewPrograms, trashInstalled, breakPlan, fundingPlan, discards, pickKeys, orderKeys,
    passOnApproach, keepTurnPass, reverseGroups } = plan
  if (reviewPrograms === undefined && trashInstalled === undefined && breakPlan === undefined &&
      fundingPlan === undefined && discards === undefined && pickKeys === undefined && orderKeys === undefined &&
      passOnApproach === undefined && keepTurnPass === undefined && reverseGroups === undefined) return
  switch (verdict(d, side, key, plan, control)) {
    case 'accept': return
    case 'install': throw new InvalidInstall('Invalid install plan')
    case 'keep': throw new InvalidPick('Invalid turn pass')
    case 'approach': throw new InvalidPick('Invalid approach and pass')
    case 'order': throw new InvalidPick('Invalid ability order')
    case 'pick': throw new InvalidPick('Invalid card selection')
    case 'discard': throw new InvalidDiscard('Invalid discard plan')
    case 'break': throw new InvalidBreak('Invalid subroutine selection')
    default: throw new InvalidPick('That action is unavailable')
  }
}
