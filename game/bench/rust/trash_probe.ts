/**
 * Legal Open access prefixes. Order the trashed card, Epiphany and Hostile
 * Architecture, including a nested install that can remove a pending source.
 * Each prefix ends on the Runner's first response after the breach.
 *
 * node --experimental-strip-types bench/rust/trash_probe.ts [--verify EXE]
 * Without --verify stdout is private referee JSONL, including hidden hands.
 */
import { spawnSync } from 'node:child_process'
import { parseArgs } from 'node:util'
import { decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const deals = { nanoetching_matrix: 496, calvin_b4l3y: 166, vaporframe_fabricator: 331 }
const runner: Deck = { ...decks.docklands, format: 'open' }
type Plan = {
  asset: keyof typeof deals
  order: number[]
  rez?: boolean
  trashHostile?: boolean
  decline?: boolean
  install?: 'remote1' | 'new'
}

export function* plans(): Generator<Plan> {
  for (const asset of ['nanoetching_matrix', 'calvin_b4l3y', 'vaporframe_fabricator'] as const)
    for (const first of [0, 1, 2]) for (const second of [0, 1])
      yield { asset, order: [first, second] }
  for (const asset of ['nanoetching_matrix', 'calvin_b4l3y'] as const)
    yield { asset, order: [0, 0], decline: true }
  yield { asset: 'nanoetching_matrix', order: [0, 0], rez: false }
  for (const rez of [false, true]) for (const first of [0, 1])
    yield { asset: 'nanoetching_matrix', order: [first], rez, trashHostile: true }
  yield { asset: 'vaporframe_fabricator', order: [0], install: 'remote1' }
  yield { asset: 'vaporframe_fabricator', order: [0, 0], install: 'new' }
}

export function probe({ asset, order, rez = true, trashHostile, decline, install }: Plan) {
  const corp: Deck = {
    name: 'Trash listeners', format: 'open', side: 'corp', identity: 'epiphany_analytica_nations_undivided',
    cards: {
      freedom_of_information: 3, tomorrows_headline: 1, send_a_message: 3, superconducting_hub: 3,
      palisade: 3, spin_doctor: 3, regolith_mining_license: 3, hedge_fund: 3, predictive_planogram: 3,
      whitespace: 3, ping: 3, tithe: 3, chekist_scion: 3, hostile_architecture: 2,
      yakov_erikovich_avdakov: 1, [asset]: 2, touch_ups: 3,
    },
  }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid trash probe registrations')
  const limit = trashHostile ? (rez ? 35 : 34) : !rez ? 35 : install === 'new' ? 38 : 37
  const spec = { seed: 'trash-mix', index: deals[asset], mode: 'policy' as const, limit, tensors: true,
    liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }
  const plays = ['hedge_fund', 'hostile_architecture', asset]
  let picks = 0
  const rows = Array.from(trace([corp, runner], spec, ({ actions, side, phase, focus }) => {
    if (actions.length === 1) return 0
    if (phase === 'mulligan') return actions.findIndex(a => a.kind === 'keep')
    if (phase === 'action' && side === 'corp') {
      const id = plays.shift()
      return actions.findIndex(a => a.kind === 'play' && a.id === id && (id === 'hedge_fund' || a.server === 'new'))
    }
    if (phase === 'action') return actions.findIndex(a =>
      a.kind === 'run' && a.server === (trashHostile ? 'remote1' : 'remote2'))
    if (phase === 'access') return actions.findIndex(a => a.access === 'trash')
    if (phase === 'choice') {
      if (actions[0].pickPurpose === 'order') return order[picks++]
      if (install && focus?.id === asset) return actions.findIndex(a => a.id === 'regolith_mining_license')
      if (install && focus?.id === 'regolith_mining_license') return actions.findIndex(a => a.server === install)
      return actions.findIndex(a => a.mode === 'decline' || a.answer === !decline)
    }
    const rezzing = actions.findIndex(a => a.kind === 'rez' && (a.id !== asset || rez))
    return rezzing >= 0 ? rezzing : actions.findIndex(a => a.kind === 'continue')
  }))
  const last = rows.at(-2)
  if (picks !== order.length || last?.type !== 'step' || last.phase !== 'response' ||
      last.side !== 'runner' || last.view.run || last.actions[last.choice].kind !== 'continue')
    throw Error('Expected all trash reactions to resolve before Runner priority')
  return rows
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { verify: { type: 'string' } } })
  for (const plan of plans()) {
    const rows = probe(plan)
    const input = rows.map(row => JSON.stringify(row) + '\n').join('')
    if (!values.verify) { process.stdout.write(input); continue }
    const result = spawnSync(values.verify, ['verify', '-'], { input, encoding: 'utf8', windowsHide: true })
    if (result.error) throw result.error
    if (!result.stdout) throw Error('Verifier failed: ' + result.stderr)
    const r = JSON.parse(result.stdout), steps = rows.length - 2
    const matched = result.status === 1 && r.passed === false && r.games === 1 && r.truncated === 1 &&
      r.prefixSteps === steps && r.checkedTensors === steps && r.differentTensors === 0 &&
      r.mismatched === 0 && r.unsupported === 0
    console.log(JSON.stringify({ ...plan, steps, matched, prefix: r.prefixSteps,
      first: r.firstUnsupported ?? r.ruleFailures[0] ?? r.tensorFailures[0] }))
    if (!matched) process.exitCode = 1
  }
}
