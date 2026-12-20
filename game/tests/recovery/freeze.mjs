// Maintainer-only. From game/, use Node >=22.15 for module.registerHooks.
// A review candidate always goes into a fresh directory. Never silently
// replace the bytes used to check compatibility against older releases.
import { spawnSync } from 'node:child_process'
import { mkdtempSync } from 'node:fs'
import { join } from 'node:path'
import { tmpdir } from 'node:os'

const dir = mkdtempSync(join(tmpdir(), 'trace-seven-synthetic-'))
console.log('Synthetic recovery candidates in ' + dir)
const observer = ['--import', './tests/recovery/collect.mjs']
function run(...args) {
  const result = spawnSync(process.execPath, ['--experimental-strip-types', ...args], {
    env: { ...process.env, RECOVERY_DIR: dir }, stdio: 'inherit',
  })
  if (result.error) throw result.error
  if (result.status !== 0) process.exit(result.status ?? 1)
}

run('--test', ...observer, 'tests/{engine,rulings,heist,ai}/*.test.ts',
  ...['printedRules', 'continuations', 'priorOutcomes', 'position'].map(s => 'tests/server/' + s + '.test.ts'))
run(...observer, 'tests/recovery/scenarios.mjs')
run(...observer, 'tests/recovery/interruptions.mjs')
run(...observer, 'tests/recovery/tables.mjs')
run(...observer, 'tests/recovery/rebootBreakers.mjs')
run(...observer, 'tests/recovery/rebootCorp.mjs')
run(...observer, 'tests/recovery/rebootCorpPatches.mjs')
run('tests/recovery/chains.mjs', dir)
run('tests/recovery/select.mjs', dir)
console.log('Review ' + join(dir, 'cases.json') + ' with coverage.json and positions.br.')
