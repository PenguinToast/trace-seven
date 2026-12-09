// From game/: ./with-bun ./postgres run bun bench/rewindHistory.ts [measured rounds]
// Compare the digests across builds. Times exclude fixture setup, AI and validation.
// REWIND_BENCH_SAMPLES=1 prints the individual samples for pooling across runs.
// Set ARCHIVE_BENCH_WORLDS=1 for a 420-decision recording with Worlds decks.
import assert from 'node:assert/strict'
import { createHash, randomUUID } from 'node:crypto'
import pg from 'pg'
import { choose } from '../ai.ts'
import { matchHistory } from '../server/history.ts'
import { matchStore } from '../server/matchStore.ts'
import { gameSchema } from '../server/schema.ts'
import { captureWorkerTrace } from '../server/tracing.ts'
import type { LogPage } from '../protocol.ts'
import { archiveFixture } from './archiveFixture.ts'

const rounds = Number(process.argv[2] ?? 5)
assert(Number.isInteger(rounds) && rounds > 0)
const { seed, length, corpDeck, runnerDeck } = archiveFixture()
const target = length - 12, suffix = 4
type Sample = {
  ms: number; cpuMs?: number; steps?: number
  timelineMs: number; timelineCalls: number; timelineRows: number
  archiveMs: number; archiveCalls: number; archiveRows: number
  expandMs: number; expandCalls: number; recoverMs: number
}
const samples = new Map<string, Sample[]>()
const connectionString = process.env.TEST_DATABASE_URL || process.env.DATABASE_URL
assert(connectionString, 'Run with ./postgres run or provide TEST_DATABASE_URL')
const db = new pg.Client({ connectionString })
await db.connect()
try {
  // Each round starts on the same recording with a fresh server cache.
  // A transaction owns both the disposable schema and all branch writes.
  const schema = 'rewind_bench_' + randomUUID().replaceAll('-', '')
  await db.query(`BEGIN; CREATE SCHEMA ${schema}; SET LOCAL search_path TO ${schema}`)
  await db.query(gameSchema)
  const fixture = matchStore(db)
  const game = await fixture.create({
    corp: { owner: 'P', name: 'North', ready: true, deck: corpDeck },
    runner: { owner: 'AI', name: 'South', ready: true, deck: runnerDeck },
  }, 'History benchmark', { level: 1, seed })
  const memory = { corp: {}, runner: {} }
  for (let i = 0; i < length; i++) {
    assert(!game.winner, 'Choose a longer fixture')
    const { frame } = await fixture.head(game)
    const side = frame.corp.decision
    await fixture.move(game, side, choose(frame[side], 'hard', memory[side], undefined, true, 0.5))
  }
  assert.equal(game.head, length)
  // Fresh tables have no planner statistics until autovacuum catches up.
  await db.query('ANALYZE steps; ANALYZE decisions')
  await db.query('SAVEPOINT original')
  // Older timeline spans lack row counts. Count the actual metadata rows
  // returned by PostgreSQL, including abandoned forks, on both builds.
  let timelineRows = 0
  const query = db.query.bind(db)
  db.query = (async (sql: string, values?: unknown[]) => {
    const result = await query(sql, values)
    if (result.fields?.some(f => f.name === 'parent') && !result.fields.some(f => f.name === 'frame'))
      timelineRows += result.rows.length
    return result
  }) as typeof db.query
  let digest: string | undefined, fullDigest: string | undefined, replayDigest: string | undefined
  for (let round = 0; round <= rounds; round++) {
    const store = matchStore(db)
    const match = await store.get('matches', game.id)
    let rows: number | undefined
    const newReader = () => matchHistory(db, {
      reconstruction(_path, _outcome, count) { rows = (rows ?? 0) + count },
    })
    async function measure<T>(name: string, run: () => Promise<T>) {
      rows = undefined
      timelineRows = 0
      const start = performance.now()
      const { result, trace } = await captureWorkerTrace(true, run)
      const elapsed = performance.now() - start
      assert(trace && !trace.fields.truncated, 'Incomplete benchmark trace for ' + name)
      if (round) {
        const spans = (name: string) => trace.spans.filter(s => s.name === name)
        const total = (group: typeof trace.spans) => group.reduce((n, s) => n + s.end - s.start, 0)
        const timeline = spans('db.timeline'), archive = spans('db.archive_read'), expand = spans('game.expand')
        const series = samples.get(name) ?? []
        series.push({
          ms: elapsed, cpuMs: trace.fields.archive_cpu_us === undefined ? undefined : Number(trace.fields.archive_cpu_us) / 1000,
          steps: rows, timelineMs: total(timeline), timelineCalls: timeline.length, timelineRows,
          archiveMs: total(archive), archiveCalls: archive.length,
          archiveRows: archive.reduce((n, s) => n + Number(s.fields.rows), 0),
          expandMs: total(expand), expandCalls: expand.length, recoverMs: total(spans('game.recover')),
        })
        samples.set(name, series)
      }
      return result
    }
    const reader = newReader()
    const picker = () => reader.history(match, 'corp')
    const cold = await measure('cold picker', picker)
    const warm = await measure('warm picker', picker)
    assert.deepEqual(warm, cold)
    assert.equal(cold.history.length, length)
    // Keep a separate reader cold even if the picker already opened.
    const logs = newReader()
    const recentLog = () => logs.logPage(match, 'corp', match.head)
    const recent = await measure('cold recent log', recentLog)
    assert.deepEqual(await measure('repeat recent log', recentLog), recent)
    // An open log can lag behind a more recent picker on the same branch.
    const lagging = newReader()
    await lagging.logPage(match, 'corp', match.head - 80)
    await lagging.history(match, 'corp')
    assert.deepEqual(await measure('log catches up after picker', () => lagging.logPage(match, 'corp', match.head)), recent)
    const whole = newReader()
    const full = await measure('cold full log', () => whole.logPage(match, 'corp', match.head, -1))
    assert.equal(full.steps.length, length + 1)
    assert.deepEqual(full.steps.slice(-recent.steps.length), recent.steps)
    const captions = newReader()
    const lines = () => captions.matchLog(match, 'corp', match.head, true)
    const transcript = await measure('cold captions', lines)
    assert.deepEqual(await measure('repeat captions', lines), transcript)
    // Project the same seat and timeline without ending the fixture or
    // measuring authorization, compression or network transfer.
    const modern = newReader(), legacy = newReader()
    const tape = await measure('cold playback', async () =>
      modern.playbackRecording(match, 'corp', 'corp', await modern.timeline(match)))
    const oldTape = await measure('cold legacy replay', async () =>
      legacy.recording(match, 'corp', 'corp', await legacy.timeline(match)))
    assert.equal(tape.version, match.version)
    assert.equal(oldTape.version, match.version)
    assert.equal(oldTape.views.length, length + 1)
    await measure('rewind write', () => store.requestRewind(match, 'corp', target))
    assert.equal(match.head, target)
    const tail = await measure('recent log after rewind', recentLog)
    const fromPicker = await measure('log after picker and rewind', () => reader.logPage(match, 'corp', match.head))
    assert.deepEqual(fromPicker, tail)
    assert.deepEqual(tail, await matchHistory(db).logPage(match, 'corp', match.head))
    const through = tail.previous!.step
    const prefix = await measure('earlier log pages', async () => {
      const pages: LogPage[] = []
      for (let after = -1; after < through;) {
        const page = await logs.logPage(match, 'corp', through, after)
        pages.push(page)
        const last = page.steps.at(-1)!.step
        assert(last > after && last <= through)
        after = last
      }
      return pages
    })
    assert.deepEqual([...prefix, tail].flatMap(p => p.steps.map(s => s.step)), Array.from({ length: target + 1 }, (_, i) => i))
    // Choose a new continuation from legal actions on the rewound board.
    const advancing: LogPage[] = []
    for (let i = 0; i < suffix; i++) {
      const { frame } = await store.head(match)
      const side = frame.corp.decision
      await store.move(match, side, choose(frame[side], 'hard', {}, undefined, true, 0.1))
      const page = await measure('advancing recent log', recentLog)
      assert.deepEqual(page, await matchHistory(db).logPage(match, 'corp', match.head))
      advancing.push(page)
    }
    const fork = await measure('picker after new moves', picker)
    assert.equal(fork.history.length, target + suffix)
    const reference = await matchStore(db).history(match, 'corp')
    assert.deepEqual(fork, reference)
    // Ignore object insertion order when comparing the two wire responses.
    function hash(value: unknown) {
      const wire = JSON.stringify(value, (_, v) => v && typeof v === 'object' && !Array.isArray(v)
        ? Object.fromEntries(Object.keys(v).sort().map(key => [key, v[key]])) : v)
      return createHash('sha256').update(wire).digest('hex')
    }
    const original = hash({ cold, recent, tail, prefix, advancing, fork })
    const extra = hash({ full, transcript })
    // Only the source-derived build stamp differs across checkouts.
    const replays = hash([{ ...tape, version: undefined }, { ...oldTape, version: undefined }])
    digest ??= original
    fullDigest ??= extra
    replayDigest ??= replays
    assert.equal(original, digest)
    assert.equal(extra, fullDigest)
    assert.equal(replays, replayDigest)
    await db.query('ROLLBACK TO SAVEPOINT original')
  }
  console.log(JSON.stringify({ seed, length, target, suffix, rounds, digest, fullDigest, replayDigest }))
  function median(values: number[]) {
    const sorted = [...values].sort((a, b) => a - b)
    return (sorted[Math.floor((values.length - 1) / 2)] + sorted[Math.floor(values.length / 2)]) / 2
  }
  if (process.env.REWIND_BENCH_SAMPLES) console.log(JSON.stringify(Object.fromEntries(samples)))
  for (const [name, series] of samples) {
    const mid = (key: keyof Sample) => +median(series.map(s => s[key]!)).toFixed(3)
    const times = series.map(s => s.ms).sort((a, b) => a - b)
    console.log(name, [
      mid('ms') + ' ms median', times[Math.ceil(times.length * 0.95) - 1].toFixed(3) + ' ms p95',
      series[0].cpuMs === undefined ? '' : mid('cpuMs') + ' ms CPU',
      series[0].steps === undefined ? '' : 'steps=' + mid('steps'),
      `timeline ${mid('timelineMs')} ms calls=${mid('timelineCalls')} rows=${mid('timelineRows')}`,
      `archive ${mid('archiveMs')} ms calls=${mid('archiveCalls')} rows=${mid('archiveRows')}`,
      `expand ${mid('expandMs')} ms calls=${mid('expandCalls')}`,
      mid('recoverMs') ? 'recovery ' + mid('recoverMs') + ' ms' : '',
    ].filter(Boolean).join(', '))
  }
} finally {
  await db.query('ROLLBACK')
  await db.end()
}
