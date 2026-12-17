/**
 * Reproduce Spree with an installed trojan, including the unprotected
 * remote from the native-a scratch fallback. All deals use the unchanged
 * Standard Plutus / Spree lists, with ordinary shuffles and legal choices.
 *
 * node --experimental-strip-types bench/rust/spree_probe.ts --case empty
 * node --experimental-strip-types bench/rust/spree_probe.ts --verify .neural/progress-e39.exe
 *
 * Default stdout is privileged oracle JSONL with compact-5 observations.
 */
import { spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { parseArgs } from 'node:util'
import { validate } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import type { View } from '../../types.ts'
import { matchups } from '../neural/decks.ts'
import { trace } from './oracle.ts'

const event = 'spree', program = 'physarum_entangler', inner = 'whitespace'
type Plan = {
  name: string
  timing?: 'initiation' | 'rezzed' | 'encounter-ice' | 'movement'
  // Zero-based ice positions on the attacked server, in order of use.
  moves: number[]
  bypass?: boolean
}
export const scenarios: Plan[] = [
  { name: 'empty', moves: [] },
  { name: 'pass', moves: [] },
  { name: 'initiation', timing: 'initiation', moves: [0], bypass: true },
  { name: 'rezzed', timing: 'rezzed', moves: [0], bypass: true },
  { name: 'decline', timing: 'rezzed', moves: [0], bypass: false },
  { name: 'encounter', timing: 'encounter-ice', moves: [0] },
  { name: 'movement', timing: 'movement', moves: [0], bypass: true },
  { name: 'triple', timing: 'initiation', moves: [1, 0, 1] },
  { name: 'duplicate', timing: 'initiation', moves: [0], bypass: true },
]

function script(plan: Plan) {
  const double = plan.name === 'duplicate', empty = plan.name === 'empty'
  const stats = { play: -1, server: -1, activations: [] as number[], hosts: [] as number[],
    rez: -1, bypass: -1, boundary: -1 }
  const installs = [[double ? 'envelopment' : 'event_horizon', 'hq'], [inner, 'new']]
  if (!double) installs.push(empty ? ['hostile_architecture', 'new'] : ['anvil', 'remote1'])
  let step = -1, planted = 0
  function choose(v: View) {
    step++
    const { actions, side, phase } = v
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    if (actions[0].pickPurpose === 'replace') return actions.findIndex(a => a.mode === 'decline')
    if (side === 'corp') {
      if (phase === 'action' && v.corp.clicks && installs.length) {
        const [id, server] = installs.shift()!
        return find('play', id, server)
      }
      if (v.run && find('rez', inner) >= 0) {
        stats.rez = step
        return find('rez', inner)
      }
    } else {
      if (phase === 'action' && v.runner.clicks) {
        if (stats.play >= 0) {
          stats.boundary = step
          return find('credit')
        }
        if (planted < (double ? 2 : 1)) {
          planted++
          return find('play', program)
        }
        stats.play = step
        return find('play', event)
      }
      if (v.focus?.id === event && actions[0].pickPurpose === 'run') {
        stats.server = step
        return actions.findIndex(a => a.mode === (empty ? 'remote2' : 'remote1'))
      }
      if (actions[0].pickPurpose === 'hostOnIce') {
        const moving = stats.server >= 0
        const server = v.servers.find(s => s.id === (moving ? 'remote1' : 'hq'))!
        const index = moving ? plan.moves[stats.hosts.length] : 0
        if (moving) stats.hosts.push(step)
        return actions.findIndex(a => a.card === server.ice[index].uid)
      }
      if (v.focus?.id === program && actions[0].answer !== undefined) {
        stats.bypass = step
        return actions.findIndex(a => a.answer === plan.bypass)
      }
      if (v.run && find('select', program) >= 0) {
        // Use the second installed copy on the duplicate deal. Its choice
        // must resolve to its own hosted address, not just a printed ID.
        return double ? actions.findLastIndex(a => a.id === program) : find('select', program)
      }
      if (v.run && stats.activations.length < plan.moves.length && find('ability', event) >= 0) {
        const due = plan.timing === 'rezzed' ? v.run.phase === 'approach-ice' &&
          v.servers.find(s => s.id === v.run?.server)?.ice[0].rezzed : v.run.phase === plan.timing
        if (due) {
          stats.activations.push(step)
          return find('ability', event)
        }
      }
      if (phase === 'access') return actions.findIndex(a => a.access === 'leave')
    }
    for (const k of ['keep', 'continue', 'pass', 'credit', 'end-turn']) if (find(k) >= 0) return find(k)
    throw Error('Unexpected ' + plan.name + ' decision at step ' + step)
  }
  return { choose, stats }
}

export function probe(name: string, tensors = false) {
  const plan = scenarios.find(p => p.name === name)
  if (!plan) throw Error('Unknown Spree scenario ' + name)
  const pair = matchups('standard').find(([c, r]) => c.name === 'Plutus' && r.name === 'Spree')
  if (!pair || !canPair(...pair) || pair.some(d => validate(d).length)) throw Error('Missing Standard Spree pair')
  const spec = { seed: event, index: name === 'duplicate' ? 1373 : 448, mode: 'economy' as const }
  const { choose, stats } = script(plan)
  const choices: number[] = []
  for (const row of trace(pair, { ...spec, limit: 100 }, choose)) {
    if (row.type === 'step') choices.push(row.choice)
    if (stats.boundary >= 0) break
  }
  if (stats.play < 0 || stats.server <= stats.play || stats.boundary <= stats.server ||
      stats.activations.length !== plan.moves.length || stats.hosts.length !== plan.moves.length ||
      (stats.bypass >= 0) !== (plan.bypass !== undefined))
    throw Error('Incomplete Spree scenario ' + name + ' ' + JSON.stringify(stats))
  const options = { ...spec, limit: choices.length, tensors, liveIce: tensors, subroutines: tensors, captions: tensors }
  let i = 0
  const rows = Array.from(trace(pair, options, () => choices[i++]), row =>
    row.type === 'game' ? { ...row, mode: 'spree', scenario: name, ...stats } : row)
  const end = rows.at(-1)!
  if (end.type !== 'end' || !end.truncated || end.step !== choices.length) throw Error('Unexpected Spree ending')
  return { name, rows, stats, steps: end.step }
}

function verify(file: string, p: ReturnType<typeof probe>) {
  const input = p.rows.map(row => JSON.stringify(row) + '\n').join('')
  const proc = spawnSync(file, ['verify', '-'], { input, encoding: 'utf8', windowsHide: true })
  if (proc.error) throw proc.error
  if (!proc.stdout) throw Error('Verifier failed: ' + proc.stderr)
  const r = JSON.parse(proc.stdout)
  // The game is deliberately truncated after the subsequent Runner decision.
  if (proc.status !== 1 || r.passed !== false || r.games !== 1 || r.steps !== p.steps ||
      r.truncated + r.unsupported + r.mismatched !== 1 || r.prefixSteps > r.checkedTensors ||
      (r.truncated && (r.prefixSteps !== p.steps || r.checkedTensors !== p.steps)) ||
      ![r.checkedTensors, r.differentTensors, r.prefixSteps].every(n => Number.isInteger(n) && n >= 0))
    throw Error('Inconsistent native result for ' + p.name)
  return { name: p.name, steps: p.steps, play: p.stats.play, activations: p.stats.activations, prefix: r.prefixSteps, checked: r.checkedTensors,
    matchedPrefix: !!r.truncated && !r.differentTensors, stop: r.firstUnsupported ?? r.ruleFailures[0],
    tensor: r.tensorFailures[0] }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: {
    case: { type: 'string' }, verify: { type: 'string' }, 'rules-only': { type: 'boolean' },
  } })
  if (values.verify && values['rules-only']) throw Error('Verification requires tensors')
  const reports = []
  for (const name of values.case ? [values.case] : scenarios.map(p => p.name)) {
    const p = probe(name, !values['rules-only'])
    if (values.verify) reports.push(verify(values.verify, p))
    else for (const row of p.rows)
      if (!process.stdout.write(JSON.stringify(row) + '\n')) await once(process.stdout, 'drain')
  }
  if (values.verify) {
    const matchedPrefixes = reports.filter(r => r.matchedPrefix).length
    console.log(JSON.stringify({ cases: reports.length, matchedPrefixes, reports }))
    if (matchedPrefixes !== reports.length) process.exitCode = 1
  }
}
