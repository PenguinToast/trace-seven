// From game/: ./with-bun ./postgres run bun bench/rewindHistory.ts [measured rounds]
// Compare the digest across builds. Times exclude fixture setup, AI and validation.
import assert from 'node:assert/strict'
import { createHash, randomUUID } from 'node:crypto'
import pg from 'pg'
import { choose } from '../ai.ts'
import { decks } from '../catalog.ts'
import { matchHistory } from '../server/history.ts'
import { matchStore } from '../server/matchStore.ts'
import { gameSchema } from '../server/schema.ts'
import type { LogPage } from '../protocol.ts'

const rounds = Number(process.argv[2] ?? 5)
assert(Number.isInteger(rounds) && rounds > 0)
const seed = 'rewind-bench-2'
const length = 220, target = 208, suffix = 4
const samples = new Map<string, { times: number[]; expanded: number[] }>()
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
    corp: { owner: 'P', name: 'North', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'South', ready: true, deck: decks['starter-runner'] },
  }, 'History benchmark', { level: 1, seed })
  const memory = { corp: {}, runner: {} }
  for (let i = 0; i < length; i++) {
    assert(!game.winner, 'Choose a longer fixture')
    const { frame } = await fixture.head(game)
    const side = frame.corp.decision
    await fixture.move(game, side, choose(frame[side], 'hard', memory[side], undefined, true, 0.5))
  }
  assert.equal(game.head, length)
  await db.query('SAVEPOINT original')
  let digest: string | undefined
  for (let round = 0; round <= rounds; round++) {
    const store = matchStore(db)
    const match = await store.get('matches', game.id)
    let rows: number | undefined
    const newReader = () => matchHistory(db, {
      reconstruction(_path, _outcome, count) { rows = (rows ?? 0) + count },
    })
    async function measure<T>(name: string, run: () => Promise<T>) {
      rows = undefined
      const start = performance.now()
      const result = await run()
      const elapsed = performance.now() - start
      if (round) {
        const sample = samples.get(name) ?? { times: [], expanded: [] }
        sample.times.push(elapsed)
        if (rows !== undefined) sample.expanded.push(rows)
        samples.set(name, sample)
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
    await measure('rewind write', () => store.requestRewind(match, 'corp', target))
    assert.equal(match.head, target)
    const tail = await measure('recent log after rewind', recentLog)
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
    const wire = JSON.stringify({ cold, recent, tail, prefix, advancing, fork }, (_, v) =>
      v && typeof v === 'object' && !Array.isArray(v)
        ? Object.fromEntries(Object.keys(v).sort().map(key => [key, v[key]])) : v)
    const hash = createHash('sha256').update(wire).digest('hex')
    if (!round) digest = hash
    assert.equal(hash, digest)
    await db.query('ROLLBACK TO SAVEPOINT original')
  }
  console.log({ seed, length, target, suffix, rounds, digest })
  function median(values: number[]) {
    const sorted = [...values].sort((a, b) => a - b)
    return (sorted[Math.floor((values.length - 1) / 2)] + sorted[Math.floor(values.length / 2)]) / 2
  }
  for (const [name, { times, expanded }] of samples) {
    const work = expanded.length ? `(${median(expanded)} steps expanded)` : ''
    console.log(name, median(times).toFixed(2), 'ms median', work, times.map(ms => ms.toFixed(2)).join(' '))
  }
} finally {
  await db.query('ROLLBACK')
  await db.end()
}
