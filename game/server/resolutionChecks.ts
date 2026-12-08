import type { Activity, Position } from '../engine/effects.ts'
import type { Allocation } from '../engine/payments.ts'
import { expect, type Data } from './positionSchema.ts'

// Look through the direct child only. For instance, an install by A Teia
// inside an install reaction can never count as another direct install.
function mechanic(a?: Activity) {
  return a && 'mechanic' in a.owner ? a.owner.mechanic : undefined
}
export function checkAllocation({ active, choice, selection }: Position) {
  if (choice.choose !== 'funding-source') return
  const { payment, assigned, advance } = selection as Allocation
  const { side, target, purpose, amount } = payment
  const owner = active.at(-1)
  const state = owner?.state as Data | undefined
  const installing = mechanic(owner) === 'installation' && state?.cost === 'credits'
  const playing = mechanic(owner) === 'play' && state?.playing === 'credits'
  expect(Number.isSafeInteger(amount) && amount > 0 && assigned.every(a => a.used >= 0) &&
    assigned.reduce((n, a) => n + a.used, 0) < amount, 'outstanding payment')
  if (installing || purpose === 'install')
    expect(installing && purpose === 'install' && target === state!.p && side === target?.owner &&
      (side === 'corp' || state!.fee === amount), 'installation payment')
  if (playing || purpose === 'play')
    expect(playing && purpose === 'play' && target === state!.p && side === target?.owner, 'play payment')
  if (advance || purpose === 'advance')
    expect(advance && purpose === 'advance' && side === 'corp' && amount === 1 && target, 'advancement payment')
}
