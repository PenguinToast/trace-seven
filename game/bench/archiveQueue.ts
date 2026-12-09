// From game/: ./with-bun ./postgres run node --experimental-strip-types bench/archiveQueue.ts [rounds] [recent|full|cached|rewind]
// Two identical live tables play the same decisions. On one of them a different
// socket is reading a long recording as each move arrives at the Bun server.
// Use 300 cached to measure repeated recent-page reads alone after 20 warmups.
// Use 20 rewind to open a cold picker, rewind one decision and read the log.
// Set ARCHIVE_BENCH_WORLDS=1 for a 420-decision recording with Worlds decks.
import assert from 'node:assert/strict'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import { choose } from '../ai.ts'
import { matchStore } from '../server/matchStore.ts'
import { localServer, peerSeat, session } from '../tests/server/testServer.ts'
import { archiveFixture } from './archiveFixture.ts'

const rounds = Number(process.argv[2] ?? 30)
const mode = process.argv[3] ?? 'recent'
assert(Number.isInteger(rounds) && rounds > 0)
assert(mode === 'recent' || mode === 'full' || mode === 'cached' || mode === 'rewind')

function median(ordered: number[]) {
  const middle = (ordered.length - 1) / 2
  return +((ordered[Math.floor(middle)] + ordered[Math.ceil(middle)]) / 2).toFixed(2)
}

function summary(values: number[]) {
  const ordered = values.toSorted((a, b) => a - b)
  return {
    medianMs: median(ordered),
    p95Ms: +ordered[Math.ceil(ordered.length * 0.95) - 1].toFixed(2),
  }
}

test('WebSocket log latency and contention', { timeout: 180000 }, async t => {
  const dir = mkdtempSync(join(tmpdir(), 'archive-queue-'))
  const output = join(dir, 'samples.json')
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const { db, peer, stop } = await localServer(t, { ARCHIVE_BENCH_PROBE: output }, undefined,
    join(import.meta.dirname, 'archiveProbe.ts'))
  const reader = await peer('Reader')
  const players = { corp: await peer('North'), runner: await peer('South') }
  const store = matchStore(db)
  const { seed, length, corpDeck, runnerDeck } = archiveFixture()
  const corp = { ...peerSeat('North'), deck: corpDeck }
  const runner = { ...peerSeat('South'), deck: runnerDeck }
  const archive = await store.create({
    corp: { ...corp, ...peerSeat('Reader') },
    runner: { ...runner, owner: 'AI', account: false },
  }, 'Recording', { seed, level: 1 })
  const memory = { corp: {}, runner: {} }
  for (let i = 0; i < length; i++) {
    const { frame } = await store.head(archive)
    const side = frame.corp.decision
    await store.move(archive, side, choose(frame[side], 'hard', memory[side], undefined, true, 0.5))
  }
  assert.equal(archive.head, length)
  await db.query('ANALYZE steps; ANALYZE decisions')

  const request = { match: archive.id, branch: 0, revision: archive.head, details: true, after: mode === 'full' ? -1 : undefined }
  if (mode === 'rewind') {
    assert(length - rounds - 2 >= 64)
    const picker: number[] = [], logs: number[] = []
    for (let i = 0; i < rounds + 2; i++) {
      // Start each pair cold. Rewind outside the timed reads and preserve
      // the worker's picker state as a real change of branch would.
      archive.recordingEpoch = i + 1
      await store.save(archive)
      const start = performance.now()
      const { history } = await reader.send('history', { match: archive.id })
      if (i >= 2) picker.push(performance.now() - start)
      assert.equal(history.length, archive.head)
      await store.requestRewind(archive, 'corp', archive.head - 1)
      const rewind = performance.now()
      const page = await reader.send('log', { ...request, branch: archive.branch, revision: archive.revision })
      if (i >= 2) logs.push(performance.now() - rewind)
      assert.equal(page.steps.length, 64)
      assert.equal(page.steps.at(-1).step, archive.head)
    }
    await stop()
    console.log(JSON.stringify({ seed, length, mode, rounds, picker: summary(picker), log: summary(logs) }))
    if (process.env.ARCHIVE_BENCH_SAMPLES) console.log(JSON.stringify({ picker, logs }))
    return
  }
  const cached: number[] = []
  if (mode === 'cached') {
    const first = await reader.send('log', request)
    let page = first
    for (let i = 1; i < rounds + 20; i++) {
      const start = performance.now()
      page = await reader.send('log', request)
      if (i >= 20) cached.push(performance.now() - start)
      assert.equal(page.steps.length, 64)
      assert.equal(page.steps.at(-1).step, archive.head)
    }
    assert.deepEqual(page, first)
    await stop()
    console.log(JSON.stringify({ seed, length, mode, rounds, cached: summary(cached) }))
    if (process.env.ARCHIVE_BENCH_SAMPLES) console.log(JSON.stringify({ cached }))
    return
  }

  const idle = await store.create({ corp, runner }, 'Idle', { room: 'idle', seed })
  const busy = await store.create({ corp, runner }, 'Busy', { room: 'busy', seed })
  const moves = { corp: {}, runner: {} }
  const alone: number[] = [], competing: number[] = [], logs: number[] = []
  const windows: [number, number][] = []
  let firstLogMs = 0, finishedFirst = 0
  for (let i = 0; i < rounds + 2; i++) {
    const measured = i >= 2
    const state = await session(idle.id).watch(players.corp)
    const side = state.view.decision
    const actor = players[side]
    const { view } = side === 'corp' ? state : await session(idle.id).watch(actor)
    const key = choose(view, 'hard', moves[side], undefined, true, 0.5)
    const other = await session(busy.id).watch(actor)
    assert.deepEqual(other.view, view)
    async function move(match: string) {
      const start = performance.now()
      const revision = await actor.send('move', { match, revision: i, branch: 0, key })
      const elapsed = performance.now() - start
      assert.equal(revision, i + 1)
      return elapsed
    }
    async function contend() {
      // Invalidate the server cache without changing any recorded positions.
      await store.save({ ...archive, recordingEpoch: i + 1 })
      const start = performance.now()
      const read = reader.send('log', request)
        .then(page => ({ page, done: performance.now() }))
      // The timeline query holds this lock until the read transaction ends.
      while (!(await db.query("SELECT 1 FROM pg_locks WHERE relation='steps'::regclass AND mode='AccessShareLock' AND granted")).rowCount) {
        assert(performance.now() - start < 5000, 'Did not observe active log read')
        await delay(1)
      }
      const elapsed = await move(busy.id)
      const ack = performance.now()
      const { page, done } = await read
      assert.equal(page.steps.length, mode === 'full' ? length + 1 : 64)
      assert.equal(page.steps.at(-1).step, archive.head)
      if (i === 0) firstLogMs = +(done - start).toFixed(2)
      if (measured) {
        competing.push(elapsed)
        logs.push(done - start)
        windows.push([performance.timeOrigin + start, performance.timeOrigin + done])
        if (ack < done) finishedFirst++
      }
      // Only the recent page is kept after exhausting a recording.
      if (mode === 'recent') {
        const start = performance.now()
        const again = await reader.send('log', request)
        if (measured) cached.push(performance.now() - start)
        assert.deepEqual(again, page)
      }
    }
    // Alternate order to distribute warmup and collection pauses.
    if (i % 2) await contend()
    const elapsed = await move(idle.id)
    if (measured) alone.push(elapsed)
    if (!(i % 2)) await contend()
  }
  await stop()
  const { ticks, period, rss, peakMiB }: {
    ticks: number[]; period: number; rss: [number, number][]; peakMiB: number
  } = JSON.parse(readFileSync(output, 'utf8'))
  // Peak timer lateness per cold read, including the first tick after its reply.
  const stalls = windows.map(([start, end]) => {
    let peak = 0
    for (let i = 1; i < ticks.length && ticks[i - 1] < end; i++)
      if (ticks[i] >= start) peak = Math.max(peak, ticks[i] - ticks[i - 1] - period)
    return peak
  })
  const steady = rss.filter(([at]) => at >= windows[Math.floor(rounds / 2)][0] && at <= windows.at(-1)![1])
  const steadyMiB = steady.length ? median(steady.map(([, value]) => value).sort((a, b) => a - b)) : undefined
  const added = competing.map((elapsed, i) => elapsed - alone[i])
  console.log(JSON.stringify({ seed, length, mode, rounds, idle: summary(alone), competing: summary(competing),
    pairedOverhead: summary(added), log: summary(logs),
    firstLogMs, cached: cached.length ? summary(cached) : undefined, finishedFirst, stalls: summary(stalls),
    steadyMiB, peakMiB: +peakMiB.toFixed(2) }))
  if (process.env.ARCHIVE_BENCH_SAMPLES) console.log(JSON.stringify({ alone, competing, logs, cached, stalls }))
})
