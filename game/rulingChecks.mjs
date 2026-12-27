import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtemp, readdir, readFile, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const owners = ['formats', 'rules', 'server']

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

export async function rulingChecks(rows) {
  const valid = new Set(rows.map(row => String(row.source_row)))
  const cases = {}
  const exceptions = {}
  const seen = new Set()
  const passed = (await reports()).flat().sort((a, b) =>
    a.file < b.file ? -1 : a.file > b.file ? 1 : a.line - b.line)
  for (const { rows, file, line, label } of passed) {
    assert(Number.isInteger(line) && line > 0 && label.trim() && Array.isArray(rows) && rows.length)
    for (const id of rows) {
      const key = [file, line, id].join('/')
      assert(Number.isInteger(id) && valid.has(String(id)), 'Invalid ruling reference ' + key)
      assert(!seen.has(key), 'Repeated ruling reference ' + key)
      seen.add(key)
      ;(cases[id] ??= []).push({ file, line, label })
    }
  }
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
  console.log('Verified', passed.length, 'Rust ruling declarations for', Object.keys(cases).length, 'rows')
  return { cases, exceptions, missing }
}
