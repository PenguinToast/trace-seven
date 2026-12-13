import assert from 'node:assert/strict'
import test from 'node:test'
import { readReceipt, writeReceipt } from '../../server/receipts.ts'
import { gameSchema } from '../../server/schema.ts'
import { testDB } from './testServer.ts'

test('receipt eviction keeps the newest retries per owner and bounds cleanup of an old backlog', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  await db.query(`INSERT INTO receipts(owner,id,hash,result,created_at)
    SELECT 'player', n::text, 'hash', '{}', now() - n * interval '1 second' FROM generate_series(1,1026) n
    UNION ALL SELECT 'other', '1', 'hash', '{}', now() - interval '30 minutes'`)

  async function append(id: string) {
    await db.query('BEGIN')
    assert.equal(await readReceipt(db, 'player', id), undefined)
    await writeReceipt(db, 'player', id, 'hash', { id })
    await db.query('COMMIT')
  }

  await append('first')
  const count = await db.query("SELECT count(*)::int AS n FROM receipts WHERE owner='player'")
  assert.equal(count.rows[0].n, 1026 - 512 + 1)
  await append('second')
  const { rows } = await db.query("SELECT id FROM receipts WHERE owner='player'")
  const retained = Array.from({ length: 510 }, (_, i) => String(i + 1))
  assert.deepEqual(new Set(rows.map(row => row.id)), new Set([...retained, 'first', 'second']))
  assert.equal((await db.query("SELECT 1 FROM receipts WHERE owner='other'")).rowCount, 1)
})
