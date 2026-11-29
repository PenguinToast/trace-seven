import { spawnSync } from 'node:child_process'
import { mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, join } from 'node:path'
import { cards } from '../../catalog.ts'

const modifiers = process.argv[2] === '--modifiers'
process.env.NR_MODIFIER_AUDIT = modifiers ? '1' : ''
const { hooks } = await import('./hooks.mjs')

// Run from game/. With no arguments, measure the deterministic suites.
// With count and seed, also measure the randomized deck sampler separately.
function measure(args, outcomes = false) {
  const dir = mkdtempSync(join(tmpdir(), 'nr-effects-'))
  try {
    const { status, error } = spawnSync(process.execPath, [
      '--experimental-strip-types', '--import', './tests/audit/hooks.mjs', ...args,
    ], { env: { ...process.env, NR_AUDIT_OMIT: '', NR_HOOK_DIR: dir, NR_OUTCOMES: outcomes ? '1' : '' },
      stdio: ['ignore', process.stderr, process.stderr] })
    if (error || status !== 0) throw error ?? Error('Audit run failed')
    const hits = new Set(readdirSync(dir).flatMap(p => JSON.parse(readFileSync(join(dir, p), 'utf8'))))
    if (!hits.size) throw Error('No effect observations')
    return hits
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}
// Keep the first audit as an immutable checklist. A deleted or renamed
// handler must not silently disappear from the coverage calculation.
const suites = ['engine', 'rulings', 'puzzles'].map(p => 'tests/' + p + '/*.test.ts')
if (process.argv[2] === '--all-outcomes' || modifiers) {
  if (!modifiers) {
    for (const row of readFileSync('bench/card-effects.csv', 'utf8').trim().split(/\r?\n/).slice(1)) {
      const [, , id, name] = row.split(',')
      if (name && !hooks.has(id + '/' + name)) throw Error('Missing baseline handler: ' + id + '/' + name)
    }
  }
  const { auditAll } = await import('./sensitivity.mjs')
  await auditAll(hooks, measure(['--test', '--test-reporter=dot', ...suites], true))
} else if (process.argv[2] === '--outcomes' || process.argv[2] === '--omit-each') {
  const rows = readFileSync('bench/card-effects.csv', 'utf8').trim().split(/\r?\n/).slice(1)
  const targets = new Set()
  for (const row of rows) {
    const [, , id, name, test, sample] = row.split(',')
    if (test === '0' && sample === '1') targets.add(id + '/' + name)
  }
  if (targets.size !== 247) throw Error('Original sampled-effect checklist changed')
  const found = new Set()
  const sampledSuites = ['Corp', 'Ice', 'Identities', 'Runner'].map(p => 'tests/engine/outcomes' + p + '*.test.ts')
  const cases = measure(['--test', '--test-reporter=dot', ...sampledSuites], true)
  console.log('id,handler,file,test')
  for (const hit of [...cases].sort()) {
    const [key, file, name] = JSON.parse(hit)
    if (!targets.has(key)) continue
    found.add(key)
    console.log([...key.split('/'), basename(file), '"' + name.replaceAll('"', '""') + '"'].join(','))
  }
  const missing = [...targets].filter(k => !found.has(k))
  if (missing.length) throw Error('Missing targeted effects: ' + missing.join(', '))
  console.error(targets.size + ' sampled effects entered in passing outcome cases')
  if (process.argv[2] === '--omit-each') {
    const { auditAll } = await import('./sensitivity.mjs')
    await auditAll(targets, cases, false)
  }
} else {
  report()
}

function report() {
  const tests = measure(['--test', '--test-reporter=dot', ...suites])
  const runs = process.argv.length > 2 ? measure(['fuzz.ts', ...process.argv.slice(2)]) : new Set()
  console.log('set,type,id,handler,test,sample')
  const reported = new Set()
  for (const key of [...hooks].sort()) {
    const [id, name] = key.split('/')
    reported.add(id)
    console.log([cards[id].set, cards[id].type, id, name, +tests.has(key), +runs.has(key)].join(','))
  }
  for (const { id, set, type } of Object.values(cards)) {
    if (!reported.has(id)) console.log([set, type, id, '', '', ''].join(','))
  }
}
