// From game/: ./with-bun ./postgres run bun bench/archiveStorage.ts <3|4> [read rounds]
// Repeat with ARCHIVE_BENCH_WORLDS=1 for 420 decisions instead of 220.
// Use ARCHIVE_BENCH_SAMPLES=1 to pool individual measurements across runs.
import assert from 'node:assert/strict'
import { createHash, randomUUID } from 'node:crypto'
import pg from 'pg'
import { choose } from '../ai.ts'
import { archiveClient } from '../server/archiveClient.ts'
import { convertPosition, expandArchive, readStored, verifyPosition, type ArchiveBase } from '../server/boardStorage.ts'
import { matchStore } from '../server/matchStore.ts'
import { accountSchema, gameSchema } from '../server/schema.ts'
import { captureWorkerTrace, startHttp } from '../server/tracing.ts'
import { stableJSON } from '../stableJSON.ts'
import type { LogPage } from '../protocol.ts'
import { archiveFixture } from './archiveFixture.ts'

const format = Number(process.argv[2]), rounds = Number(process.argv[3] ?? 20)
assert(format === 3 || format === 4)
assert(Number.isInteger(rounds) && rounds > 0)
const { seed, length, corpDeck, runnerDeck } = archiveFixture()
type Sample = { ms: number; cpuMs: number }
const samples: Record<string, Sample[]> = {}
function record(name: string, ms: number, cpuUs: number) {
  assert(Number.isFinite(cpuUs))
  samples[name] ??= []
  samples[name].push({ ms, cpuMs: cpuUs / 1000 })
}
function summary(values: number[]) {
  values.sort((a, b) => a - b)
  const mid = (values.length - 1) / 2
  return { median: (values[Math.floor(mid)] + values[Math.ceil(mid)]) / 2, p95: values[Math.ceil(values.length * 0.95) - 1] }
}

// Count decoding and re-encoding, excluding table I/O and the validation pass.
function convert(frames: Buffer[]) {
  let parent: ArchiveBase | undefined
  const cpu = process.threadCpuUsage()
  const start = performance.now()
  const rewritten = frames.map((frame, rev) => {
    const { bytes, base } = convertPosition(rev, readStored(frame), parent)
    parent = base
    return bytes
  })
  const ms = performance.now() - start
  const { user, system } = process.threadCpuUsage(cpu)
  parent = undefined
  for (const [rev, frame] of rewritten.entries()) {
    const saved = readStored(frame)
    assert.equal(saved.formatVersion, 4)
    parent = expandArchive(saved, rev, parent)
    verifyPosition(parent, saved)
  }
  return { ms, cpuMs: (user + system) / 1000, bytes: rewritten.reduce((n, frame) => n + frame.length, 0) }
}

// The actual archive worker reads committed rows through a second connection.
const schema = 'storage_bench_' + randomUUID().replaceAll('-', '')
const url = new URL(process.env.TEST_DATABASE_URL || process.env.DATABASE_URL!)
url.searchParams.set('options', '-csearch_path=' + schema)
process.env.DATABASE_URL = url.href
process.env.GAME_ARCHIVE_WORKER = '1'
const db = new pg.Client({ connectionString: url.href })
const client = archiveClient()
await db.connect()
try {
  await db.query('CREATE SCHEMA ' + schema)
  await db.query(gameSchema + accountSchema)
  const player = { owner: 'guest', user: null }
  let game = await matchStore(db).create({
    corp: { owner: player.owner, name: 'North', ready: true, deck: corpDeck },
    runner: { owner: 'AI', name: 'South', ready: true, deck: runnerDeck },
  }, 'Storage benchmark', { level: 1, seed })
  if (format === 4) {
    const { rows } = await db.query('SELECT frame FROM steps WHERE id=$1 AND rev=0', [game.id])
    const { bytes } = convertPosition(0, readStored(rows[0].frame))
    await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=0', [game.id, bytes])
  }
  // Both writers start with a fresh store. Choose the action before timing
  // a locked match lookup, the real move (including its frame) and commit.
  const store = matchStore(db)
  const memory = { corp: {}, runner: {} }
  for (let i = 0; i < length; i++) {
    const { frame } = await store.head(game)
    const side = frame.corp.decision
    const key = choose(frame[side], 'hard', memory[side], undefined, true, 0.5)
    const start = performance.now()
    const { result, trace } = await captureWorkerTrace(true, () => store.write(async () => {
      const current = await store.get('matches', game.id)
      await store.move(current, side, key)
      return current
    }))
    const elapsed = performance.now() - start
    assert(trace && !trace.fields.truncated)
    record('move', elapsed, Number(trace.fields.archive_cpu_us))
    const encode = trace.spans.find(s => s.name === 'game.encode')
    assert(encode)
    record('encode', encode.end - encode.start, Number(encode.fields.thread_cpu_us))
    game = result
    assert.equal(game.head, i + 1)
  }
  await db.query('ANALYZE steps; ANALYZE decisions')
  const { rows } = await db.query<{ frame: Buffer }>('SELECT frame FROM steps WHERE id=$1 ORDER BY rev', [game.id])
  const frames = rows.map(row => row.frame)
  assert.equal(frames.length, length + 1)
  for (const frame of frames) assert.equal(readStored(frame).formatVersion, format)
  const bytes = frames.reduce((n, frame) => n + frame.length, 0)
  const digests: Record<string, string> = {}
  let epoch = 0
  for (let i = 0; i < rounds + 2; i++) {
    async function read(name: string, op: 'log' | 'history', after?: number) {
      if (name !== 'repeat') await store.save({ ...game, recordingEpoch: ++epoch })
      const wire = JSON.stringify({ op, match: game.id, branch: game.branch, revision: game.head, details: true, after })
      // A local trace context retains the worker's CPU measurement without an exporter.
      const ctx = startHttp('GET', '/archive', performance.now())
      const start = performance.now()
      const reply = await ctx.run(() => client.run({ op, player, wire }))
      const ms = performance.now() - start
      assert.equal(reply.status, 'ok')
      const fields = ctx.trace.spans[0].fields
      assert.equal(fields.archive_executor, 'worker')
      if (i >= 2) record(name, ms, Number(fields.archive_cpu_us))
      return JSON.parse(reply.raw).value
    }
    const recent: LogPage = await read('recent', 'log')
    assert.deepEqual(await read('repeat', 'log'), recent)
    const full: LogPage = await read('full', 'log', -1)
    const picker = await read('picker', 'history')
    assert.equal(picker.history.length, length)
    assert.equal(full.steps.length, length + 1)
    assert.equal(recent.steps.length, 64)
    assert.deepEqual(full.steps.slice(-64), recent.steps)
    for (const [name, value] of Object.entries({ recent, full, picker })) {
      const digest = createHash('sha256').update(stableJSON(value)).digest('hex')
      digests[name] ??= digest
      assert.equal(digests[name], digest)
    }
  }
  const timings = Object.fromEntries(Object.entries(samples).map(([name, values]) => [name, {
    count: values.length, ms: summary(values.map(v => v.ms)), cpuMs: summary(values.map(v => v.cpuMs)),
  }]))
  const conversion = format === 3 ? convert(frames) : undefined
  console.log(JSON.stringify({ seed, length, format, rounds, bytes, digests, timings, conversion }))
  if (process.env.ARCHIVE_BENCH_SAMPLES) console.log(JSON.stringify(samples))
} finally {
  await client.close()
  try { await db.query('DROP SCHEMA IF EXISTS ' + schema + ' CASCADE') } finally { await db.end() }
}
