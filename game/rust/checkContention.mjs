// From game/ with DATABASE_URL and TEST_DATABASE_URL unset:
// node --experimental-strip-types rust/checkContention.mjs rust [--metrics]
// Run rust-baseline from the matching Rust checkout to measure stalls.
// Both lanes start a private Postgres cluster.
import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import { once } from 'node:events'
import { setTimeout as delay } from 'node:timers/promises'
import test from 'node:test'
import pg from 'pg'
import { fixture } from '../bench/socketThroughput/fixture.mjs'
import { prepareOpenings } from './seeded.mjs'
import { peerSeat } from '../tests/server/testServer.ts'
import { collect } from './contentionMetrics.mjs'

const writers = 10 // More than eight connections in the native pool.
const cases = [
  { kind: 'match', games: 1, crossSeat: true },
  { kind: 'account', games: 1 },
  { kind: 'receipts', games: 1 },
  { kind: 'account', games: writers },
  { kind: 'receipts', games: writers },
]
const deadline = 1500 // Well below the reference server's five-second lock timeout.
const diagnostics = process.argv.slice(2).includes('--metrics')
const lanes = process.argv.slice(2).filter(arg => arg !== '--metrics')
if (diagnostics) {
  if (!lanes.length) lanes.push('rust')
  assert.deepEqual(lanes, ['rust'], 'Metrics require the native server with native-metrics enabled')
} else if (!lanes.length) lanes.push('ts', 'rust')
else assert(lanes.length === 1 && ['ts', 'rust', 'rust-baseline'].includes(lanes[0]), 'Expected ts, rust or rust-baseline')
if (lanes.some(lane => lane !== 'ts')) prepareOpenings()

const ms = n => Math.round(n * 10) / 10
const owner = game => peerSeat(game.keys.corp).owner
const keep = game => {
  const board = game.boards.corp
  const key = board.view.actions.find(a => a.kind === 'keep')?.key
  assert(key, 'Expected an opening mulligan decision')
  return { ...game.stamp(board), key }
}

// Include indirect waiters. For example, later moves can wait on the
// first command's receipt lock while it waits for our match row.
async function blockedWriters(db, blocker, kind) {
  const { rowCount } = await db.query(`
    WITH RECURSIVE waits AS (
      SELECT pid, locktype, pg_blocking_pids(pid) AS blocked_by
      FROM pg_locks WHERE NOT granted
    ), chain(pid) AS (
      SELECT pid FROM waits WHERE $1::int=ANY(blocked_by) AND locktype=$2
      UNION
      SELECT w.pid FROM waits w JOIN chain c ON c.pid=ANY(w.blocked_by)
    )
    SELECT pid FROM chain`, [blocker.processID, kind === 'match' ? 'transactionid' : 'advisory'])
  return rowCount
}

// First prove that a writer reached the database. Pongs on each competing
// socket put their commands ahead of the unrelated move on the wire, even
// if the server queues them before acquiring a connection.
async function waitForWriter(db, blocker, kind) {
  const until = performance.now() + deadline
  do {
    if (await blockedWriters(db, blocker, kind)) return
    await delay(5)
  } while (performance.now() < until)
  assert.fail('No writer reached the held ' + kind + ' lock')
}

async function flush(peer) {
  const pong = once(peer.ws, 'pong', { signal: AbortSignal.timeout(deadline) })
  peer.ws.ping()
  await pong
}

async function locked(f, prefix, kind, game, visit) {
  const lock = new pg.Client({ connectionString: f.url })
  await lock.connect()
  try {
    await lock.query('BEGIN')
    if (kind === 'match') {
      const row = await lock.query('SELECT FROM ' + prefix + 'matches WHERE id=$1 FOR UPDATE', [game.id])
      assert.equal(row.rowCount, 1)
    } else {
      await lock.query(`SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || $1 || $2,0))`,
        [':' + kind + ':', owner(game)])
    }
    await visit(lock)
  } finally {
    try {
      await lock.query('ROLLBACK')
    } finally {
      await lock.end()
    }
  }
}

// Compare the durable decision and the exact successful receipt. A retry
// must leave even the original receipt tuple untouched.
async function saved(db, prefix, game) {
  const { rows: [head] } = await db.query(`
    SELECT (data::jsonb->>'revision')::int AS revision,
           (data::jsonb->>'branch')::int AS branch, (data::jsonb->>'head')::int AS head,
           (SELECT count(*)::int FROM ${prefix}steps WHERE id=$1) AS steps,
           (SELECT jsonb_object_agg(id, xmin::text) FROM receipts WHERE owner=$2) AS receipts,
           (SELECT count(*)::int FROM receipts WHERE owner=$3) AS rival
    FROM ${prefix}matches WHERE id=$1`, [game.id, owner(game), peerSeat(game.keys.runner).owner])
  assert(head)
  return { ...head, receipts: head.receipts ?? {} }
}

function committed(before, after, ids) {
  assert.equal(after.branch, before.branch)
  assert.equal(after.revision, before.revision + 1)
  assert.equal(after.head, after.revision)
  assert.equal(after.steps, before.steps + 1)
  assert.equal(after.rival, before.rival)
  assert.deepEqual(Object.keys(after.receipts).sort(), [...Object.keys(before.receipts), ...ids].sort())
}

// Servers publish to all of an account's tabs so the game list updates.
// Demand exactly one broadcast for each authorized match on every tab.
// A watch request could fetch the right board while hiding a lost push.
function monitor(games, side, peer, watched = games[0]) {
  const pushes = []
  const refusals = new Map()
  const expectedBoards = new Map(games.map(g => {
    assert.equal(peer.token, g.keys[side])
    return [g.id, g.boards[side]]
  }))
  const arrived = new Map()
  peer.ws.on('message', bytes => {
    const frame = JSON.parse(bytes.toString())
    if (frame.error) refusals.set(frame.id, pushes.at(-1))
    const { snapshot } = frame
    if (!snapshot) return
    const { id, revision } = snapshot.brief
    if (!arrived.has(id) && revision === expectedBoards.get(id)?.brief.revision + 1) arrived.set(id, performance.now())
    pushes.push(snapshot)
  })
  function check(expected, stale = []) {
    // A stale request also gets a private refresh before its refusal.
    // Pair it by request and socket. The normal broadcast can arrive later.
    const refreshes = new Set()
    for (const { id, match } of stale) {
      if (!refusals.has(id) || watched.id !== match) continue
      const board = refusals.get(id)
      assert.equal(board?.brief.id, match, 'Missing refresh before stale refusal')
      assert.equal(board.brief.revision, watched.boards[side].brief.revision + 1)
      assert(!refreshes.has(board), 'Missing separate refresh for each stale refusal')
      refreshes.add(board)
    }
    const advances = new Map()
    for (const snapshot of pushes) {
      const { brief, view } = snapshot
      const initial = expectedBoards.get(brief.id)
      assert(initial, 'Foreign match delivered')
      assert.equal(brief.branch, initial.brief.branch)
      assert.equal(view.side, side, 'Foreign perspective delivered')
      const rival = side === 'corp' ? 'runner' : 'corp'
      assert.deepEqual(view[side].hand.map(c => c.id), initial.view[side].hand.map(c => c.id))
      assert(view[rival].hand.length > 0 && view[rival].hand.every(c => !c.id), 'Opponent hand exposed')
      assert(!view.corp.deckOrder && !view.runner.deckOrder)
      if (refreshes.has(snapshot)) continue
      assert(!advances.has(brief.id), 'Duplicate or backward board')
      if (brief.revision === initial.brief.revision) continue
      assert.equal(brief.revision, initial.brief.revision + 1)
      assert.equal(view.actions.some(a => a.kind === 'keep'), side === 'runner')
      advances.set(brief.id, snapshot)
    }
    assert.equal(advances.size, expected * games.length, 'Missing or premature board')
    for (const refresh of refreshes) {
      const broadcast = advances.get(refresh.brief.id)
      assert.equal(refresh.step, broadcast.step)
      assert.deepEqual(refresh.view, broadcast.view)
    }
  }
  return { check, arrived: () => arrived.size === games.length && Math.max(...arrived.values()) }
}

function submit(peer, plan) {
  const id = randomUUID()
  const attempt = { id, match: plan.match }
  attempt.done = peer.send('move', plan, id).then(
    value => { attempt.value = value },
    error => { attempt.error = error },
  ).finally(() => { attempt.at = performance.now() })
  return attempt
}

async function scenario(f, lane, { kind, crossSeat }, blocked, other) {
  const prefix = lane === 'ts' ? '' : 'native_'
  const [hot] = blocked
  const plan = keep(hot)
  const tabs = blocked.map(game => game.players.corp)
  while (tabs.length < writers) {
    const tab = await f.alias(hot, 'corp')
    assert.deepEqual(hot.stamp(await hot.watch(tab)), hot.stamp(hot.boards.corp))
    tabs.push(tab)
  }
  const observed = [
    ...tabs.map((tab, i) => monitor(blocked, 'corp', tab, blocked[i] ?? hot)),
    ...blocked.map(game => monitor([game], 'runner', game.players.runner)),
  ]
  const seats = ['corp', 'runner'].map(side => monitor([other], side, other.players[side]))
  const capture = async () => {
    const rows = []
    for (const game of blocked) rows.push(await saved(f.db, prefix, game))
    return rows
  }
  const before = await capture()
  const prior = await saved(f.db, prefix, other)
  const attempts = []
  let independent, start, released, persisted, overlap, opposed, dbWaiters
  const drained = () => independent.at && seats.every(s => s.arrived())
  await locked(f, prefix, kind, hot, async lock => {
    attempts.push(submit(tabs[0], plan))
    await waitForWriter(f.db, lock, kind)
    // Another authenticated seat races with the Corp's signed choice.
    // It must never be authorized, even if its transaction gets there first.
    if (crossSeat) opposed = submit(hot.players.runner, plan)
    for (let i = 1; i < tabs.length; i++) attempts.push(submit(tabs[i], blocked[i] ? keep(blocked[i]) : plan))
    await Promise.all((crossSeat ? [...tabs, hot.players.runner] : tabs).map(flush))
    start = performance.now()
    independent = submit(other.players.corp, keep(other))
    // Bound the held interval, including the serial TS baseline. Observe
    // the original pushes directly, without polling the server for a board.
    while (!drained() && performance.now() - start < deadline) await delay(5)
    overlap = !!drained()
    const unrelated = await saved(f.db, prefix, other)
    persisted = unrelated.revision !== prior.revision
    if (persisted) committed(prior, unrelated, [independent.id])
    else assert.deepEqual(unrelated, prior)
    if (overlap) {
      assert.equal(independent.value, prior.revision + 1)
      assert(persisted)
      for (const s of seats) s.check(1)
    }
    assert.deepEqual(await capture(), before)
    assert(attempts.every(a => !a.at), 'Blocked command returned before release')
    for (const board of observed) board.check(0)
    dbWaiters = await blockedWriters(f.db, lock, kind)
    assert(dbWaiters > 0, 'Writer left the lock queue before release')
    released = performance.now()
  })

  await Promise.all([...attempts, independent].map(a => a.done))
  if (opposed) {
    await opposed.done
    assert(opposed.error, 'Corp key accepted from the Runner seat')
  }
  if (independent.error) throw independent.error
  assert.equal(independent.value, prior.revision + 1)
  const successful = attempts.filter(a => !a.error)
  assert.equal(successful.length, blocked.length, 'Exactly one contending decision must commit per game')
  const [winner] = successful
  for (const [i, attempt] of successful.entries()) assert.equal(attempt.value, before[i].revision + 1)
  const until = performance.now() + 5000
  while (!drained() || observed.some(o => !o.arrived())) {
    assert(performance.now() < until, 'Missed live delivery after releasing lock')
    await delay(5)
  }
  const after = await capture()
  const ids = successful.map(a => a.id)
  for (const [i, row] of after.entries()) committed(before[i], row, ids)
  committed(prior, await saved(f.db, prefix, other), [independent.id])
  const retry = tabs[(attempts.indexOf(winner) + 1) % tabs.length]
  assert.equal(await retry.send('move', plan, winner.id), winner.value)
  // The wire exposes no rejection code. Compare to a fresh rejection of
  // the same stale offer, independent of the localized error wording.
  const stale = submit(retry, plan)
  await stale.done
  assert(stale.error)
  for (const a of attempts) if (a.error) assert.equal(a.error.message, stale.error.message)
  await assert.rejects(retry.send('move', { ...plan, key: 'concede' }, winner.id))
  assert.deepEqual(await capture(), after)
  const refusals = lane === 'rust'
    ? [...attempts, opposed, stale].filter(a => a?.error?.message === stale.error.message)
    : []
  for (const board of [...observed, ...seats]) board.check(1, refusals)
  const report = {
    lane, lock: kind, games: blocked.length, writers, dbWaiters,
    committedWhileLocked: persisted, deliveredWhileLocked: overlap,
    otherReplyMs: ms(independent.at - start),
    otherCorpMs: ms(seats[0].arrived() - start), otherRunnerMs: ms(seats[1].arrived() - start),
    releasedMs: ms(released - start), lastWriterMs: ms(Math.max(...attempts.map(a => a.at)) - released),
  }
  console.log(JSON.stringify(report))
  if (lane === 'rust') assert(overlap, 'An unrelated game stalled behind the ' + kind + ' lock')
}

for (const lane of lanes) {
  test(lane + ' socket contention', { timeout: 180_000 }, async t => {
    // Fresh credentials and an unrelated game for every case. Multiple
    // simultaneous games reuse the first Corp's actual authenticated session.
    const principals = []
    for (const { games } of cases) {
      const start = principals.length
      principals.push(...Array(games).fill(start), start + games)
    }
    const metrics = diagnostics ? await collect(t) : undefined
    const f = await fixture(t, {
      lane: lane === 'ts' ? 'ts' : 'rust',
      count: principals.length,
      metricsPort: metrics?.port,
      peerIndex: (i, side) => side === 'corp' ? principals[i] : i,
    })
    try {
      if (metrics) await metrics.sample()
      let start = 0
      for (const c of cases) {
        const end = start + c.games
        await t.test(`${c.kind} lock, ${c.games} blocked game(s)`, async () => {
          await scenario(f, lane, c, f.games.slice(start, end), f.games[end])
          if (metrics) console.log(JSON.stringify({ lock: c.kind, games: c.games, metrics: await metrics.sample() }))
        })
        start = end + 1
      }
    } finally {
      await f.close()
    }
  })
}
