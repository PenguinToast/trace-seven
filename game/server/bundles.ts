import { createHash } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import type pg from 'pg'
import { releaseNumber } from '../version.ts'

export const bundleSchema = `
CREATE TABLE release_bundles (
  path text NOT NULL CHECK (path IN ('/game.js', '/game.css')),
  hash text NOT NULL CHECK (hash ~ '^[0-9a-f]{64}$'),
  body bytea NOT NULL,
  last_release bigint NOT NULL CHECK (last_release >= 0),
  PRIMARY KEY (path, hash)
);
`

const digest = (body: Buffer) => createHash('sha256').update(body).digest('hex')
const paths = ['/game.js', '/game.css']

// Init runs as the schema owner before the new replica advertises readiness.
// Serialize publishers so an older init cannot evict a newer bundle on retry.
export async function publishBundles(db: pg.Client, release = releaseNumber,
  read = (path: string) => readFile(new URL('../public' + path, import.meta.url))) {
  const bundles = await Promise.all(paths.map(async path => ({ path, body: await read(path) })))
  await db.query('BEGIN')
  try {
    await db.query("SELECT pg_advisory_xact_lock(hashtext('netrunner-bundles'), hashtext(current_schema()))")
    for (const { path, body } of bundles) {
      await db.query(`
        INSERT INTO release_bundles(path, hash, body, last_release) VALUES ($1,$2,$3,$4)
        ON CONFLICT (path,hash) DO UPDATE SET last_release = excluded.last_release
         WHERE release_bundles.last_release < excluded.last_release`, [path, digest(body), body, release])
      await db.query(`
        DELETE FROM release_bundles WHERE path=$1 AND hash IN (
          SELECT hash FROM release_bundles WHERE path=$1 ORDER BY last_release DESC, hash OFFSET 8
        )`, [path])
    }
    await db.query('COMMIT')
  } catch (error) {
    await db.query('ROLLBACK')
    throw error
  }
}

export type FindBundle = (path: string, hash: string) => Promise<Buffer | undefined>

export function archivedBundles(db: pg.Pool | pg.Client): FindBundle {
  // A handoff usually asks for the same adjacent version repeatedly.
  const recent = new Map<string, { hash: string; body: Buffer }>()
  return async (path, hash) => {
    const cached = recent.get(path)
    if (cached?.hash === hash) return cached.body
    const { rows } = await db.query<{ body: Buffer }>('SELECT body FROM release_bundles WHERE path=$1 AND hash=$2', [path, hash])
    const body = rows[0]?.body
    if (body) {
      if (digest(body) !== hash) throw Error('Stored bundle differs from its fingerprint')
      recent.set(path, { hash, body })
    }
    return body
  }
}
