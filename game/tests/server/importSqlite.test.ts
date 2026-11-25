import { test } from 'node:test'
import assert from 'node:assert/strict'
import { DatabaseSync } from 'node:sqlite'
import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { deflateSync } from 'node:zlib'
import { importSqlite } from '../../importSqlite.ts'
import { testDB } from './testServer.ts'

test('import preserves original deal order and frames, and never leaves half a match or overwrites a seat', async (t) => {
  const { db, url } = await testDB(t)
  const dir = await mkdtemp(join(tmpdir(), 'netrunner-import-'))
  const path = join(dir, 'game.sqlite')
  const src = new DatabaseSync(path)
  t.after(async () => {
    src.close()
    await rm(dir, { recursive: true })
  })
  src.exec(`
    PRAGMA journal_mode=WAL;
    CREATE TABLE rooms(id,data);
    CREATE TABLE matches(id,c,r,data);
    CREATE TABLE steps(id,rev,parent,side,key,frame);
  `)
  const data = '{"deck":{"whitespace":2,"palisade":3,"hedge_fund":2}}'
  const frame = deflateSync(Buffer.from(data))
  src.prepare('INSERT INTO matches VALUES(?,?,?,?)').run('m', 'guest', 'AI', data)
  src.prepare('INSERT INTO steps VALUES(?,?,?,?,?,?)').run('m', 0, -1, null, null, frame)
  await assert.rejects(importSqlite(path, url), /receipts/)
  assert.equal((await db.query('SELECT * FROM matches')).rowCount, 0)
  src.exec('CREATE TABLE receipts(owner,id,hash,result)')
  await importSqlite(path, url)
  const match = (await db.query('SELECT * FROM matches')).rows[0]
  assert.equal(match.data, data)
  assert.equal(match.c, 'guest')
  assert.deepEqual((await db.query('SELECT frame FROM steps')).rows[0].frame, frame)
  await assert.rejects(importSqlite(path, url), /nonempty/)
})
