/** Development tapes only. Compare compact 9 Runner memory to public events.
 * bun bench/neural/run_evidence.ts --games 16 --stride 17 --start replayed WORKLOAD.json ...
 * Each workload needs its own .choices.json and .audit.json siblings.
 * Optional --trace FILE writes a fresh JSONL replay set after all checks.
 * Never attach this observer to a policy, update or training label. */
import { readFileSync, writeFileSync } from 'node:fs'
import { isDeepStrictEqual as equal, parseArgs } from 'node:util'
import { Match } from '../../engine.ts'
import { coversEvents, eventCursor, eventsSince, type EventCursor } from '../../engine/eventWindow.ts'
import type { BoardEvent, View } from '../../types.ts'
import { auditor, type Workload } from '../rust/audit.ts'
import { policyObservation, RunHistory } from '../rust/tensor.ts'

// A turn number spans the Corp and Runner halves. Count starts at their
// original destinations, even if a later event redirects a run elsewhere.
export class RunEvidence {
  private cursor: EventCursor = { eventCount: 0 }
  private visits = new Map<string, number>()
  private reached = new Set<string>()
  starts = 0
  redirects = 0
  successes = 0
  readonly events: [step: number, kind: 'start' | 'success', server: string][] = []

  // Supply the one-based engine step for a trace, even for compulsory
  // passes. Several events can share one step. Keep the seat's order.
  observe(window: { eventCount?: number; events: BoardEvent[] }, step?: number) {
    if (window.eventCount === undefined || !coversEvents(window, this.cursor))
      throw Error('Incomplete Runner event history')
    for (const e of eventsSince(window, this.cursor)) {
      if (e.kind === 'turn' && e.side === 'corp') {
        this.visits.clear()
        this.reached.clear()
      }
      if (e.kind === 'run' && e.start) {
        const site = e.start.server
        this.visits.set(site, (this.visits.get(site) ?? 0) + 1)
        this.starts++
        if (step !== undefined) this.events.push([step, 'start', site])
      }
      if (e.kind === 'run' && e.redirect) this.redirects++
      if (e.kind === 'successfulRun') {
        if (e.outcome?.kind !== 'success') throw Error('Missing successful run outcome')
        this.reached.add(e.outcome.server)
        this.successes++
        if (step !== undefined) this.events.push([step, 'success', e.outcome.server])
      }
    }
    this.cursor = eventCursor(window)
  }

  // Count each menu once regardless of the number of surviving servers.
  // A server can be reached without success. Test only the implication
  // from a declared success to reaching that server, never the converse.
  compare(servers: readonly { id: string }[], board: number[][]) {
    let under = false, over = false, missedSuccess = false
    let n = 0
    for (const row of board) if (row[1] === 14) {
      if (row[2] !== ++n) throw Error('Unexpected server order')
      const site = servers[n - 1].id
      const count = this.visits.get(site) ?? 0
      under ||= row[16] < count
      over ||= row[16] > count
      missedSuccess ||= this.reached.has(site) && !row[17]
    }
    if (n !== servers.length) throw Error('Incomplete server rows')
    return { under, over, missedSuccess }
  }
}

function counts() {
  return { gamesWithDifferentStarts: 0, gamesWithMissedSuccess: 0, differentStarts: 0, under: 0, over: 0,
    missedSuccess: 0, actionDifferentStarts: 0, actionMissedSuccess: 0 }
}

function count(total: ReturnType<typeof counts>, before: ReturnType<typeof counts>, v: View,
  gap: ReturnType<RunEvidence['compare']>) {
  const action = v.phase === 'action' && !v.run
  if (gap.under || gap.over) {
    if (before.differentStarts === total.differentStarts) total.gamesWithDifferentStarts++
    total.differentStarts++
    total.under += +gap.under
    total.over += +gap.over
    total.actionDifferentStarts += +action
  }
  if (gap.missedSuccess) {
    if (before.missedSuccess === total.missedSuccess) total.gamesWithMissedSuccess++
    total.missedSuccess++
    total.actionMissedSuccess += +action
  }
}

function main() {
  const { positionals, values } = parseArgs({ allowPositionals: true, options: {
    games: { type: 'string', default: '1' }, stride: { type: 'string', default: '1' },
    start: { type: 'string', default: '0' }, trace: { type: 'string' },
  } })
  if (!positionals.length || new Set(positionals).size !== positionals.length ||
      positionals.some(p => !p.endsWith('.json'))) throw Error('Expected distinct workload paths')
  const games = Number(values.games), stride = Number(values.stride)
  const trace: string[] = []
  const result = { games: 0, steps: 0, runnerRows: 0, runnerPasses: 0, voluntary: 0, actions: 0,
    starts: 0, redirects: 0, successes: 0, gapsAtRunnerRows: 0, compact9: counts(), includingPasses: counts() }
  for (const path of positionals) {
    const read = (suffix = '') => JSON.parse(readFileSync(path.slice(0, -5) + suffix + '.json', 'utf8'))
    const spec: Workload = read(), audit = read('.audit'), choices: number[][] = read('.choices')
    const verify = auditor(spec, 'reference')
    if (!spec.current_links || !spec.forced_passes) throw Error('Expected compact 9 pass')
    const start = values.start === 'replayed'
      ? (audit.replayed?.length === 1 ? audit.replayed[0] : undefined) : Number(values.start)
    if (![games, stride, start].every(Number.isSafeInteger) || start < 0 || start >= spec.games ||
        games < 1 || games > spec.games || stride < 1 || stride > spec.games) throw Error('Invalid sample')
    const seen = new Set<number>()
    for (let n = 0, deal = start; n < games; n++, deal = (deal + stride) % spec.games) {
      if (seen.has(deal)) throw Error('Repeated deal within rotation')
      seen.add(deal)
      const tape = choices[deal], receipt = verify({ deal, choices: tape, complete: true })
      if (!equal(receipt, audit.checked[deal])) throw Error('Receipt mismatch at deal ' + deal)
      const [corp, runner] = spec.pairs[deal % spec.pairs.length]
      const seed = spec.seed + '/' + deal
      const game = new Match(seed, corp, runner, undefined, undefined, false,
        corp.format === runner.format ? corp.format : undefined,
        { corp: { manualWindows: true }, runner: { manualWindows: true } }, 'headless')
      const facts = new RunEvidence(), history = new RunHistory(), all = new RunHistory()
      const before = { ...result.compact9 }, beforeAll = { ...result.includingPasses }
      let cursor: EventCursor = { eventCount: 0 }, prior: number[] | undefined
      let steps = 0, index = 0
      while (!game.winner && steps < receipt.steps) {
        const side = game.actingSeat, v = game.project(side)
        const pass = v.actions.length === 1 && v.actions[0].kind === 'continue'
        const choice = pass ? 0 : tape[index++]
        if (side === 'runner') {
          // Hold every move, GRU observation and prior answer fixed. Give
          // only the second history tracker the bypassed public prompts.
          const withPasses = policyObservation(v, corp.cards, prior, spec, all)
          if (pass) result.runnerPasses++
          else {
            if (!coversEvents(v, cursor)) result.gapsAtRunnerRows++
            cursor = eventCursor(v)
            const actual = policyObservation(v, corp.cards, prior, spec, history)
            prior = (actual.historyActions ?? actual.actions)[choice]
            result.runnerRows++
            if (v.actions.length > 1) {
              result.voluntary++
              result.actions += +(v.phase === 'action' && !v.run)
              count(result.compact9, before, v, facts.compare(v.servers, actual.board))
              count(result.includingPasses, beforeAll, v, facts.compare(v.servers, withPasses.board))
            }
          }
        }
        game.apply(side, v.actions[choice].key)
        steps++
        facts.observe(game.transcript.eventWindow('runner'), values.trace === undefined ? undefined : steps)
      }
      if (index !== tape.length || game.winner !== receipt.winner || steps !== receipt.steps)
        throw Error('Replay drift at deal ' + deal)
      if (values.trace !== undefined) trace.push(JSON.stringify({
        seed, corp, runner, steps, winner: game.winner, choices: tape, events: facts.events,
      }))
      result.games++
      result.steps += steps
      result.starts += facts.starts
      result.successes += facts.successes
      result.redirects += facts.redirects
    }
  }
  if (values.trace !== undefined) writeFileSync(values.trace, trace.join('\n') + '\n', { flag: 'wx' })
  console.log(JSON.stringify(result, null, 2))
}

if (import.meta.main) main()
