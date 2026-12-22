// Run in game/ under the local database wrapper. Each child allocates its own
// test schema, starts a fresh listener and watches the same two-seat deal.
import { spawnSync } from 'node:child_process'
import { existsSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'

const { values } = parseArgs({ options: {
  reference: { type: 'string' }, pairs: { type: 'string' }, codec: { type: 'string' },
  'two-way': { type: 'boolean' }, rounds: { type: 'string', default: '3' },
} })
if (values.codec !== undefined && !/^(packed|native)(-fast|-default)?$/.test(values.codec))
  throw Error('Expected packed (CBOR) or native (Postcard) with an optional -fast or -default suffix for zlib')
const rounds = Number(values.rounds)
if (!(Number.isSafeInteger(rounds) && rounds >= 1)) throw Error('Expected positive rounds per server')
const cycle = values.codec && !values['two-way'] ? 6 : 2
const pairs = Number(values.pairs ?? (cycle === 6 ? 6 : 4))
if (!(Number.isSafeInteger(pairs) && pairs > 0 && pairs % cycle === 0))
  throw Error('Use a positive multiple of ' + cycle + ' to balance the starting order.')
if (process.versions.bun || !process.env.TEST_DATABASE_URL && !process.env.DATABASE_URL)
  throw Error('Run with ./with-bun ./postgres run node --experimental-strip-types rust/benchmark.mjs')
const game = fileURLToPath(new URL('../', import.meta.url))
const reference = values.reference ? resolve(values.reference) : game
const target = resolve(process.env.CARGO_TARGET_DIR || join(game, 'rust/target'))
const binary = join(target, 'release', process.platform === 'win32' ? 'trace7-server.exe' : 'trace7-server')
if (!existsSync(binary)) throw Error('Build the release workspace first.')
const samples = { typescript: [] }
if (cycle === 6 || !values.codec) samples.rust = []
if (values.codec) samples[values.codec] = []
let digest

function run(implementation) {
  const env = { ...process.env, MOVE_BENCH_SAMPLES: '1' }
  for (const key in env) if (key.startsWith('TRACE7_NATIVE_')) delete env[key]
  delete env.TRACE7_STORAGE_FORMAT
  delete env.TRACE7_TEST_RECORD_CODEC
  // Ordinary runs exercise the worker default. A three-way codec comparison
  // keeps Rust JSON as its independent reference, alongside TypeScript.
  if (implementation === 'rust' && values.codec) env.TRACE7_STORAGE_FORMAT = 'json'
  if (implementation === values.codec) {
    env.TRACE7_TEST_RECORD_CODEC = implementation
    if (implementation === 'native-fast') env.TRACE7_STORAGE_FORMAT = 'postcard'
    if (implementation === 'packed-fast') env.TRACE7_STORAGE_FORMAT = 'cbor'
  }
  const native = implementation !== 'typescript'
  if (native) {
    env.TRACE7_SERVER = binary
    env.TRACE7_BACKEND = 'rust'
  } else {
    delete env.TRACE7_SERVER
    delete env.TRACE7_BACKEND
  }
  const child = spawnSync(process.execPath, ['--experimental-strip-types', 'bench/moveTiming.mjs', String(rounds)], {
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
  return ['early', 'late'].map(kind => summary(series, kind).median)
}

for (let i = 0; i < pairs; i++) {
  const names = Object.keys(samples)
  const at = i % names.length
  const order = names.slice(at).concat(names.slice(0, at))
  if (i % cycle >= 3) order.reverse()
  const medians = Object.fromEntries(order.map(name => [name, run(name)]))
  console.error('Group', i + 1, 'of', pairs, 'early/late ms', JSON.stringify(medians))
}

function summary(series, kind, cold) {
  const ms = series.filter(s => s.kind === kind && (!cold || s.round === 0))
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
    for (const [name, series] of Object.entries(samples)) row[name] = summary(series, kind, cold)
    if (Object.values(row).some(sample => sample.n !== row.typescript.n)) throw Error('Unmatched samples for ' + kind)
  }
}
console.log(JSON.stringify({ digest, pairs, rounds, timings }))
