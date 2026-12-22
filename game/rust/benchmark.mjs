// Run in game/ under the local database wrapper. Each child allocates its own
// test schema, starts a fresh listener and watches the same two-seat deal.
import { spawnSync } from 'node:child_process'
import { existsSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'

const { values } = parseArgs({ options: {
  reference: { type: 'string' }, pairs: { type: 'string', default: '4' },
} })
const pairs = Number(values.pairs)
if (!(Number.isSafeInteger(pairs) && pairs > 0 && pairs % 2 === 0))
  throw Error('Use a positive even number of pairs to balance the starting order.')
if (process.versions.bun || !process.env.TEST_DATABASE_URL && !process.env.DATABASE_URL)
  throw Error('Run with ./with-bun ./postgres run node --experimental-strip-types rust/benchmark.mjs')
const game = fileURLToPath(new URL('../', import.meta.url))
const reference = values.reference ? resolve(values.reference) : game
const target = resolve(process.env.CARGO_TARGET_DIR || join(game, 'rust/target'))
const binary = join(target, 'release', process.platform === 'win32' ? 'trace7-server.exe' : 'trace7-server')
if (!existsSync(binary)) throw Error('Build the release workspace first.')
const samples = { typescript: [], rust: [] }
let digest

function run(implementation) {
  const env = { ...process.env, MOVE_BENCH_SAMPLES: '1' }
  for (const key in env) if (key.startsWith('TRACE7_NATIVE_')) delete env[key]
  const native = implementation === 'rust'
  if (native) env.TRACE7_SERVER = binary
  else delete env.TRACE7_SERVER
  const child = spawnSync(process.execPath, ['--experimental-strip-types', 'bench/moveTiming.mjs', '3'], {
    env, cwd: native ? game : reference, encoding: 'utf8', maxBuffer: 8 * 1024 * 1024,
  })
  if (child.error) throw child.error
  if (child.status !== 0) throw Error(implementation + ' benchmark failed\n' +
    child.stderr.slice(-1000) + child.stdout.slice(-1000))
  const lines = child.stdout.split('\n')
  const { hash } = JSON.parse(lines.find(line => line.startsWith('{"seed"')))
  if (!hash || digest && hash !== digest) throw Error('Board outputs differ. Compare engine parity first.')
  digest = hash
  const series = JSON.parse(lines.find(line => line.startsWith('[{"round"')))
  samples[implementation].push(...series)
}

for (let i = 0; i < pairs; i++) {
  const order = i % 2 ? ['rust', 'typescript'] : ['typescript', 'rust']
  for (const implementation of order) run(implementation)
  console.error('Completed pair', i + 1, 'of', pairs)
}

function summary(implementation, kind, cold) {
  const ms = samples[implementation].filter(s => s.kind === kind && (!cold || s.round === 0))
    .map(s => s.ms).sort((a, b) => a - b)
  if (!ms.length || !ms.every(Number.isFinite)) throw Error('Missing or invalid ' + kind + ' timings')
  const mid = (ms.length - 1) / 2
  const median = (ms[Math.floor(mid)] + ms[Math.ceil(mid)]) / 2
  return { n: ms.length, median: +median.toFixed(3), p95: +ms[Math.ceil(ms.length * .95) - 1].toFixed(3) }
}

const timings = {}
for (const kind of ['opening', 'first', 'early', 'late', 'undo', 'replay', 'terminal']) {
  for (const cold of kind === 'opening' || kind === 'first' ? [true, false] : [false]) {
    const row = timings[cold ? kind + 'Cold' : kind] = {}
    for (const implementation of Object.keys(samples)) row[implementation] = summary(implementation, kind, cold)
    if (row.typescript.n !== row.rust.n) throw Error('Unmatched samples for ' + kind)
  }
}
console.log(JSON.stringify({ digest, pairs, rounds: 3, timings }))
