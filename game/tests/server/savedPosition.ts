import { createHash } from 'node:crypto'
import { deflateSync } from 'node:zlib'
import { stateDelta } from '../../engine/stateDelta.ts'
import { expandArchive, readStored, verifyPosition, type ArchiveBase, type Archived } from '../../server/boardStorage.ts'
import type { Step } from '../../server/recording.ts'

// Keep the original v3 encoding independent of today's writer and log reader.
export function originalPositionHash(saved: Archived, rev: number, state: ArchiveBase['state']) {
  const { hash, delta, ...header } = saved
  const canonical = JSON.stringify({ ...header, rev, state }, (_key, value) =>
    value && typeof value === 'object' && !Array.isArray(value)
      ? Object.fromEntries(Object.keys(value).sort().map(k => [k, value[k]])) : value)
  return createHash('sha256').update(canonical).digest('base64url')
}

// Model a different writer while retaining the production integrity check.
export function withSavedPosition(
  step: Pick<Step, 'rev' | 'frame'>, prior: ArchiveBase | undefined, change: (state: ArchiveBase['state']) => void,
) {
  const saved = readStored(step.frame)
  const state = structuredClone(expandArchive(saved, step.rev, prior).state)
  change(state)
  saved.hash = originalPositionHash(saved, step.rev, state)
  saved.delta = stateDelta(prior?.state, state)
  const bytes = Buffer.concat([step.frame.subarray(0, 3), deflateSync(JSON.stringify(saved))])
  const changed = readStored(bytes)
  const base = expandArchive(changed, step.rev, prior)
  verifyPosition(base, changed)
  return { bytes, base }
}
