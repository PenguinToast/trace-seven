// Replay one decision fork per game using the fixed engine and Corp.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { gunzipSync } from 'node:zlib'

const read = name => gunzipSync(readFileSync(new URL(name, import.meta.url))).toString().trim().split('\n')
const deals = new Map(read('deals.jsonl.gz').map(line => {
  const game = JSON.parse(line)
  return [game.seed, game]
}))
const rows = read('follow-through.jsonl.gz').map(line => JSON.parse(line))
const cases = new Map(rows.map(row => [row.seed, row]))
assert.equal(cases.size, rows.length)
const [base, after, one, selection] = process.argv.slice(2)
const triggered = pick => pick.itinerary?.visits >= 2 && pick.itinerary.changed
const serial = value => JSON.stringify(value)

function replay(game, record, { skirmish, corp, full, short }) {
  let state
  const target = record?.t
  for (const arm of record ? ['primary', 'switchTurn'] : ['primary']) {
    const original = arm === 'primary'
    const trace = []
    let cursor = 0, switched = false, endPoints
    function runner(...args) {
      const [view, , memory] = args
      const atSwitch = target && parseInt(view.actions[0].key, 10) === target.d
      if (atSwitch) {
        assert.equal(view.turn, target.turn)
        assert.equal(view.active, 'runner')
        if (original) state = serial([view, memory])
        else assert.equal(serial([view, memory]), state)
        assert.deepEqual(JSON.parse(serial(view.actions)), record.fork.menu)
        switched = true
      }
      const change = !original && switched && view.turn === target.turn && view.active === 'runner'
      const pick = (change ? short : full)(...args)
      if (!switched) assert(!triggered(pick), game.seed)
      if (atSwitch && original) {
        assert(triggered(pick))
        assert.deepEqual(pick.itinerary, target.info.itinerary)
        assert.deepEqual(pick.sequence, target.sequence)
      }
      return pick
    }
    function observe(match, view, pick) {
      const history = match.transcript.seats.runner
      const count = history.eventCount - cursor
      cursor += count
      if (view.turn !== target?.turn || view.active !== 'runner') return
      assert(count <= history.events.length)
      const events = history.events.slice(history.events.length - count)
      endPoints = match.runner.points
      const action = view.side === 'runner' ? {
        key: pick.action.key, kind: pick.action.kind, label: pick.action.label,
        why: pick.reason, plan: pick.sequence, itinerary: pick.itinerary,
      } : undefined
      trace.push({
        d: parseInt(pick.action.key, 10), phase: view.phase, bank: view.runner.credits,
        clicks: view.runner.clicks, score: view.runner.points, action, events,
      })
    }
    const finish = skirmish(game.seed, game, { corp, runner }, 'hard', false, { observe })
    if (record) {
      assert(switched)
      assert.deepEqual(finish, record[arm].finish, game.seed)
      assert.equal(endPoints - record.fork.score[0], record[arm].gain)
      assert.deepEqual(JSON.parse(serial(trace)), record[arm].trace, game.seed)
    }
  }
}

if (base) {
  assert(after && one, 'Supply the stock, release and one-visit game directories')
  const { skirmish, loadPilot } = await import(resolve(base, 'bench/skirmish.ts'))
  const pilots = {
    skirmish, corp: await loadPilot(),
    full: await loadPilot(resolve(after, 'ai.ts')), short: await loadPilot(resolve(one, 'ai.ts')),
  }
  let seeds = [...cases.keys()]
  if (selection === '--all') {
    const [head, ...lines] = read('results.csv.gz')
    const fields = head.split(',')
    seeds = lines.map(line => line.split(',')).filter(r => r[fields.indexOf('pilot')] === 'one')
      .map(r => r[fields.indexOf('seed')])
    assert.equal(new Set(seeds).size, 240)
    for (const seed of cases.keys()) assert(seeds.includes(seed))
  } else if (selection) {
    assert(cases.has(selection), 'Unknown fork')
    seeds = [selection]
  }
  for (const seed of seeds) replay(deals.get(seed), cases.get(seed), pilots)
  console.log('Replayed', seeds.length, 'games')
}

function metrics(row, arm) {
  const { fork, t } = row
  const { finish, gain, trace } = row[arm]
  const events = trace.filter(r => r.d >= t.d).flatMap(r => r.events)
  const starts = events.filter(e => e.start?.server).map(e => e.start.server)
  if (fork.site) starts.unshift(fork.site)
  const steals = events.filter(e => e.kind === 'steal')
  const goal = id => t.info.itinerary.goals.includes(id)
  return {
    twoVisits: starts.length >= 2, attemptedGoal: starts.some(goal),
    successfulGoal: events.some(e => e.outcome?.kind === 'success' && goal(e.outcome.server)),
    accessedGoal: events.some(e => goal(e.access?.from)),
    stoleGoal: steals.some(e => goal(e.from)), anySteal: steals.length > 0, steals: steals.length,
    points: gain, won: finish.winner === 'runner',
  }
}

for (const cohort of ['deals', 'reboot', 'combined']) {
  const pairs = rows.filter(r => cohort === 'combined' || r.cohort === cohort)
    .map(r => [metrics(r, 'switchTurn'), metrics(r, 'primary')])
  if (!pairs.length) continue
  console.log(cohort, pairs.length, 'pairs. One-visit turn, full turn, better, worse')
  for (const k of Object.keys(pairs[0][0])) {
    const sum = f => pairs.reduce((n, [a, b]) => n + Number(f(a[k], b[k])), 0)
    console.log(k, sum(a => a), sum((a, b) => b), sum((a, b) => b > a), sum((a, b) => b < a))
  }
}

const exits = rows.filter(r => r.t.sequence[0].startsWith('jack '))
const both = exits.filter(r => r.switchTurn.reaches.includes(r.fork.site) &&
  r.t.info.itinerary.goals.some(site => site !== r.fork.site && r.switchTurn.reaches.includes(site)))
const accessed = both.filter(r => r.switchTurn.accesses.some(a => a.from === r.fork.site) &&
  metrics(r, 'switchTurn').accessedGoal)
console.log('Full jacked out', exits.length, 'One succeeded at both sites', both.length, 'accessed both', accessed.length)
