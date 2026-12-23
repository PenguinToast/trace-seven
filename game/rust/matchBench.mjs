// From game/ with a --release --features native trace7-server:
// env -u DATABASE_URL -u TEST_DATABASE_URL ./with-bun ./postgres run node --experimental-strip-types rust/matchBench.mjs [pairs] [moves] [smart|manual] [--debug] [--board]
// Two signed WebSocket peers per server. Each server restarts against its
// own disposable schema. Use the native test deal as a private fixture for
// the TypeScript reference so every pair starts with identical cards.
import assert from 'node:assert/strict'
import { randomInt } from 'node:crypto'
import { lstatSync } from 'node:fs'
import { resolve } from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { isDeepStrictEqual } from 'node:util'
import { decks, cards } from '../catalog.ts'
import { restorePlayback } from '../engine/playback.ts'
import { applyBoard } from '../engine/playbackDelta.ts'
import { playbackVersion } from '../protocol.ts'
import { matchStore } from '../server/matchStore.ts'
import { saveTiming } from '../server/accounts/timing.ts'
import { localServer, nextRevision, peerSeat, session } from '../tests/server/testServer.ts'

const timing = process.argv[4] ?? 'smart'
if (!['smart', 'manual'].includes(timing)) throw Error('Use smart or manual priority')
const pairs = Number(process.argv[2] ?? 4), moves = Number(process.argv[3] ?? 100)
if (!Number.isInteger(pairs) || pairs < 1 || pairs > 20 || !Number.isInteger(moves) || moves < 21 || moves > 250)
  throw Error('Expected 1–20 process pairs and 21–250 moves per pair')
const game = fileURLToPath(new URL('../', import.meta.url))
const socket = resolve(game, '.postgres')
const address = new URL(process.env.DATABASE_URL || 'about:blank')
if (process.versions.bun || process.env.TEST_DATABASE_URL || address.protocol !== 'postgresql:' ||
    address.host !== 'localhost:55431' || address.username !== 'nr_game' || address.password ||
    address.pathname !== '/netrunner' || address.searchParams.get('host') !== socket ||
    [...address.searchParams].length !== 1 || !lstatSync(socket).isDirectory())
  throw Error('Expected the private PostgreSQL socket of this checkout. Unset both database URLs and run via ./postgres run node.')
const board = process.argv.includes('--board')
const profile = process.argv[5] === '--debug' ? 'debug' : 'release'
const binary = resolve(process.env.CARGO_TARGET_DIR || resolve(game, 'rust/target'), profile, 'trace7-server')
for (const key of Object.keys(process.env))
  if (key.startsWith('TRACE7_') || key.startsWith('OTEL_')) delete process.env[key]
const sides = ['corp', 'runner']
const users = { corp: 'North', runner: 'South' }
const build = lstatSync(binary).mtimeMs
const samples = { typescript: [], native: [] }
const choices = {}
const bytes = { native: [], typescript: [] }
const physical = { native: [], typescript: [] }
const reads = { native: [], typescript: [] }
const seekRevisions = []
const relations = { native: 'native_steps', typescript: 'steps' }

function selectServer(kind) {
  if (kind === 'native') process.env.TRACE7_SERVER = binary
  else delete process.env.TRACE7_SERVER
}

async function start(t, kind) {
  selectServer(kind)
  const server = await localServer(t, { TRACE7_BACKEND: kind === 'native' ? 'native' : '' })
  return connect(server, kind)
}

async function connect(server, kind) {
  const { db, peer } = server
  const players = { corp: await peer(users.corp), runner: await peer(users.runner) }
  if (timing === 'manual') {
    for (const side of sides) await saveTiming(db, peerSeat(users[side]).owner, side, { manualWindows: true })
  }
  const disconnect = () => sides.forEach(side => players[side].ws.terminate())
  return { db, players, server, disconnect, times: samples[kind] }
}

async function freshDeal(table) {
  const { players: { corp, runner }, times } = table
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true })
  await runner.send('join', { room, side: 'runner' })
  for (const side of sides) await table.players[side].send('deck', { room, deck: decks['starter-' + side] })
  await corp.send('ready', { room, ready: true })
  const start = performance.now()
  await runner.send('ready', { room, ready: true })
  times.push({ stage: 'ready', ms: performance.now() - start })
  const { match } = await corp.send('inspect', { room })
  table.id = match
  await opening(table, 'newWatch')
  times.push({ stage: 'readyToWatch', ms: performance.now() - start })
}

async function pairedReference(table, native) {
  const { db } = table
  const { rows: [row] } = await native.db.query("SELECT data->>'seed' AS seed FROM native_matches WHERE id=$1", [native.id])
  const seed = row.seed
  assert(seed)
  const store = matchStore(db)
  const room = 'timing'
  const seats = {}
  for (const side of sides) seats[side] = { ...peerSeat(users[side]), deck: decks['starter-' + side] }
  const { id } = await store.create(seats, 'Timing', { room, seed })
  await store.saveRoom({ id: room, format: 'starter', seats, private: true, title: 'Timing', match: id })
  table.id = id
  return seed
}

async function opening(table, stage) {
  table.times.push({ stage, ms: await watchBoth(table, 0) })
}

async function watchBoth(table, revision) {
  const { players, id } = table
  const { watch } = session(id)
  const start = performance.now()
  const [corp, runner] = await Promise.all([watch(players.corp), watch(players.runner)])
  const ms = performance.now() - start
  assert.equal(corp.brief.revision, revision)
  assert.equal(runner.brief.revision, revision)
  assert.equal(corp.view.side, 'corp')
  assert.equal(runner.view.side, 'runner')
  table.boards = { corp, runner }
  return ms
}

// A read must leave every persisted revision untouched, even when the
// server has no in-process state. xmin also catches identical rewrites.
async function revisions(table, name) {
  const { rows } = await table.db.query(`SELECT rev,parent,xmin FROM ${relations[name]} WHERE id=$1 ORDER BY rev`, [table.id])
  return rows
}

async function recover(table, name) {
  const before = table.boards
  const saved = await revisions(table, name)
  assert.equal(saved.length, moves + 1)
  table.disconnect()
  selectServer(name)
  const start = performance.now()
  await table.server.restart()
  const restart = performance.now() - start
  Object.assign(table, await connect(table.server, name))
  const deepResume = await watchBoth(table, moves)
  const { stamp } = session(table.id)
  for (const side of sides) {
    assert.deepEqual(stamp(table.boards[side]), stamp(before[side]))
    // Check the complete private menu without printing signed choices on failure.
    assert(isDeepStrictEqual(table.boards[side].view, before[side].view), `${name} ${side} changed on recovery`)
  }
  assert.deepEqual(await revisions(table, name), saved)
  return { restart, deepResume }
}

// Fetch the board at one revision, including its parent for context.
// This times the socket log operation, not the underlying DB seek.
async function archives(table, name, expected, revision) {
  const saved = await revisions(table, name)
  const { branch } = table.boards.corp.brief
  const match = table.id
  const start = performance.now()
  const pages = await Promise.all(sides.map(side => table.players[side].send('log',
    { match, branch, revision, after: revision - 1, details: true })))
  const logSeek = performance.now() - start
  const seek = {}
  for (const [i, { previous, steps }] of pages.entries()) {
    assert.equal(previous.step, revision - 1)
    assert.equal(steps.length, 1)
    assert.equal(steps[0].step, revision)
    const view = applyBoard(previous.board, steps[0].board)
    assert.equal(view.side, sides[i])
    seek[sides[i]] = { view }
  }
  assert.deepEqual(facts({ boards: seek }), expected[revision])
  const begin = performance.now()
  const files = await Promise.all(sides.map(side => table.players[side].send('replay',
    { match, perspective: side, formatVersion: playbackVersion })))
  const replay = performance.now() - begin
  const [corp, runner] = files.map((file, i) => {
    assert.equal(file.perspective, sides[i])
    assert.equal(file.branch, branch)
    assert.equal(file.steps.length, moves + 2)
    return restorePlayback(file).views
  })
  for (let step = 0; step < expected.length; step++) {
    const boards = { corp: { view: corp[step] }, runner: { view: runner[step] } }
    assert.deepEqual(facts({ boards }), expected[step], `${name} replay mismatch at step ${step}`)
  }
  for (const views of [corp, runner]) assert.equal(views.at(-1).winner, 'corp')
  assert.deepEqual(await revisions(table, name), saved)
  return { logSeek, replay }
}

async function move(table, side, index, step) {
  const { players, id, boards, times } = table
  const before = boards[side]
  const key = index < 0 ? 'concede' : before.view.actions[index].key
  const request = { ...session(id).stamp(before), key }
  const revision = request.revision + 1
  const north = nextRevision(players.corp.ws, id, revision)
  const south = nextRevision(players.runner.ws, id, revision)
  const start = performance.now()
  const ack = players[side].send('move', request).then(rev => ({ rev, time: performance.now() }))
  const [reply, corp, runner] = await Promise.all([ack, north, south])
  const ms = performance.now() - start
  assert.equal(reply.rev, revision)
  assert.equal(corp.view.side, 'corp')
  assert.equal(runner.view.side, 'runner')
  assert.equal(corp.view.decision, runner.view.decision)
  const stage = index < 0 ? 'terminal' : step === 0 ? 'first' : step < 20 ? 'warmup' : 'warm'
  times.push({ stage, ms, ack: reply.time - start })
  table.boards = { corp, runner }
}

// Compare game facts, never opaque choice signatures or localized labels.
function facts({ boards }) {
  const { turn, active, decision, phase } = boards.corp.view
  const run = boards.corp.view.run
  const installed = ({id, rezzed, counters}) => [id, !!rezzed, counters]
  return [turn, active, decision, phase, run?.server,
    boards.corp.view.servers.map(s => [s.id, s.ice.map(installed), s.root.map(installed)]),
    boards.runner.view.rig.map(installed), ...sides.map(side => {
    const player = boards[side].view[side]
    assert(player.hand.every(c => typeof c.id === 'string'))
    return [player.credits, player.clicks, player.deck, player.points, player.hand.map(c => c.id),
      player.discard.map(c => c.id), player.scored.map(c => c.id)]
  })]
}

// Develop a board while retaining identical decisions across the two
// servers. Use legal offers, including the printed target server. Leave
// Archives and R&D clear so a run can be compared across random deals.
function develop(view) {
  const play = view.actions.filter(a => a.kind === 'play')
  const money = play.find(a => ['hedge_fund', 'government_subsidy', 'sure_gamble'].includes(a.id))
  if (money) return money
  if (view.side === 'corp') {
    const hq = view.servers.find(s => s.id === 'hq')
    return play.find(a => a.server === 'new' && ['agenda', 'asset'].includes(cards[a.id].type))
      ?? play.find(a => a.server === 'hq' && cards[a.id].type === 'ice' && !hq.ice.length)
      ?? view.actions.find(a => a.kind === 'rez' && a.id === 'nico_campaign')
  }
  return play.find(a => !a.replaces && !view.rig.some(c => c.id === a.id) &&
    ['hardware', 'resource', 'program'].includes(cards[a.id].type) &&
    (cards[a.id].type !== 'program' || view.runner.memory < 3))
}

function summary(values) {
  values.sort((a, b) => a - b)
  const n = values.length, mean = values.reduce((sum, x) => sum + x, 0) / n
  const mid = (n - 1) / 2
  return { n, mean: +mean.toFixed(3), median: +((values[Math.floor(mid)] + values[Math.ceil(mid)]) / 2).toFixed(3),
    p95: +values[Math.ceil(n * .95) - 1].toFixed(3), perSecond: +(1000 / mean).toFixed(1) }
}

test('Matched two-seat move timing', { timeout: 180000 }, async t => {
  for (let i = 0; i < pairs; i++) await t.test('Pair ' + (i + 1), { timeout: 30000 }, async t => {
    assert.equal(lstatSync(binary).mtimeMs, build, 'Native build changed during benchmark')
    const order = i % 2 ? ['native', 'typescript'] : ['typescript', 'native']
    const tables = {}
    for (const kind of order) tables[kind] = await start(t, kind)
    // Measure fresh game creation through identical room and ready requests.
    // Each server chooses its own random seed. Then close both servers and
    // reopen the same deal in cold processes for a strict move comparison.
    for (const kind of order) {
      await freshDeal(tables[kind])
      tables[kind].disconnect()
    }
    await tables.typescript.server.stop()
    tables.typescript = await start(t, 'typescript')
    const { typescript, native } = tables
    const seed = await pairedReference(typescript, native)
    selectServer('native')
    await native.server.restart()
    Object.assign(native, await connect(native.server, 'native'))
    for (const kind of order) await opening(tables[kind], 'resume')
    // Spend the remaining clicks on credits. Skip the second run after a
    // three-point steal so the six-point starter game cannot finish early.
    const targets = ['archives', 'rd']
    const expected = []
    let ran
    for (let step = 0; step < moves; step++) {
      expected.push(facts(native))
      assert.deepEqual(expected[step], facts(typescript), `Gameplay mismatch at step ${step} (${seed})`)
      const side = native.boards.corp.view.decision
      const { actions, turn } = native.boards[side].view
      const target = ran !== turn && native.boards.runner.view.runner.points < 3 && targets[0]
      const action = actions.find(a => target && a.kind === 'run' && a.server === target)
        ?? actions.find(a => a.access === 'steal' || a.access === 'leave')
        ?? actions.find(a => a.kind === 'choice' && ['access', 'order'].includes(a.pickPurpose))
        ?? (board ? develop(native.boards[side].view) : undefined)
        ?? ['keep', 'continue', 'credit', 'end-turn', 'select'].map(k => actions.find(a => a.kind === k)).find(Boolean)
      assert(action, 'Unexpected decision at step ' + step + ': ' + actions.map(a => a.kind))
      const { kind, access, server } = action
      if (kind === 'run') {
        targets.shift()
        ran = turn
      }
      choices[access ?? kind] = (choices[access ?? kind] ?? 0) + 1
      for (const name of order) {
        const table = tables[name]
        const index = table.boards[side].view.actions.findIndex(a => a.kind === kind &&
          a.access === access && a.server === server && a.id === action.id &&
          a.pickPurpose === action.pickPurpose &&
          (!action.card || a.card === action.card))
        if (index < 0) {
          // Only the disposable deal and identifying terms, never a signature.
          const terms = ({kind, id, access, card, pickPurpose, server}) =>
            ({kind, id, access, card, pickPurpose, server})
          const choices = table.boards[side].view.actions.map(terms)
          assert.fail(`Missing ${kind} at step ${step} in ${name} (${seed}): ` +
            JSON.stringify({wanted: terms(action), choices}))
        }
        await move(table, side, index, step)
      }
    }
    expected.push(facts(native))
    assert.deepEqual(expected.at(-1), facts(typescript))
    if (moves >= 100) {
      assert(native.boards.corp.view.turn > 1)
      assert(!targets.length || native.boards.runner.view.runner.points >= 3)
    }
    // Request the same random non-head revision from both engines in
    // the final quarter of each branch. Keep reads outside move timings.
    const revision = randomInt(Math.ceil(moves * .75), moves)
    seekRevisions.push(revision)
    for (const name of order) {
      const table = tables[name]
      const resume = await recover(table, name)
      await move(table, 'runner', -1, moves)
      assert.equal(table.boards.corp.brief.winner, 'corp')
      const rows = relations[name]
      // Each measured schema holds only the paired game in this relation.
      const result = await table.db.query(`SELECT count(*) AS n, sum(octet_length(frame)) AS bytes,
        pg_relation_size('${rows}') AS heap, max(octet_length(frame)) AS largest,
        count(*) FILTER (WHERE octet_length(frame) > 1980) AS large,
        pg_table_size('${rows}') AS storage, pg_indexes_size('${rows}') AS indexes,
        pg_total_relation_size('${rows}') AS total FROM ${rows} WHERE id=$1`, [table.id])
      assert.equal(Number(result.rows[0].n), moves + 2)
      bytes[name].push(Number(result.rows[0].bytes))
      const { heap, storage, indexes, total, largest, large } = result.rows[0]
      physical[name].push({
        heap: Number(heap), table: Number(storage), indexes: Number(indexes), total: Number(total),
        largest: Number(largest), above1980: Number(large),
      })
      reads[name].push({ ...resume, ...await archives(table, name, [...expected, facts(table)], revision) })
      table.disconnect()
    }
  })
  assert.equal(lstatSync(binary).mtimeMs, build, 'Native build changed during benchmark')
  assert.equal(samples.native.length, pairs * (moves + 5))
  assert.equal(samples.typescript.length, samples.native.length)
  console.log(JSON.stringify({ pairs, moves, timing, profile, board, choices, bytes, physical, seekRevisions, build: new Date(build) }))
  for (const [name, series] of Object.entries(samples)) {
    const metrics = {}
    for (const stage of ['ready', 'newWatch', 'readyToWatch', 'resume', 'first', 'warm', 'terminal']) {
      const rows = series.filter(r => r.stage === stage)
      if (rows.length) metrics[stage] = summary(rows.map(r => r.ms))
      if (stage === 'warm') metrics.warmAck = summary(rows.map(r => r.ack))
    }
    assert.equal(reads[name].length, pairs)
    for (const stage of ['restart', 'deepResume', 'logSeek', 'replay'])
      metrics[stage] = summary(reads[name].map(row => row[stage]))
    console.log(JSON.stringify({ name, pairs, moves, metrics }))
  }
})
