/**
 * Paid program installs while encountering Palisade. Run from game/.
 *
 * node --experimental-strip-types bench/rust/runner_install_probe.ts --verify .neural/progress-e33.exe
 * node --experimental-strip-types bench/rust/runner_install_probe.ts --case simulchip-both --first lilypad --draw yes --captions
 *
 * The verified boundary is movement after breaking the ice, not game end.
 * Every case uses a normally shuffled Standard pair with manual priority.
 * Emit compact 5 by default. Use --rules-only to omit tensors in JSONL.
 */
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { parseArgs } from 'node:util'
import { decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import type { View } from '../../types.ts'
import { trace } from './oracle.ts'

const { offworld_office, ...base } = decks.built.cards
const corp: Deck = {
  ...decks.built, name: 'Install probe Weyland', format: 'standard',
  cards: { ...base, azef_protocol: offworld_office },
}
const runner: Deck = {
  name: 'Install probe Shaper', identity: 'tao_salonga_telepresence_magician', side: 'runner', format: 'standard',
  cards: {
    self_modifying_code: 3, simulchip: 3, environmental_testing: 3, lilypad: 3, tremolo: 3,
    unity: 3, echelon: 3, propeller: 3, creative_commission: 3, sure_gamble: 3, daily_casts: 3,
    conduit: 3, pelangi: 3, hush: 3, pinhole_threading: 3,
  },
}
const smc = 'self_modifying_code', chip = 'simulchip', environment = 'environmental_testing', lily = 'lilypad'

// Both seeds put the four setup cards in the opening grip. The same deal
// and same setup precede every choice of order or optional draw for a case.
function plans() {
  const result = []
  for (const source of ['smc', 'simulchip']) {
    for (const listeners of ['none', 'environment', 'lilypad', 'both']) {
      const orders = listeners === 'both' ? ['environment', 'lilypad'] : [undefined]
      const draws = listeners === 'both' || listeners === 'lilypad' ? ['yes', 'no'] : [undefined]
      for (const first of orders) for (const draw of draws) result.push({
        name: source + '-' + listeners, index: source === 'smc' ? 173 : 27,
        heap: source === 'simulchip', environment: ['environment', 'both'].includes(listeners), first, draw,
      })
    }
  }
  return result
}
export const scenarios = plans()
type Plan = typeof scenarios[number]

function policy(plan: Plan) {
  // SMC is installed before LilyPAD. In the joint fixture the hardware
  // and SMC leave Environmental Testing exactly one install from payout.
  const setup = [...(plan.environment ? [environment] : []), smc, chip, ...(plan.draw ? [lily] : [])]
  const sources = plan.heap ? [chip, smc] : [smc]
  const activations: number[] = []
  let setupTurn = -1, order = -1, draw = -1, broken = -1, movement = -1, step = -1
  function choose(v: View) {
    step++
    const { phase, side, turn, run, actions } = v
    const kind = (k: string) => actions.findIndex(a => a.kind === k)
    if (phase === 'mulligan') return kind('keep')
    if (phase === 'action' && side === 'corp' && v.corp.clicks) {
      if (!v.servers.some(s => s.ice.length))
        return actions.findIndex(a => a.kind === 'play' && a.id === 'palisade' && a.server === 'hq')
      return kind('credit')
    }
    if (phase === 'action' && side === 'runner' && v.runner.clicks) {
      if (setup.length) {
        const play = actions.findIndex(a => a.kind === 'play' && a.id === setup[0])
        if (play < 0) return kind('credit')
        setup.shift()
        setupTurn = turn
        return play
      }
      // First program of a fresh turn. Fund SMC, Tremolo and the break
      // even in controls that receive no Environmental Testing credits.
      if (turn === setupTurn || v.runner.credits < 8) return kind('credit')
      return actions.findIndex(a => a.kind === 'run' && a.server === 'hq')
    }
    if (side === 'corp' && run && kind('rez') >= 0) return kind('rez')
    if (side === 'runner' && phase === 'encounter-ice' && broken < 0) {
      const source = sources[activations.length]
      if (source) {
        activations.push(step)
        return actions.findIndex(a => a.kind === 'ability' && a.id === source)
      }
      broken = step
      return actions.findIndex(a => a.dynamic === 'auto-pump-and-break')
    }
    if (run && side === 'runner' && kind('select') >= 0) {
      // Simulchip trashes SMC, then reinstalls that copy from the heap.
      const id = sources[activations.length - 1] === chip ? smc : 'tremolo'
      return actions.findIndex(a => a.kind === 'select' && a.id === id)
    }
    if (actions[0]?.pickPurpose === 'order') {
      if (order >= 0 || !plan.first) throw Error('Unexpected install ordering in ' + plan.name)
      order = step
      return actions.findIndex(a => a.id === (plan.first === 'lilypad' ? lily : environment))
    }
    if (v.focus?.id === lily && actions.some(a => a.answer !== undefined)) {
      if (draw >= 0 || !plan.draw) throw Error('Unexpected LilyPAD trigger in ' + plan.name)
      draw = step
      return actions.findIndex(a => a.answer === (plan.draw === 'yes'))
    }
    if (phase === 'movement' && broken >= 0) movement = step
    if (actions[0]?.pickPurpose === 'discard') return 0
    for (const k of ['continue', 'pass', 'end-turn']) if (kind(k) >= 0) return kind(k)
    throw Error('Unexpected decision in ' + plan.name + ' at step ' + step)
  }
  return { choose, done: () => movement >= 0, stats: () => ({ activations, order, drawStep: draw, broken, movement }) }
}

export function probe(plan: Plan, tensors = false) {
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid Standard registrations for the paid install probe')
  const spec = { seed: 'paid-install', index: plan.index, mode: 'economy' as const }
  const script = policy(plan)
  const choices: number[] = []
  for (const row of trace([corp, runner], { ...spec, limit: 180 }, script.choose)) {
    if (row.type === 'step') choices.push(row.choice)
    if (script.done()) break
  }
  const stats = script.stats()
  if (!script.done() || !!plan.first !== (stats.order >= 0) || !!plan.draw !== (stats.drawStep >= 0))
    throw Error('Incomplete paid install probe ' + plan.name)
  // Replay the legal picks so the oracle samples the last transition and
  // produces a truncated end row with the same chance and observation history.
  let i = 0
  const options = { ...spec, limit: choices.length, tensors, liveIce: tensors, subroutines: tensors, captions: tensors }
  const rows = Array.from(trace([corp, runner], options, () => choices[i++]), row =>
    row.type === 'game' ? { ...row, mode: 'paid-install', scenario: plan.name, first: plan.first, draw: plan.draw } : row)
  const end = rows.at(-1)!
  if (end.type !== 'end' || !end.truncated || end.step !== choices.length) throw Error('Unexpected probe ending')
  return { rows, stats, steps: end.step }
}

function verify(executable: string, plan: Plan, result: ReturnType<typeof probe>) {
  const input = result.rows.map(r => JSON.stringify(r) + '\n').join('')
  const proc = spawnSync(executable, ['verify', '-'], { input, windowsHide: true, encoding: 'utf8' })
  if (proc.error) throw proc.error
  if (!proc.stdout) throw Error('Verifier failed: ' + proc.stderr)
  const r = JSON.parse(proc.stdout)
  // Native verification returns 1 for every deliberately truncated prefix.
  if (proc.status !== 1 || r.passed !== false || r.games !== 1 || r.steps !== result.steps ||
      r.truncated + r.unsupported + r.mismatched !== 1 ||
      ![r.prefixSteps, r.checkedTensors, r.differentTensors].every(n => Number.isInteger(n) && n >= 0) ||
      r.prefixSteps > r.checkedTensors || r.checkedTensors > r.steps || r.differentTensors > r.checkedTensors ||
      (r.truncated && r.prefixSteps !== r.steps)) throw Error('Inconsistent verifier report for ' + plan.name)
  const stop = r.firstUnsupported ?? Object.values<{ step: number }>(r.first)[0]
  if (!!stop === !!r.truncated) throw Error('Missing or inconsistent stop for ' + plan.name)
  return {
    name: plan.name, first: plan.first, draw: plan.draw, steps: result.steps, ...result.stats,
    prefix: r.prefixSteps, checkedTensors: r.checkedTensors, differentTensors: r.differentTensors,
    matchedPrefix: !!r.truncated && !r.differentTensors,
    stop: stop && { step: stop.step, reason: stop.reason ?? Object.keys(r.first).join(', '), unsupported: !!r.unsupported },
    tensor: r.differentTensors ? r.firstTensor : undefined,
  }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: {
    case: { type: 'string' }, first: { type: 'string' }, draw: { type: 'string' },
    verify: { type: 'string' }, tensors: { type: 'boolean' }, captions: { type: 'boolean' }, 'rules-only': { type: 'boolean' },
  } })
  if (values['rules-only'] && (values.tensors || values.captions || values.verify))
    throw Error('--rules-only cannot include or verify tensors')
  const selected = scenarios.filter(p => (!values.case || p.name === values.case) &&
    (!values.first || p.first === values.first) && (!values.draw || p.draw === values.draw))
  if (!selected.length) throw Error('No matching paid install scenarios')
  const digest = (file: string) => createHash('sha256').update(readFileSync(file)).digest('hex')
  const verifier = values.verify && digest(values.verify)
  const reports = []
  for (const plan of selected) {
    const result = probe(plan, !values['rules-only'])
    if (values.verify) reports.push(verify(values.verify, plan, result))
    else for (const row of result.rows)
      if (!process.stdout.write(JSON.stringify(row) + '\n')) await once(process.stdout, 'drain')
  }
  if (values.verify) {
    if (verifier !== digest(values.verify)) throw Error('Verifier changed during probe')
    const matchedPrefixes = reports.filter(r => r.matchedPrefix).length
    console.log(JSON.stringify({ verifier, cases: selected.length, matchedPrefixes, reports }))
    if (matchedPrefixes !== selected.length) process.exitCode = 1
  }
}
