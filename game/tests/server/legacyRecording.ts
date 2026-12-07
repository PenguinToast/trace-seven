import assert from 'node:assert/strict'
import { deflateSync } from 'node:zlib'
import type { Client } from 'pg'
import { compactFrame } from '../../engine/recordedMessages.ts'
import { matchHistory } from '../../server/history.ts'
import type { Match } from '../../server/model.ts'
import { deal, moveFrom } from '../../server/recording.ts'
import type { Frame } from '../../types.ts'
import { version } from '../../version.ts'

export function encode(frame: Frame, menu: string[], digest?: string, build = version) {
  return deflateSync(JSON.stringify({ formatVersion: 2, frame: compactFrame(frame), menu, digest, build }), { level: 6 })
}

// Recreate the old writer's full private offer independently of the current
// storage codec. An archived board cannot supply the original live controls.
export async function legacyOffer(db: Client, match: string, rev: number) {
  const { rows: [row] } = await db.query('SELECT data FROM matches WHERE id=$1', [match])
  const m: Match = JSON.parse(row.data)
  assert.equal(m.head, rev)
  const game = deal(m)
  for (const { side, key } of (await matchHistory(db).timeline(m)).slice(1)) game.resume(side, moveFrom(key).input)
  return { frame: game.frame(!!m.room), menu: game.menu(), digest: game.recoveryDigest(), build: version }
}

export async function getV2Head(db: Client, match: string, rev: number) {
  const { frame, menu, digest, build } = await legacyOffer(db, match, rev)
  return encode(frame, menu, digest, build)
}

export async function storeV2Head(db: Client, match: string, rev: number) {
  const bytes = await getV2Head(db, match, rev)
  await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [match, rev, bytes])
}
