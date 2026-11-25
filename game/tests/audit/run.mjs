import { spawnSync } from 'node:child_process'
import { mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { hooks } from './hooks.mjs'
import { cards } from '../../catalog.ts'

// Run from game/. With no arguments, measure the deterministic suites.
// With count and seed, also measure the randomized deck sampler separately.
function measure(args) {
  const dir = mkdtempSync(join(tmpdir(), 'nr-effects-'))
  try {
    const { status, error } = spawnSync(process.execPath, [
      '--experimental-strip-types', '--import', './tests/audit/hooks.mjs', ...args,
    ], { env: { ...process.env, NR_HOOK_DIR: dir }, stdio: ['ignore', process.stderr, process.stderr] })
    if (error || status !== 0) throw error ?? Error('Audit run failed')
    const hits = new Set(readdirSync(dir).flatMap(p => JSON.parse(readFileSync(join(dir, p), 'utf8'))))
    if (!hits.size) throw Error('No effect observations')
    return hits
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}
const tests = measure(['--test', '--test-reporter=dot', ...['engine', 'rulings', 'puzzles'].map(p => 'tests/' + p + '/*.test.ts')])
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
