import type { Activity, Position } from '../engine/effects.ts'
import type { Match } from '../engine.ts'
import { directReactionEvent } from '../engine/reactions.ts'
import type { Allocation } from '../engine/payments.ts'
import { expect, type Data } from './positionSchema.ts'

// Look through the direct child only. For instance, an install by A Teia
// inside an install reaction can never count as another direct install.
function mechanic(a?: Activity) {
  return a && 'mechanic' in a.owner ? a.owner.mechanic : undefined
}
function checkInstalls(game: Match, position: Position) {
  const { active, choice, selection } = position
  const action = game.actionInProgress
  const hr = 'humanoid_resources'
  const source = action?.kind.startsWith('ability:') && action.target?.id === hr ? action.target : undefined
  const first = active[0]?.owner
  if (source) {
    // The operation is the last part of the ability and owns its own costs.
    const leaf = !first && (choice.card === hr || choice.choose === 'variable-cost')
    expect(leaf || first && ('card' in first ? first.card === hr : first.mechanic === 'play'),
      'Humanoid Resources action')
  }
  if (choice.card === hr)
    expect((selection as Data).p?.id === hr && (!source || (selection as Data).p === source), 'Humanoid Resources source')
  for (const [index, { owner, state }] of active.entries()) {
    const child = active[index + 1]
    const s = state as Data
    if ('mechanic' in owner) {
      if (owner.mechanic === 'play' && s.playing === 'ability' && s.p.id === 'mitosis')
        expect(child && 'card' in child.owner && child.owner.card === 'mitosis' && (child.state as Data).p === s.p,
          'Mitosis operation')
      continue
    }
    if (owner.card !== hr && owner.card !== 'mitosis') continue
    const event = directReactionEvent(child, position)
    const placed = event === 'install' || (!child && choice.choose === 'include-in-breach')
    const installing = mechanic(child) === 'installation' || (!child &&
      ['install-destination', 'install-replacement', 'divide-install-discount'].includes(choice.choose))
    if (owner.card === hr) {
      expect(s.p.id === hr && (!source || index === 0 && s.p === source), 'Humanoid Resources source')
      if ('cost' in s) expect(event === 'trash', 'Humanoid Resources trash cost')
      else if ('creditsGained' in s)
        expect(mechanic(child) === 'draw' && (child.state as Data).side === 'corp' || event === 'draw',
          'Humanoid Resources draw')
      else expect(placed ? s.installations > 0 : installing && s.installations < 2, 'direct install count')
    } else {
      const choosing = !child && choice.card === 'mitosis' && choice.choose === 'install-card'
      expect(s.p.id === 'mitosis' && (placed ? s.installed !== null :
        s.installed === null && (installing || choosing && s.targets === (selection as Data).targets)),
        'Mitosis installation')
    }
  }
}

function checkAllocation({ active, choice, selection }: Position) {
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

export function checkRelationships(game: Match, position: Position) {
  checkInstalls(game, position)
  checkAllocation(position)
}
