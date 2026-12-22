// From game/: ./with-bun ./postgres run node --experimental-strip-types bench/moveTiming.mjs [rounds]
// Measure the first watch of a stored table, then commit and delivery to both seats.
// AI selection, hashing, checks and setup are outside the timers. Compare the digest
// across builds. Run fresh processes in alternating order to compare cold timings.
// Use ARCHIVE_BENCH_WORLDS=1 for the Worlds decks and MOVE_BENCH_SAMPLES=1 for raw times.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import test from 'node:test'
import { choose } from '../ai.ts'
import { matchStore } from '../server/matchStore.ts'
import { stableJSON } from '../stableJSON.ts'
import { localServer, nextRevision, peerSeat, session } from '../tests/server/testServer.ts'
import { archiveFixture } from './archiveFixture.ts'

const rounds = Number(process.argv[2] ?? 3)
assert(Number.isInteger(rounds) && rounds > 0)
const { seed, length, corpDeck, runnerDeck } = archiveFixture()
function summary(values) {
  values.sort((a, b) => a - b)
  const middle = (values.length - 1) / 2
  return { n: values.length, median: +((values[Math.floor(middle)] + values[Math.ceil(middle)]) / 2).toFixed(3),
    p95: +values[Math.ceil(.95 * values.length) - 1].toFixed(3),
    mean: +(values.reduce((a, b) => a + b, 0) / values.length).toFixed(3) }
}

// Match- and branch-specific signatures change on a fresh deal or an undo.
// Retain the generation, action order, targets and every other part of each view.
function digest({ corp, runner }) {
  const body = stableJSON([corp, runner].map(({ view, step, undo, lastRewind }) => ({ view, step, undo, lastRewind })))
    .replace(/(["/]\d+\.)[\w-]{43}(?=\/|")/g, '$1')
  return createHash('sha256').update(body).digest('hex')
}

test('WebSocket move, takeback and finish latency', { timeout: 180000 }, async t => {
  const { db, peer } = await localServer(t)
  const players = { corp: await peer('North'), runner: await peer('South') }
  const store = matchStore(db)
  const seats = { corp: { ...peerSeat('North'), deck: corpDeck }, runner: { ...peerSeat('South'), deck: runnerDeck } }
  const samples = [], trace = []
  for (let round = 0; round < rounds; round++) {
    const room = 'timing' + round
    const { id } = await store.create(seats, 'Timing', { room, seed })
    await store.saveRoom({ id: room, format: corpDeck.format, seats, private: true, title: 'Timing', match: id })
    const { watch, stamp } = session(id)
    const start = performance.now()
    const [corp, runner] = await Promise.all([watch(players.corp), watch(players.runner)])
    samples.push({ round, kind: 'opening', ms: performance.now() - start })
    const boards = { corp, runner }, memory = { corp: {}, runner: {} }
    if (!round) trace.push(digest(boards))
    else assert.equal(digest(boards), trace[0])
    let nextUndo = 100, undos = 0
    async function move(side, key, kind) {
      const data = { ...stamp(boards[side]), key }
      const revision = data.revision + 1
      const receive = socket => nextRevision(socket, id, revision)
      const north = receive(players.corp.ws), south = receive(players.runner.ws)
      const started = performance.now()
      const ack = players[side].send('move', data).then(rev => ({ rev, time: performance.now() }))
      const [reply, c, r] = await Promise.all([ack, north, south])
      const ms = performance.now() - started
      assert.equal(reply.rev, revision)
      assert.equal(c.view.side, 'corp')
      assert.equal(r.view.side, 'runner')
      assert.equal(c.view.decision, r.view.decision)
      boards.corp = c
      boards.runner = r
      samples.push({ round, revision, kind: c.brief.winner ? 'terminal' : kind, ms, ack: reply.time - started })
      const hash = digest(boards)
      if (!round) trace.push(hash)
      else assert.equal(hash, trace[revision], 'changed board at revision ' + revision)
    }
    for (let i = 0; i < length && !boards.corp.brief.winner; i++) {
      const side = boards.corp.view.decision
      const { view, step } = boards[side]
      const key = choose(view, 'hard', memory[side], undefined, true, 0.5)
      const index = view.actions.findIndex(a => a.key === key)
      assert(index >= 0)
      await move(side, key, !i ? 'first' : i < 20 ? 'warmup' : i < 100 ? 'early' : 'late')
      if (i < nextUndo || !boards[side].undo) continue
      // Replay a safe action from the restored menu using its fresh credentials.
      await move(side, 'undo', 'undo')
      assert.equal(boards[side].step, step)
      const fresh = boards[side].view.actions[index]
      assert.equal(fresh.kind, view.actions[index].kind)
      assert.notEqual(fresh.key, key)
      await move(side, fresh.key, 'replay')
      nextUndo = i + 12
      undos++
    }
    assert(undos > 0)
    // Finish on the same large position even if the two decks are still racing.
    if (!boards.corp.brief.winner) await move('runner', 'concede', 'terminal')
    const saved = await store.get('matches', id)
    assert(saved.winner)
    assert.equal(saved.revision, trace.length - 1)
    assert.equal(saved.branch, undos)
    if (process.env.TRACE7_TEST_RECORD_CODEC) {
      // The fixture opens in the reference process with v3. Verify that
      // the native server really did append the requested representation.
      const codec = process.env.TRACE7_TEST_RECORD_CODEC
      const flag = codec.includes('-') ? 1 : 0
      const version = codec.startsWith('native') ? 5 : 4
      const frames = await db.query('SELECT rev,substring(frame for 4) AS prefix FROM steps WHERE id=$1 AND length(frame)>0', [id])
      assert(frames.rows.some(row => row.rev > 0))
      for (const { rev, prefix } of frames.rows) {
        if (rev === 0) assert.equal(prefix[2], 3)
        else assert.deepEqual(prefix, Buffer.from([0x54, 0x37, version, flag]), 'Expected binary writer. Rebuild with trace7-record/bench-codecs.')
      }
    }
  }
  const timings = {}
  for (const kind of ['opening', 'first', 'early', 'late', 'undo', 'replay', 'terminal']) {
    const rows = samples.filter(s => s.kind === kind)
    timings[kind] = summary(rows.map(s => s.ms))
    if (kind !== 'opening') timings[kind].ack = summary(rows.map(s => s.ack))
  }
  console.log(JSON.stringify({ seed, rounds, length, hash: createHash('sha256').update(trace.join('')).digest('hex'), timings }))
  if (process.env.MOVE_BENCH_SAMPLES) console.log(JSON.stringify(samples))
})
