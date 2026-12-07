import assert from 'node:assert/strict'
import { deflateSync } from 'node:zlib'
import { compactFrame } from '../../engine/recordedMessages.ts'
import type { Frame } from '../../types.ts'
import { version } from '../../version.ts'
import type { Client } from 'pg'
import { decode } from '../../server/recording.ts'

export function encode(frame: Frame, menu: string[], digest?: string, build = version) {
  return deflateSync(JSON.stringify({ formatVersion: 2, frame: compactFrame(frame), menu, digest, build }), { level: 6 })
}

// Capture the old writer's independent snapshot while this is still the
// pending position. Once played, its menu is absent from current archives.
export async function storeV2Head(db: Client, match: string, rev: number) {
  const { rows: [row] } = await db.query('SELECT frame FROM steps WHERE id=$1 AND rev=$2', [match, rev])
  const { frame, menu, digest, build } = decode(row)
  assert.ok(menu)
  await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [match, rev, encode(frame, menu, digest, build)])
}
