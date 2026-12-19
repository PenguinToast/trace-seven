import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { deflateSync } from 'node:zlib'
import type { Client } from 'pg'
import { stateDelta } from '../../engine/stateDelta.ts'
import { archiveStep, expandArchive, readArchiveBase, readStored, verifyPosition, type ArchiveBase, type Archived } from '../../server/boardStorage.ts'
import type { ResolutionState } from '../../engine/restore/obligations.ts'
import type { Match } from '../../server/model.ts'
import { restorePosition, type Step } from '../../server/recording.ts'
import type { Frame, View } from '../../types.ts'

// Rewinding reproduces the exact offer, with fresh credentials for this branch.
export function assertFreshOffer(actual: View, previous: View) {
  const expected = structuredClone(previous)
  const menus = (v: View) => [v.actions, v.responses, v.nextActions, v.prepare?.actions]
  const current = menus(actual)
  menus(expected).forEach((menu, n) => menu?.forEach((a, i) => {
    const key = current[n]![i].key
    assert.notEqual(key, a.key)
    if (expected.pause?.key === a.key) expected.pause.key = key
    if (expected.prepared === a.key) expected.prepared = key
    a.key = key
  }))
  assert.deepEqual(actual, expected)
}

// Produce the fingerprint an earlier build would have written for a
// different offer while preserving the actual position and its parent.
export async function earlierOffer(db: Client, match: Match, edit: (frame: Frame) => void) {
  const { id, head } = match
  const { rows: [row] } = await db.query<Step>('SELECT * FROM steps WHERE id=$1 AND rev=$2', [id, head])
  const previous = head ? await readArchiveBase(db, id, row.parent) : undefined
  const saved = readStored(row.frame)
  const game = restorePosition(expandArchive(saved, head, previous), match)
  const frame = game.frame(!!match.room)
  edit(frame)
  const { bytes } = archiveStep({ frame, build: 'earlier-engine', menu: game.menu(), caption: saved.caption },
    saved.playback, head, previous, game)
  await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [id, head, bytes])
}

// Simulate a historical writer with a rule error. Preserve the real offer
// and give the changed row a valid checksum so only domain checks catch it.
export function withHistoricalResolution(
  step: Pick<Step, 'rev' | 'frame'>, prior: ArchiveBase | undefined, change: (resolution: ResolutionState) => void,
) {
  return withSavedPosition(step, prior, state => change(state.engine!.resolution))
}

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
