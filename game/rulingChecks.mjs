import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdtemp, readdir, readFile, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import outcomes from './tests/rulings/outcomes.json' with { type: 'json' }

const owners = ['formats', 'rules', 'server']
// A local browser refresh can only reuse an audit of this same inventory.
export const rulingInventory = createHash('sha256').update(JSON.stringify(outcomes)).digest('hex')

// The Docker stage mounts only reports from a successful Cargo invocation.
// Locally every full build starts with an empty directory and executes the
// same unit tests. Ignored tests and comments cannot earn coverage.
async function reports() {
  const staged = process.env.TRACE7_STAGED_MEDIA
  const dir = staged ? '/tmp/trace7-rulings' : await mkdtemp(join(tmpdir(), 'trace7-rulings-'))
  try {
    if (!staged) execFileSync('cargo', [
      'test', '--locked', '--manifest-path', 'rust/Cargo.toml',
      ...owners.flatMap(name => ['-p', 'trace7-' + name]), '--lib', '--bin', 'trace7-server',
      '--', '--quiet', '--test-threads=3',
    ], {
      stdio: 'inherit',
      env: { ...process.env, RUST_MIN_STACK: process.env.RUST_MIN_STACK || '8388608', TRACE7_RULINGS_DIR: dir },
    })
    return await Promise.all(owners.map(async owner => {
      const file = await readFile(join(dir, 'trace7-' + owner + '.jsonl'), 'utf8')
      return file.trim().split('\n').map(line => {
        const record = JSON.parse(line)
        assert(record.file.startsWith('rust/' + owner + '/src/'), 'Unexpected ruling owner ' + record.file)
        return record
      })
    }))
  } finally {
    if (!staged) await rm(dir, { recursive: true })
  }
}

// A row can have several independent outcomes. One outcome can also need
// complementary assertions, e.g. registration and disclosure during access.
// Resolve every required ID before treating any of its rows as covered.
export function verifiedCases(valid, passed) {
  const names = new Set()
  const required = new Map()
  const identifier = name => typeof name === 'string' && /^[a-z][a-z0-9_]*$/.test(name)
  for (const outcome of outcomes) {
    const { id, label, rows, parts } = outcome
    assert(identifier(id) && !names.has(id), 'Invalid or repeated ruling outcome ' + id)
    names.add(id)
    assert(typeof label === 'string' && label.trim(), 'Missing label for ' + id)
    assert(Array.isArray(rows) && rows.length && new Set(rows).size === rows.length &&
      rows.every(n => Number.isInteger(n) && valid.has(String(n))), 'Invalid ruling rows for ' + id)
    if (parts === undefined) required.set(id, outcome)
    else {
      assert(Array.isArray(parts) && parts.length > 1 && parts.every(identifier) &&
        new Set(parts).size === parts.length, 'Invalid ruling parts for ' + id)
      for (const part of parts) required.set(id + '.' + part, outcome)
    }
  }

  const cases = {}
  const locations = new Set()
  for (const { id, file, line } of passed) {
    const outcome = required.get(id)
    assert(outcome, 'Unknown or repeated ruling assertion ' + id)
    required.delete(id)
    const location = file + ':' + line
    assert(Number.isInteger(line) && line > 0 && !locations.has(location), 'Invalid or repeated ruling location ' + location)
    locations.add(location)
    for (const row of outcome.rows) (cases[row] ??= []).push({ file, line, label: outcome.label })
  }
  if (required.size) throw Error('Ruling assertions did not run · ' + [...required.keys()].join(', '))
  return cases
}

export async function rulingChecks(rows) {
  const valid = new Set(rows.map(row => String(row.source_row)))
  const passed = (await reports()).flat().sort((a, b) =>
    a.file < b.file ? -1 : a.file > b.file ? 1 : a.line - b.line)
  const cases = verifiedCases(valid, passed)
  const exceptions = {}
  for (const file of (await readdir('tests/rulings')).filter(name => /^remaining-.*\.json$/.test(name))) {
    const entries = JSON.parse(await readFile(join('tests/rulings', file), 'utf8'))
    for (const [id, reason] of Object.entries(entries)) {
      if (!valid.has(id) || cases[id] || exceptions[id] || typeof reason !== 'string' || !reason.trim())
        throw new Error('Invalid ruling exception ' + id)
      exceptions[id] = reason
    }
  }
  const missing = [...valid].filter(id => !cases[id] && !exceptions[id])
  if (missing.length) throw new Error('Rulings without assertions or reasons · ' + missing.join(', '))
  console.log('Verified', passed.length, 'Rust assertions for', outcomes.length, 'outcomes and', Object.keys(cases).length, 'rows')
  return { cases, exceptions, missing }
}
