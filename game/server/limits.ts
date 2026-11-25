import type { Client } from 'pg'
import { publicOrigin } from './network.ts'
import { check } from './validation.ts'

// Run under the game writer's lock, including on rematches. Caps are for
// a small public instance. Never delete a recording to free a slot.
export function limits(db: Client) {
  let nextSizeCheck = 0
  let full = false
  const limit = Number(process.env.GAME_STORAGE_MIB ?? 4096)
  if (!Number.isSafeInteger(limit) || limit <= 0) throw Error('Invalid GAME_STORAGE_MIB')
  async function write() {
    if (!publicOrigin) return
    if (performance.now() >= nextSizeCheck) {
      const { rows } = await db.query('SELECT pg_database_size(current_database()) AS bytes')
      full = Number(rows[0].bytes) >= limit * 1024 * 1024
      nextSizeCheck = performance.now() + 15000
    }
    check(!full, 'Game storage is full. Contact the operator.')
  }
  async function start(...owners: string[]) {
    if (!publicOrigin) return
    for (const owner of owners) {
      const { rows } = await db.query(
        `SELECT count(*) AS total, count(*) FILTER (WHERE data::json->>'winner' IS NULL) AS active
         FROM matches WHERE c=$1 OR r=$1`,
        [owner],
      )
      check(Number(rows[0].active) < 16, 'A player has 16 open matches. Finish or concede one first.')
      check(
        Number(rows[0].total) < 500,
        'A player has reached the match storage limit. Contact the operator.',
      )
    }
  }
  async function table(owners: string[], joining = false) {
    if (!publicOrigin) return
    const { rows } = await db.query(
      `SELECT data::json#>>'{seats,corp,owner}' AS c, data::json#>>'{seats,runner,owner}' AS r
       FROM rooms WHERE data::json->>'match' IS NULL`,
    )
    check(joining || rows.length < 128, 'All tables are in use. Try again later.')
    for (const owner of owners)
      check(
        rows.filter((r) => r.c === owner || r.r === owner).length < 4,
        'Leave an open table before taking another seat.',
      )
  }
  function revision(rev: number) {
    check(!publicOrigin || rev < 4000, 'This match has reached its recording limit. You can still concede.')
  }
  return { write, start, table, revision }
}
