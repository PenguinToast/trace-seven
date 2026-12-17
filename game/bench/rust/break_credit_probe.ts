/**
 * Legal Open prefixes, one deal, four branches. The Tungsten Tailor makes
 * Gold Farmer strength zero. Break one or both subroutines in one Boomerang
 * activation, with or without one extra credit before the run.
 *
 * node --experimental-strip-types bench/rust/break_credit_probe.ts [--verify EXE]
 * Without --verify stdout is a private oracle trace, never a finished game.
 */
import { spawnSync } from 'node:child_process'
import { parseArgs } from 'node:util'
import { decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const corp: Deck = {
  name: 'Break credits', format: 'open', side: 'corp', identity: 'gamenet_where_dreams_are_real',
  cards: {
    witch_hunt: 2, tomorrows_headline: 1, send_a_message: 3, superconducting_hub: 3,
    palisade: 3, manegarm_skunkworks: 3, regolith_mining_license: 3, hedge_fund: 3,
    predictive_planogram: 3, whitespace: 3, ping: 3, tithe: 3, gold_farmer: 3,
    spin_doctor: 3, balanced_coverage: 2, nico_campaign: 3, offworld_office: 1,
  },
}
const { unity, ...core } = decks.docklands.cards
const runner: Deck = {
  ...decks.docklands, format: 'open',
  cards: { ...core, boomerang: 3, the_tungsten_tailor: 2, t400_memory_diamond: 3, cleaver: 1 },
}

export function probe(bank: boolean, both: boolean) {
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid break credit probe registrations')
  // Stop on the first priority pass after the break. Banking one credit
  // consumes an action and two additional passes in the response window.
  const spec = { seed: 'weak-break', index: 107, mode: 'policy' as const, limit: bank ? 43 : 40,
    tensors: true, liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }
  const installs = ['the_tungsten_tailor', 'boomerang']
  let installed = false, earn = bank
  return Array.from(trace([corp, runner], spec, ({ side, phase, actions }) => {
    if (actions.length === 1) return 0
    if (phase === 'mulligan') return actions.findIndex(a => a.kind === 'keep')
    if (phase === 'action' && side === 'corp') {
      if (installed) return actions.findIndex(a => a.kind === 'credit')
      installed = true
      return actions.findIndex(a => a.kind === 'play' && a.id === 'gold_farmer' && a.server === 'rd')
    }
    if (phase === 'action') {
      const id = installs.shift()
      if (id) return actions.findIndex(a => a.kind === 'play' && a.id === id)
      if (earn) {
        earn = false
        return actions.findIndex(a => a.kind === 'credit')
      }
      return actions.findIndex(a => a.kind === 'run' && a.server === 'rd')
    }
    if (phase === 'choice') {
      const first = actions.findIndex(a => a.subIndex === 0)
      return first >= 0 ? first : actions.findIndex(a => both ? a.subIndex === 1 : a.mode === 'done')
    }
    return actions.findIndex(a => a.kind === 'rez' && a.id === 'gold_farmer' ||
      a.kind === 'ability' && a.id === 'boomerang')
  }))
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { verify: { type: 'string' } } })
  for (const bank of [false, true]) for (const both of [false, true]) {
    const rows = probe(bank, both)
    const input = rows.map(row => JSON.stringify(row) + '\n').join('')
    if (!values.verify) { process.stdout.write(input); continue }
    const result = spawnSync(values.verify, ['verify', '-'], { input, encoding: 'utf8', windowsHide: true })
    if (result.error) throw result.error
    if (!result.stdout) throw Error('Verifier failed: ' + result.stderr)
    const r = JSON.parse(result.stdout)
    const steps = rows.length - 2
    const matched = result.status === 1 && r.passed === false && r.games === 1 && r.truncated === 1 &&
      r.prefixSteps === steps && r.checkedTensors === steps && r.differentTensors === 0 &&
      r.mismatched === 0 && r.unsupported === 0
    console.log(JSON.stringify({ bank, both, steps, matched, prefix: r.prefixSteps,
      first: r.firstUnsupported ?? r.ruleFailures[0] ?? r.tensorFailures[0] }))
    if (!matched) process.exitCode = 1
  }
}
