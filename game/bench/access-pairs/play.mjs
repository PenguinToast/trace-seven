// Run seed pairs through the stock engine. The pilot sees only the seat
// view and deck registration. All other information is read after apply.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const [base, player, manifest] = process.argv.slice(2)
const { skirmish, loadPilot } = await import(resolve(base, 'bench/skirmish.ts'))
const { cards, validate } = await import(resolve(base, 'catalog.ts'))
const corp = await loadPilot(), pilot = await loadPilot(resolve(player, 'ai.ts'))
for (const line of readFileSync(manifest, 'utf8').trim().split('\n')) {
  const game = JSON.parse(line)
  for (const side of ['runner', 'corp']) assert.deepEqual(validate(game[side]), [])
  const decisions = [], runs = [], steals = [], looks = [], accesses = []
  let current, last, cursor = 0
  function runner(...args) {
    const cpu = process.cpuUsage()
    const pick = pilot(...args)
    const {user, system} = process.cpuUsage(cpu)
    const {action, itinerary} = pick
    const {turn, phase, run, runner, corp, actions} = args[0]
    const movement = phase === 'movement' && run ? {
      server: run.server, iceAhead: run.traversal?.iceAhead,
      jack: actions.some(a => a.kind === 'jack-out'),
      continue: actions.some(a => !a.secondary && a.kind === 'continue'),
      points: runner.points, clicks: runner.clicks, bank: runner.credits, corp: corp.credits,
    } : undefined
    decisions.push({turn, phase, key: action.key, kind: action.kind, label: action.label,
      movement, itinerary, sequence: itinerary && pick.sequence, cpu: user + system})
    return pick
  }
  function observe(match, view, pick) {
    last = match
    const decision = parseInt(pick.action.key, 10)
    const history = match.transcript.seats.runner
    const size = history.eventCount - cursor
    assert(size <= history.events.length)
    cursor = history.eventCount
    const turn = view.turn
    if (current && (turn !== current.turn ||
        (!view.run && view.side === 'runner' && view.phase === 'action'))) current = undefined
    for (const e of history.events.slice(history.events.length - size)) {
      if (e.kind === 'run' && e.start) {
        current = {turn, decision, start: e.start.server, kind: 'unfinished'}
        runs.push(current)
      }
      if (current && (e.kind === 'run' || e.kind === 'successfulRun') && e.outcome) {
        const {kind, iceAhead, server} = e.outcome
        Object.assign(current, {kind, iceAhead, server, finish: decision})
      }
      const where = {turn, decision, run: current && current.decision}
      if (e.kind === 'steal') steals.push({...where, site: e.from, id: e.id, points: e.points})
      if (e.kind === 'run' && e.access) accesses.push({...where, site: e.access.from,
        id: e.access.id, agenda: cards[e.access.id].type === 'agenda'})
      if (e.kind === 'look' && e.side === 'runner' && e.deck === 'corp')
        looks.push({...where, ids: e.ids, agenda: cards[e.ids[0]]?.type === 'agenda'})
    }
  }
  let summary
  try {
    summary = skirmish(game.seed, game, {corp, runner}, 'hard', false, {observe})
  } catch (e) {
    if (e.cause?.message !== 'Possible stall') throw e
    summary = {winner: null, condition: 'stall', turns: last.turn, runnerPoints: last.runner.points}
  }
  console.log(JSON.stringify({seed: game.seed, summary, decisions, runs, steals, accesses, looks}))
}
