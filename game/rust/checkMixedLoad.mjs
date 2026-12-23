// From game/, after building the release server and initializer. Each lane uses
// a fresh Unix-socket-only PostgreSQL cluster and the same seeded TS openings.
// env -u DATABASE_URL -u TEST_DATABASE_URL ./with-bun node --experimental-strip-types rust/checkMixedLoad.mjs [--smoke] [--pairs 2]
import assert from 'node:assert/strict'
import test from 'node:test'
import { isDeepStrictEqual, parseArgs } from 'node:util'
import { decks } from '../catalog.ts'
import { difficulty, playbackVersion } from '../protocol.ts'
import { restorePlayback } from '../engine/playback.ts'
import { nextPush, nextRevision, peerSeat, session } from '../tests/server/testServer.ts'
import { fixture } from '../bench/socketThroughput/fixture.mjs'

const { values } = parseArgs({ options: {
  pairs: { type: 'string' }, smoke: { type: 'boolean' }, lane: { type: 'string' },
} })
const pairs = Number(values.pairs ?? (values.smoke ? 1 : 2))
assert(Number.isInteger(pairs) && pairs >= 1 && pairs <= 8)
assert([undefined, 'ts', 'rust'].includes(values.lane))
const settings = values.smoke
  ? { depth: 20, warmup: 2, moves: 10, readers: 6, downloads: 1, stalled: 2, spectators: 2 }
  // Each replay costs 20 of a 120-unit per-account burst. The Runner's
  // three reading tabs and one paused tab share that limit.
  : { depth: 180, warmup: 12, moves: 72, readers: 6, downloads: 1, stalled: 3, spectators: 6 }
const { depth, warmup, moves, readers, downloads, stalled, spectators } = settings
const sides = ['corp', 'runner']
const now = () => performance.now()
const round = x => +x.toFixed(2)
const elapsed = t => now() - t

function summary(rows) {
  assert(rows.length)
  const sorted = rows.toSorted((a, b) => a - b)
  const q = p => round(sorted[Math.ceil(sorted.length * p) - 1])
  return { count: rows.length, p50: q(.5), p95: q(.95), p99: q(.99), max: q(1) }
}

// Process counters are sampled only outside timed requests. Mixed CPU covers
// the complete concurrent workload, including requests finishing after play.
function resources(before, after) {
  if (!before || !after) return
  return { cpuMs: after.cpuMs - before.cpuMs, startRssKiB: before.rssKiB, endRssKiB: after.rssKiB }
}

async function within(p, label) {
  let timer
  try {
    return await Promise.race([p, new Promise((_, reject) => {
      timer = setTimeout(() => reject(Error('Timed out waiting for ' + label)), 30_000)
    })])
  } finally {
    clearTimeout(timer)
  }
}

function hidden(hand) {
  assert(hand.every(c => !c.id && !c.seenId), 'Private hand was disclosed')
}

function spectator(snapshot, id) {
  assert.equal(snapshot.brief.id, id)
  assert(!snapshot.decklist && !snapshot.spectatorNames && !snapshot.watchKey)
  assert.equal(snapshot.view.actions.length, 0)
  for (const s of sides) hidden(snapshot.view[s].hand)
}

// No player in these rooms inspects a hand or reveals any cards. Keep both
// complete private hand lists in the comparison but never emit socket keys.
function facts({ id, boards }) {
  const { view, brief } = boards.corp
  // Import can advance the transport revision without making a decision.
  // Compare the actual gameplay trace and enforce sequence checks per lane.
  const state = { turn: view.turn, active: view.active, phase: view.phase, decision: view.decision, winner: brief.winner }
  for (const s of sides) {
    const seat = boards[s]
    assert.equal(seat.brief.id, id)
    assert.equal(seat.brief.revision, brief.revision)
    assert.equal(seat.view.side, s)
    assert.equal(seat.view.decision, view.decision)
    hidden(seat.view[s === 'corp' ? 'runner' : 'corp'].hand)
    const p = seat.view[s]
    assert(p.hand.every(c => c.id))
    state[s] = { clicks: p.clicks, credits: p.credits, points: p.points, deck: p.deck,
      hand: p.hand.map(c => c.id), discard: p.discard.map(c => c.id) }
  }
  return state
}

function choose(view) {
  for (const kind of ['keep', 'continue', 'credit', 'end-turn', 'discard', 'select']) {
    const action = view.actions.find(a => a.kind === kind)
    if (action) return action
  }
  throw Error('Unexpected fixture decision ' + view.phase + ' ' + view.actions.map(a => a.kind).join(','))
}

async function move(g, audience = [], concede = false) {
  const side = concede ? 'runner' : g.boards.corp.view.decision
  const before = g.boards[side]
  const request = { ...g.stamp(before), key: concede ? 'concede' : choose(before.view).key }
  const rev = request.revision + 1
  const seats = sides.map(s => g.players[s].next(rev))
  const watched = audience.map(p => nextRevision(p.ws, g.id, rev))
  const start = now()
  const ack = g.players[side].send('move', request).then(version => {
    assert.equal(version, rev)
    return elapsed(start)
  })
  const players = Promise.all(seats).then(([corp, runner]) => {
    g.boards = { corp, runner }
    return elapsed(start)
  })
  const [ackMs, seatsMs, delivered] = await within(Promise.all([ack, players, Promise.all(watched)]), 'revision ' + rev)
  const allMs = elapsed(start)
  for (const snapshot of delivered) spectator(snapshot, g.id)
  return { ackMs, seatsMs, allMs }
}

async function play(g, n, audience, completed) {
  const rows = [], positions = [facts(g)]
  const start = now()
  for (let i = 0; i < n; i++) {
    rows.push(await move(g, audience))
    positions.push(facts(g))
    completed?.()
  }
  const wall = elapsed(start)
  return {
    positions,
    metrics: {
      ackMs: summary(rows.map(x => x.ackMs)),
      bothSeatsMs: summary(rows.map(x => x.seatsMs)),
      ...(audience && { allViewersMs: summary(rows.map(x => x.allMs)) }),
      movesPerSecond: round(n * 1000 / wall),
    },
  }
}

async function createSolo({ store, server }) {
  const key = 'HardPlayer'
  const p = await server.peer(key)
  p.ws.terminate()
  const { id } = await store.create({
    corp: { ...peerSeat(key), deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: difficulty[2], ready: true, deck: decks['starter-runner'] },
  }, 'Skirmish', { level: 2, seed: 'mixed-skirmish' })
  return { id, key }
}

// Drive one full opponent turn using only received pushes. No extra reads
// should hide a lost notification or distort unrelated move timings.
async function opponent(p, id, board, completed) {
  const { stamp } = session(id)
  const start = now()
  let decisions = 0
  const first = board.brief.revision
  for (let i = 0; i < 40; i++) {
    if (board.botError) throw Error(board.botError)
    if (board.brief.winner || board.view.turn > 1 && board.view.active === 'corp') break
    const human = board.view.decision === 'corp'
    const next = nextPush(p.ws, ({ snapshot: s }) => s?.brief.id === id && s.brief.revision > board.brief.revision ? s : undefined)
    if (human) {
      const action = choose(board.view)
      await p.send('move', { ...stamp(board), key: action.key })
      decisions++
    }
    board = await within(next, 'Skirmish update')
    if (!human) completed()
  }
  assert(board.brief.winner || board.view.turn > 1, 'No full opponent turn')
  const aiRevisions = board.brief.revision - first - decisions
  assert(aiRevisions > 0)
  return { aiRevisions, humanMoves: decisions, gameMs: round(elapsed(start)) }
}

function read(p, match, perspective) {
  const start = now()
  return p.send('replay', { match, perspective, formatVersion: playbackVersion }).then(file => {
    const ms = elapsed(start)
    assert.equal(file.perspective, perspective)
    assert.equal(file.steps.length, depth + 2)
    return { file, ms }
  })
}

async function repeated(p, id, side, completed) {
  const rows = []
  for (let i = 0; i < downloads; i++) {
    rows.push(await read(p, id, side))
    completed()
  }
  return rows
}

function checkTape(file, positions) {
  const { views } = restorePlayback(file)
  assert.equal(views.at(-1).winner, 'corp')
  const side = file.perspective
  for (const [i, v] of views.entries()) {
    hidden(v[side === 'corp' ? 'runner' : 'corp'].hand)
    assert.deepEqual(v[side].hand.map(c => c.id), positions[i][side].hand)
  }
}

async function immutable(f, lane, matches) {
  const steps = lane === 'rust' ? 'native_steps' : 'steps'
  return (await f.db.query('SELECT id, rev, parent, xmin FROM ' + steps + ' WHERE id=ANY($1) ORDER BY id, rev', [matches])).rows
}

async function run(t, lane, roundNumber) {
  let solo
  const seed = 'mixed-live-' + roundNumber
  const f = await fixture(t, {
    lane, count: 5, timing: 'smart', spectators: true,
    seeds: [seed, seed, 'mixed-spectated', 'mixed-cold', 'mixed-tape'],
    beforeImport: async setup => { solo = await createSolo(setup) },
  })
  const [idle, loaded, watched, cold, archive] = f.games
  const sockets = []
  const join = async key => {
    const p = await f.server.peer(key)
    sockets.push(p.ws)
    return p
  }
  try {
    assert.deepEqual(facts(idle), facts(loaded))
    const [, tape] = await Promise.all([play(cold, depth), play(archive, depth)])
    await move(archive, [], true)
    tape.positions.push(facts(archive))
    const saved = await immutable(f, lane, [cold.id, archive.id])
    assert.equal(saved.length, 2 * depth + 3)
    const before = cold.boards
    // Neither deep branch is opened in the new process before measurement.
    // Prepare the unrelated live seats first so first-watch timings and
    // steady-state move costs are measured separately.
    await f.restart()
    const reopen = async game => {
      const start = now()
      await f.rejoin(game)
      const ms = round(elapsed(start))
      await play(game, warmup)
      return ms
    }
    const idleWatch = await reopen(idle)
    const idleStart = f.resources()
    const baseline = await play(idle, moves)
    const idleResources = resources(idleStart, f.resources())
    const loadedWatch = await reopen(loaded)
    await reopen(watched)
    const crowd = []
    for (let i = 0; i < spectators; i++) {
      const p = await join('Observer' + i)
      const first = await p.send('spectate', { match: watched.id, watchKey: watched.boards.corp.watchKey })
      spectator(first, watched.id)
      crowd.push(p)
    }
    const player = await join(solo.key)
    const skirmish = await session(solo.id).watch(player)
    assert.equal(skirmish.view.decision, 'corp')
    const clients = await Promise.all(Array.from({ length: readers }, async (_, i) => {
      const side = sides[i % sides.length]
      return { side, peer: await f.alias(archive, side) }
    }))
    const slow = await f.alias(archive, 'runner')
    // Pause only this fully authenticated TCP reader and enqueue a
    // bounded number of real replay requests.
    slow.ws.pause()
    let drained = 0
    // Count actual concurrent progress. A faster foreground can finish before
    // the full AI turn or before either reader has finished all downloads.
    const progress = { replayReads: 0, spectatorMoves: 0, aiRevisions: 0 }
    const mixedStart = f.resources()
    const start = now()
    const pending = Promise.all(Array.from({ length: stalled }, async () => {
      const row = await read(slow, archive.id, 'runner')
      drained++
      return row
    }))
    const reconnect = f.rejoin(cold).then(() => {
      const ms = round(elapsed(start))
      for (const side of sides)
        assert(isDeepStrictEqual(cold.boards[side].view, before[side].view), side + ' view changed on cold reconnect')
      return ms
    })
    const readersDone = Promise.all(clients.map(({ peer, side }) =>
      repeated(peer, archive.id, side, () => progress.replayReads++))).then(rows => {
      return { rows: rows.flat(), doneMs: elapsed(start) }
    })
    const background = opponent(player, solo.id, skirmish, () => progress.aiRevisions++)
    const fanout = play(watched, moves, crowd, () => progress.spectatorMoves++)
    const foreground = play(loaded, moves).then(result => {
      const doneMs = elapsed(start)
      assert.equal(drained, 0, 'The paused client was still consuming replays')
      slow.ws.resume()
      return { ...result, doneMs, duringForeground: { ...progress } }
    })
    const [deepMs, files, ai, published, result, buffered] = await within(
      Promise.all([reconnect, readersDone, background, fanout, foreground, pending]), 'mixed socket workloads')
    const mixedResources = resources(mixedStart, f.resources())
    assert.equal(drained, stalled)
    assert.deepEqual(result.positions, baseline.positions, 'Load changed unrelated play')
    assert.deepEqual(await immutable(f, lane, [cold.id, archive.id]), saved, 'Read mutated the recording')
    // Deserialize after timing, to keep synchronous browser restoration
    // work on the load generator out of the reported socket measurements.
    for (const side of sides) {
      const rows = files.rows.filter(row => row.file.perspective === side)
      assert.equal(rows.length, readers * downloads / sides.length)
      checkTape(rows[0].file, tape.positions)
      for (const row of rows.slice(1))
        assert(isDeepStrictEqual(row.file, rows[0].file), 'Repeated replay changed')
      if (side === 'runner') {
        for (const row of buffered)
          assert(isDeepStrictEqual(row.file, rows[0].file), 'Stalled replay changed')
      }
    }
    const bytes = Buffer.byteLength(JSON.stringify(buffered[0].file))
    const load = {
      lane, pair: roundNumber, idleJoinMs: idleWatch, loadedJoinMs: loadedWatch, coldJoinMs: deepMs,
      idle: baseline.metrics, loaded: result.metrics, spectatorTable: published.metrics,
      replayMs: summary(files.rows.map(r => r.ms)), ai, stalledReplies: drained,
      stalledDecodedBytes: bytes * drained, idleResources, mixedResources,
      readersDoneMs: round(files.doneMs), foregroundDoneMs: round(result.doneMs),
      spectatorDeliveries: moves * spectators, duringForeground: result.duringForeground,
    }
    // Submit the pre-restart signed choice over the reauthenticated sockets.
    // Do this after checking that reads alone left both histories untouched.
    const resumed = { ...cold, boards: before }
    await move(resumed)
    console.log(JSON.stringify(load))
    return [result.positions, published.positions, tape.positions, facts(cold), facts(resumed)]
  } finally {
    for (const ws of sockets) ws.terminate()
    await f.close()
  }
}

test('mixed socket load preserves seats, spectator privacy, signed recovery and replay', { timeout: 600_000 }, async t => {
  console.log(JSON.stringify({ settings, pairs }))
  for (let i = 0; i < pairs; i++) {
    const lanes = values.lane ? [values.lane] : i % 2 ? ['rust', 'ts'] : ['ts', 'rust']
    let expected
    for (const lane of lanes) {
      const positions = await run(t, lane, i)
      if (expected) assert.deepEqual(positions, expected, 'Paired lanes diverged')
      expected = positions
    }
  }
})
