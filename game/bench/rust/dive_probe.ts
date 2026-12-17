/**
 * Deep Dive from real training registrations, through the first action
 * after reshuffling. Every pick is selected from the acting seat's menu.
 * Output is privileged oracle JSONL including compact-5 observations.
 *
 * node --experimental-strip-types bench/rust/dive_probe.ts --case steal-two
 * node --experimental-strip-types bench/rust/dive_probe.ts --verify .neural/progress-e36.exe
 */
import { spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { parseArgs } from 'node:util'
import { validate } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import type { View } from '../../types.ts'
import { matchups } from '../neural/decks.ts'
import { trace } from './oracle.ts'

const dive = 'deep_dive', hot = 'running_hot', rig = 'simulchip'
const servers = ['hq', 'rd', 'archives']
type Pick = { id: string; access: 'steal' | 'trash' | 'leave'; last?: boolean }
type Plan = { name: string; pool: 'standard' | 'varied'; first: Pick; second?: Pick | 'decline' }
const hedge: Pick = { id: 'hedge_fund', access: 'leave' }
const hub: Pick = { id: 'superconducting_hub', access: 'steal' }
const resources: Pick = { id: 'humanoid_resources', access: 'trash', last: true }
export const scenarios: Plan[] = [
  { name: 'last-click', pool: 'standard', first: hedge },
  { name: 'decline', pool: 'standard', first: hedge, second: 'decline' },
  { name: 'steal-two', pool: 'standard', first: hub, second: { id: 'midnight_3_arcology', access: 'steal' } },
  { name: 'steal-cost', pool: 'standard', first: { id: 'melies_city_luxury_line', access: 'steal' }, second: hedge },
  { name: 'trash-copy', pool: 'standard', first: resources, second: { ...resources, access: 'leave' } },
  { name: 'leave-copy', pool: 'standard', first: { ...resources, access: 'leave' }, second: resources },
  { name: 'rig-steal', pool: 'varied', first: hub },
  { name: 'rig-trash', pool: 'varied', first: { id: 'nico_campaign', access: 'trash' } },
]

// These two unchanged pairs have the same identities. Running Hot buys spare
// clicks in the Standard deal. In the other deal install Simulchip on turn 1.
function registration(pool: Plan['pool']) {
  const names = pool === 'standard' ? ['Worlds 2026 · sebastiank', 'Worlds 2026 · sebastiank'] :
    ['Magistrate Revontulet', 'Makler']
  const pair = matchups(pool).find(([c, r]) => c.name === names[0] && r.name === names[1])
  if (!pair || !canPair(...pair) || pair.some(d => validate(d).length)) throw Error('Missing Deep Dive pair ' + pool)
  return pair
}

function script(plan: Plan) {
  let step = -1, prepared = false
  const stats = { runs: [] as number[], play: -1, picks: [] as number[], accesses: [] as number[], boundary: -1 }
  function choose(v: View) {
    step++
    const { actions, phase, side } = v
    const find = (kind: string, id?: string) => actions.findIndex(a => a.kind === kind && (!id || a.id === id))
    if (actions[0].pickPurpose === 'discard') return 0
    if (side === 'runner' && phase === 'action') {
      if (stats.play >= 0) {
        stats.boundary = step
        return find(v.runner.clicks ? 'credit' : 'end-turn')
      }
      if (v.runner.clicks) {
        if (!prepared && (plan.pool === 'varied' || plan.second)) {
          prepared = true
          return find('play', plan.pool === 'varied' ? rig : hot)
        }
        if (plan.pool === 'varied' && v.turn === 1) return find('credit')
        if (stats.runs.length < servers.length) {
          const server = servers[stats.runs.length]
          stats.runs.push(step)
          return actions.findIndex(a => a.kind === 'run' && a.server === server)
        }
        stats.play = step
        return find('play', dive)
      }
    }
    if (phase === 'access') {
      if (stats.play < 0) {
        const take = actions.findIndex(a => a.access === 'steal')
        return take >= 0 ? take : actions.findIndex(a => a.access === 'leave')
      }
      const pick = stats.accesses.length ? plan.second : plan.first
      if (!pick || pick === 'decline' || v.focus?.id !== pick.id) throw Error('Unexpected Deep Dive access ' + step)
      stats.accesses.push(step)
      return actions.findIndex(a => a.access === pick.access)
    }
    if (phase === 'choice' && stats.play >= 0) {
      const pick = stats.picks.length ? plan.second : plan.first
      stats.picks.push(step)
      if (!pick) throw Error('Unexpected second access choice')
      if (pick === 'decline') return actions.findIndex(a => a.mode === 'decline')
      // The two Humanoid Resources are distinct set-aside copies.
      const indices = actions.flatMap((a, i) => a.kind === 'select' && a.id === pick.id ? [i] : [])
      return (pick.last ? indices.at(-1) : indices[0]) ?? -1
    }
    for (const k of ['keep', 'continue', 'pass', 'credit', 'end-turn']) if (find(k) >= 0) return find(k)
    throw Error('Unexpected ' + plan.name + ' decision at ' + step)
  }
  return { choose, stats }
}

export function probe(name: string, tensors = false) {
  const plan = scenarios.find(s => s.name === name)
  if (!plan) throw Error('Unknown Deep Dive scenario ' + name)
  const pair = registration(plan.pool)
  const spec = { seed: 'dives', index: plan.pool === 'standard' ? 55 : 22, mode: 'economy' as const }
  const { choose, stats } = script(plan)
  const choices: number[] = []
  for (const row of trace(pair, { ...spec, limit: 125 }, choose)) {
    if (row.type === 'step') choices.push(row.choice)
    if (stats.boundary >= 0) break
  }
  if (stats.boundary < 0 || stats.play < 0 || stats.runs.length !== 3 ||
      stats.picks.length !== (plan.second ? 2 : 1) ||
      stats.accesses.length !== (plan.second && plan.second !== 'decline' ? 2 : 1))
    throw Error('Incomplete Deep Dive prefix ' + name)
  const options = { ...spec, limit: choices.length, tensors, liveIce: tensors, subroutines: tensors, captions: tensors }
  let i = 0
  const rows = Array.from(trace(pair, options, () => choices[i++]), row =>
    row.type === 'game' ? { ...row, mode: 'dive', scenario: name, pool: plan.pool, ...stats } : row)
  const end = rows.at(-1)!
  if (end.type !== 'end' || !end.truncated || end.step !== choices.length) throw Error('Unexpected Deep Dive ending')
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
  return { name: p.name, steps: p.steps, picks: p.stats.picks, prefix: r.prefixSteps, checked: r.checkedTensors,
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
