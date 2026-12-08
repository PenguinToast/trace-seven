import type { PlaybackMove } from '../engine/playbackMove.ts'
import type { EngineImage } from './engineState.ts'
import { check, isRecord } from './validation.ts'

type Bid = Extract<PlaybackMove, { kind: 'bid' }>

// The move owns its amount. A still-open contest can refer to that same
// amount in the private delta, even if funding interrupted settlement.
// Only this writer knows which game entity holds the commitment.
export function linkBid(image: EngineImage, { actor, contest, credits }: Bid) {
  const { root, resolution } = image
  const ref = { $bid: actor }
  if (contest === 'psi') {
    if (root.sealedBids?.[actor] !== credits) return image
    return { ...image, root: { ...root, sealedBids: { ...root.sealedBids, [actor]: ref } } }
  }
  const { choice, selection, active } = resolution
  if (choice.choose === 'bid' && choice.contest === 'trace' && selection?.[actor] === credits)
    return { ...image, resolution: { ...resolution, selection: { ...selection, [actor]: ref } } }
  const trace = active?.findLast(owner => 'mechanic' in owner && owner.mechanic === 'trace')
  if (!active || !trace || trace.progress?.[actor] !== credits) return image
  const payment = { ...trace, progress: { ...trace.progress, [actor]: ref } }
  return { ...image, resolution: { ...resolution, active: active.map(owner => owner === trace ? payment : owner) } }
}

// Resolve a row-local reference before applying the delta or verifying
// the position hash. This operates only on freshly decoded private data.
export function expandBid(delta: unknown, { actor, credits }: Bid) {
  if (!isRecord(delta)) return
  let found = false
  function visit(change: unknown) {
    if (!change || typeof change !== 'object') return
    for (const [key, value] of Object.entries(change)) {
      if (isRecord(value) && Object.hasOwn(value, '$bid')) {
        check(!found && value.$bid === actor && Object.keys(value).length === 1, 'This recording is incomplete.')
        found = true
        Reflect.set(change, key, credits)
      } else visit(value)
    }
  }
  visit(delta.engine)
}
