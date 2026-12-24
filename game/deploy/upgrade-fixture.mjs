// Test fixture for disposable databases initialized by the reference suite.
// Exercise the last managed Rust schema, including the retired write grants.
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'

const read = path => readFileSync(new URL('../rust/database/' + path, import.meta.url), 'utf8')

export function version28(role) {
  if (!/^[a-z_]+$/.test(role)) throw Error('Invalid fixture role')
  const ledger = read('sql/ledger.tsv').trim().split('\n')
  const parts = ['native.sql', 'sql/native_bootstrap.sql', 'sql/native_archives.sql']
  const commands = parts.map((path, index) => {
    const sql = read(path)
    const digest = createHash('sha256').update(sql).digest('hex')
    const version = 26 + index
    const minimum = index === 0 ? 1 : 27
    const mode = index === 1 ? 'offline' : 'online'
    if (ledger[version - 1] !== [version, minimum, mode, '-', digest].join('\t'))
      throw Error('Unexpected migration fixture at ' + version)
    return sql + '\nINSERT INTO netrunner_migrations(version,minimum_runtime,checksum) VALUES (' +
      version + ',' + minimum + ",'" + digest + "');"
  })
  return [
    'BEGIN;', ...commands,
    'GRANT SELECT, INSERT, UPDATE, DELETE ON native_rooms, native_matches, native_steps TO "' + role + '";',
    'GRANT SELECT, INSERT ON native_bootstrap, native_archives TO "' + role + '";',
    "INSERT INTO native_bootstrap(task) VALUES ('rooms');",
    'COMMIT;',
  ].join('\n')
}
