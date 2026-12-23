// From game/, with release trace7-init and trace7-server already built:
//   ./with-bun node --experimental-strip-types bench/socketThroughput.mjs --rounds=2 --out=/tmp/pairs.json
// --smoke checks the same invariants without reporting performance.
// --games=1,8 --timing=smart --warmup=16 --moves=32 --resume=8 selects a subset.
// CARGO_TARGET_DIR can point to a different release/ directory's parent.
// Use no database settings. The fixture starts private, short-lived clusters.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { writeFileSync } from 'node:fs'
import { availableParallelism, loadavg } from 'node:os'
import { parseArgs } from 'node:util'
import test from 'node:test'
import { fixture, joinAll } from './socketThroughput/fixture.mjs'

const { values } = parseArgs({ options: {
  games: { type: 'string', default: '1,8,32,128' },
  timing: { type: 'string', default: 'smart,manual' },
  rounds: { type: 'string', default: '1' },
  warmup: { type: 'string', default: '16' },
  moves: { type: 'string', default: '32' },
  resume: { type: 'string', default: '8' },
  out: { type: 'string' },
  smoke: { type: 'boolean' },
} })
function positive(s, max) {
  const n = Number(s)
  assert(Number.isInteger(n) && n >= 1 && n <= max, 'Expected a positive integer up to ' + max)
  return n
}
const config = {
  games: values.games.split(',').map(v => positive(v, 128)),
  timing: values.timing.split(','),
  rounds: positive(values.rounds, 10),
  warmup: positive(values.warmup, 60),
  moves: positive(values.moves, 80),
  resume: positive(values.resume, 60),
}
assert(config.timing.every(v => ['smart', 'manual'].includes(v)))
assert(config.warmup + config.moves <= 100, 'Keep a socket under the production per-owner burst budget')

// A fixed conservative policy exercises both owners, turn changes, public
// and hidden draws, discards, undefended runs and access decisions. Never
// use the other owner's view, compare opaque keys or rely on English text.
function choose(view) {
  const { actions } = view
  const find = kind => actions.find(a => a.kind === kind)
  return actions.find(a => a.kind === 'run' && a.server === 'archives' && view.runner.clicks === 4 && view.runner.points < 3)
    ?? actions.find(a => a.access === 'steal' || a.access === 'leave')
    ?? find('keep') ?? find('continue') ?? find('credit') ?? find('end-turn') ?? find('select')
    ?? actions.find(a => a.kind === 'choice' && ['access', 'order'].includes(a.pickPurpose))
}

// Hash gameplay, including both private hands, at each step. A comparison
// fails on a different path even if both servers ultimately reach one score.
// No raw hands, credentials, session-specific keys or full frames are saved.
function facts({ corp: { view: v }, runner: { view: w } }) {
  const ids = cards => cards.map(c => c.id)
  const stats = p => [p.credits, p.clicks, p.deck, p.points, p.tags, ids(p.hand), ids(p.discard), ids(p.scored)]
  return [v.turn, v.active, v.decision, v.phase, v.run?.server, v.run?.phase, v.winner,
    stats(v.corp), stats(w.runner), ids(w.rig), v.servers.map(s => [s.id, ids(s.ice), ids(s.root)])]
}

function fingerprint(boards, choice = null) {
  const { corp, runner } = boards
  assert.equal(corp.view.side, 'corp')
  assert.equal(runner.view.side, 'runner')
  assert.equal(corp.view.decision, runner.view.decision)
  assert.equal(corp.brief.revision, runner.brief.revision)
  assert.equal(corp.brief.branch, runner.brief.branch)
  assert.equal(corp.step, runner.step)
  // Import invalidates TS authorizations by bumping the Rust revision. Check
  // each server's own head below and compare the ordered gameplay separately.
  const record = [choice, facts(boards)]
  return createHash('sha256').update(JSON.stringify(record)).digest('hex')
}

async function move(game) {
  const { players, boards, stamp } = game
  const side = boards.corp.view.decision
  const action = choose(boards[side].view)
  if (!action) throw Error('Unsupported decision')
  const { key, kind, access, pickPurpose, id, server } = action
  const request = { ...stamp(boards[side]), key }
  const revision = request.revision + 1
  const elapsed = {}
  const record = name => value => {
    elapsed[name] = performance.now() - start
    return value
  }
  const north = players.corp.next(revision).then(record('corp'))
  const south = players.runner.next(revision).then(record('runner'))
  const start = performance.now()
  const reply = players[side].send('move', request).then(record('ack'))
  const [corp, runner, ack] = await Promise.all([north, south, reply])
  assert.equal(ack, revision)
  assert.equal(corp.step, revision)
  assert.equal(corp.brief.branch, request.branch)
  elapsed.both = Math.max(elapsed.corp, elapsed.runner)
  elapsed.complete = Math.max(elapsed.both, elapsed.ack)
  game.boards = { corp, runner }
  game.trace.push(fingerprint(game.boards, [side, kind, access, pickPurpose, id, server]))
  const label = access ?? kind
  game.kinds[label] = (game.kinds[label] ?? 0) + 1
  return elapsed
}

const round = n => +n.toFixed(3)
function distribution(times) {
  times.sort((a, b) => a - b)
  const p = q => round(times[Math.ceil(times.length * q) - 1])
  return { p50: p(.50), p95: p(.95), p99: p(.99), max: p(1) }
}

async function measure(f, stage, iterations) {
  const games = f.games.filter(g => !g.failed)
  const rows = [], failures = {}, actors = { corp: 0, runner: 0 }
  const load = loadavg()[0]
  const server = f.resources()
  const client = process.cpuUsage()
  const start = performance.now()
  async function play(game) {
    try {
      if (stage === 'rejoin') {
        const before = fingerprint(game.boards)
        await f.rejoin(game)
        assert.equal(fingerprint(game.boards), before)
        rows.push(game.rejoinMs)
      } else {
        for (let i = 0; i < iterations; i++) {
          const side = game.boards.corp.view.decision
          rows.push(await move(game))
          actors[side]++
        }
      }
    } catch (e) {
      game.failed = true
      const key = e.code === 'ERR_ASSERTION' ? 'state or revision mismatch' :
        /^(Socket closed \d+|Socket timeout|Closed socket|Unsupported decision)$/.test(e.message) ?
          e.message : 'request failed'
      failures[key] = (failures[key] ?? 0) + 1
    }
  }
  // Closed loop, one in flight per match. Keep handshake limits on joins
  // only. The first move after all reconnects races across the entire set.
  if (stage === 'rejoin') await joinAll(games, play)
  else await Promise.all(games.map(play))
  const wall = performance.now() - start
  const cpu = process.cpuUsage(client)
  const after = f.resources()
  const errors = Object.values(failures).reduce((a, b) => a + b, 0)
  const result = { stage, requested: f.games.length * iterations, completed: rows.length, errors, failures }
  if (stage !== 'rejoin') result.actors = actors
  result.skipped = result.requested - rows.length - errors
  if (!values.smoke) {
    result.load1m = { start: round(load), end: round(loadavg()[0]) }
    result.wallMs = round(wall)
    result.completedPerSecond = round(rows.length * 1000 / wall)
    result.latencyMs = Object.fromEntries(Object.keys(rows[0] ?? {}).map(k => [k, distribution(rows.map(r => r[k]))]))
    result.clientCpuMs = round((cpu.user + cpu.system) / 1000)
    result.server = server && after && {
      cpuMs: after.cpuMs - server.cpuMs, startRssKiB: server.rssKiB, endRssKiB: after.rssKiB,
    }
  }
  return result
}

async function laneRun(t, lane, count, timing) {
  console.error(`${timing} ${lane} × ${count} opening`)
  const f = await fixture(t, { lane, count, timing })
  try {
    console.error(`${timing} ${lane} × ${count} playing`)
    for (const game of f.games) {
      game.trace = [fingerprint(game.boards)]
      game.kinds = {}
    }
    const stages = [await measure(f, 'warmup', config.warmup), await measure(f, 'warm', config.moves)]
    console.error(`${timing} ${lane} × ${count} restarting`)
    const start = performance.now()
    await f.restart()
    const restartMs = round(performance.now() - start)
    stages.push(await measure(f, 'rejoin', 1), await measure(f, 'firstAfterRestart', 1), await measure(f, 'resumed', config.resume))
    const kinds = {}
    for (const game of f.games) {
      for (const [k, n] of Object.entries(game.kinds)) kinds[k] = (kinds[k] ?? 0) + n
    }
    return {
      report: { lane, ...(values.smoke ? {} : { restartMs }), stages, kinds },
      traces: f.games.map(g => g.trace),
    }
  } finally {
    await f.close()
  }
}

test('matched two-owner socket workload', { timeout: 3_600_000 }, async t => {
  const pairs = []
  const host = {
    platform: process.platform, arch: process.arch, parallelism: availableParallelism(), node: process.version,
    start: new Date().toISOString(), startLoad: loadavg(),
  }
  for (let roundNumber = 1; roundNumber <= config.rounds; roundNumber++) {
    for (const timing of config.timing) for (const count of config.games) {
      const order = roundNumber % 2 ? ['ts', 'rust'] : ['rust', 'ts']
      const pair = { timing, count, round: roundNumber, order, lanes: [], matched: 0, mismatches: [] }
      let first
      for (const lane of order) {
        const { report, traces } = await laneRun(t, lane, count, timing)
        pair.lanes.push(report)
        if (!first) first = traces
        else for (const [i, trace] of traces.entries()) {
          const previous = first[i]
          let step = 0
          while (step < trace.length && trace[step] === previous[step]) step++
          if (step === 2 + config.warmup + config.moves + config.resume) pair.matched++
          else pair.mismatches.push({ game: i, step })
        }
      }
      pairs.push(pair)
      console.log(JSON.stringify(pair))
    }
  }
  host.end = new Date().toISOString()
  host.endLoad = loadavg()
  if (values.out) writeFileSync(values.out, JSON.stringify({ config, host, pairs }, null, 2) + '\n', { flag: 'wx' })
  assert(pairs.every(p => p.matched === p.count && p.lanes.every(l => l.stages.every(s => !s.errors && !s.skipped))),
    'Reject the comparison: failed, incomplete or divergent games')
})
