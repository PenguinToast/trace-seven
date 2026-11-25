import { DatabaseSync } from 'node:sqlite'
import { pathToFileURL } from 'node:url'
import { isDeepStrictEqual } from 'node:util'
import { openStorage } from './server/storage.ts'

const layout = {
  rooms: 'id,data',
  matches: 'id,c,r,data',
  steps: 'id,rev,parent,side,key,frame',
  decisions: 'id,rev,turn,phase,label,memory',
  receipts: 'owner,id,hash,result',
}

// Read one consistent snapshot (including WAL). Import original serialized
// text and compressed frames without decoding them. No merge or overwrite.
export async function importSqlite(path: string, url = process.env.DATABASE_URL) {
  const source = new DatabaseSync(path, { readOnly: true })
  try {
    source.exec('BEGIN')
    if (source.prepare('PRAGMA integrity_check').get()?.integrity_check !== 'ok')
      throw Error('Source database failed its integrity check')
    const db = await openStorage(url)
    try {
      await db.query('BEGIN')
      const counts: Record<string, number> = {}
      const tables = Object.keys(layout)
      if ((await db.query("SELECT to_regclass('accounts') AS name")).rows[0].name) tables.push('accounts')
      for (const table of tables) {
        if ((await db.query('SELECT 1 FROM ' + table + ' LIMIT 1')).rowCount)
          throw Error('Refusing to import into a nonempty game database')
      }
      for (const [table, columns] of Object.entries(layout)) {
        counts[table] = 0
        // Saves predating rewind have steps but no decision index.
        if (
          table === 'decisions' &&
          !source.prepare("SELECT 1 FROM sqlite_master WHERE name='decisions'").get()
        )
          continue
        const fields = columns.split(',')
        const batch: unknown[][] = []
        async function flush() {
          if (!batch.length) return
          let p = 0
          const values = batch.map((row) => '(' + row.map(() => '$' + ++p).join(',') + ')').join(',')
          const result = await db.query({
            text: 'INSERT INTO ' + table + ' (' + columns + ') VALUES ' + values + ' RETURNING ' + columns,
            values: batch.flat(),
            rowMode: 'array',
          })
          const key = (row: unknown[]) =>
            JSON.stringify(row.slice(0, table === 'rooms' || table === 'matches' ? 1 : 2))
          const expected = new Map(batch.map((r) => [key(r), r]))
          for (const row of result.rows) {
            if (!isDeepStrictEqual(row, expected.get(key(row))))
              throw Error('Import verification failed for ' + table)
            expected.delete(key(row))
          }
          if (expected.size) throw Error('Incomplete import of ' + table)
          counts[table] += batch.length
          batch.length = 0
        }
        for (const row of source.prepare('SELECT ' + columns + ' FROM ' + table).iterate()) {
          batch.push(
            fields.map((k) => {
              const value = row[k]
              return value instanceof Uint8Array ? Buffer.from(value) : value
            }),
          )
          if (batch.length >= 64) await flush()
        }
        await flush()
      }
      await db.query('COMMIT')
      return counts
    } catch (error) {
      await db.query('ROLLBACK')
      throw error
    } finally {
      await db.end()
    }
  } finally {
    source.close()
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  if (!process.argv[2]) throw Error('Supply the path to the stopped game’s SQLite database.')
  console.log('Imported and verified', await importSqlite(process.argv[2]))
}
