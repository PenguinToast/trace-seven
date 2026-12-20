import { createHash } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { mediaEntries } from '../server/mediaManifest.ts'

// The release carries a disk lookup for fallback URLs and a pin for the
// exact CI manifest. Only offline images need lengths and reverse lookups.
const dir = process.argv[2]
const raw = readFileSync(join(dir, 'media-manifest.json'))
const db = new DatabaseSync(join(dir, 'media-redirects.sqlite'))
try {
  db.exec('BEGIN; CREATE TABLE redirects (path TEXT PRIMARY KEY, digest BLOB NOT NULL) WITHOUT ROWID')
  const insert = db.prepare('INSERT INTO redirects VALUES (?, ?)')
  for (const { path, sha256 } of mediaEntries(raw.toString('utf8'))) {
    if (path.startsWith('/static/')) throw Error('Reserved media path: ' + path)
    insert.run(path, Buffer.from(sha256, 'hex'))
  }
  db.exec('COMMIT')
} finally {
  db.close()
}
writeFileSync(join(dir, 'media-manifest.sha256'), createHash('sha256').update(raw).digest('hex') + '\n')
