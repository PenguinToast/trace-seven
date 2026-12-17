/**
 * Six legal Open prefixes. Click through Brân, or automatically break it
 * using credits or counters. Accept or decline Flux Capacitor between
 * activations and stop at the Runner's first pass with all arrows broken.
 *
 * node --experimental-strip-types bench/rust/flux_probe.ts [--verify EXE]
 * Without --verify stdout is private referee JSONL, including hidden hands.
 */
import { spawnSync } from 'node:child_process'
import { parseArgs } from 'node:util'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const corp: Deck = {
  name: 'Brân', side: 'corp', format: 'open', identity: 'weyland_consortium_built_to_last',
  cards: {
    send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
    b_1001: 3, flyswatter: 3, hedge_fund: 3, lamplighter: 3, mahkota_langit_grid: 3,
    napd_cordon: 3, palisade: 3, petty_cash: 3, regolith_mining_license: 3, tithe: 3,
    whitespace: 3, bran_1_0: 3,
  },
}
const runner: Deck = {
  name: 'Flux', side: 'runner', format: 'open', identity: 'captain_padma_isbister_intrepid_explorer',
  cards: {
    flux_capacitor: 3, dr_nuka_vrolyck: 3, cleaver: 3, aircheck: 3, azimat: 3, beta_build: 3,
    burner: 3, cataloguer: 3, chromatophores: 3, coalescence: 3, conduit: 3, cordyceps: 3,
    creative_commission: 3, endurance: 3, sure_gamble: 3,
  },
}
const plans = {
  clicks: { index: 953, limit: 73, actions: ['sure_gamble', 'flux_capacitor', 'dr_nuka_vrolyck', 'credit', 'hq'] },
  cleaver: { index: 953, limit: 79, actions: ['sure_gamble', 'credit', 'credit', 'credit',
    'flux_capacitor', 'dr_nuka_vrolyck', 'cleaver', 'hq'] },
  // The successful Archives run supplies Endurance's fourth power counter.
  endurance: { index: 353, limit: 76, actions: ['sure_gamble', 'flux_capacitor', 'endurance', 'archives', 'hq'] },
}

export function probe(method: keyof typeof plans, charge: boolean) {
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid Flux probe registrations')
  const { index, limit, actions: plan } = plans[method]
  const spec = { seed: 'break-charge', index, mode: 'policy' as const, limit, tensors: true,
    liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }
  let installed = false, turnAction = 0, offers = 0
  const rows = Array.from(trace([corp, runner], spec, ({ side, phase, actions, focus }) => {
    if (actions.length === 1) return 0
    if (phase === 'mulligan') return actions.findIndex(a => a.kind === 'keep')
    if (phase === 'action' && side === 'corp') {
      if (installed) return actions.findIndex(a => a.kind === 'credit')
      installed = true
      return actions.findIndex(a => a.kind === 'play' && a.id === 'bran_1_0' && a.server === 'hq')
    }
    if (phase === 'action') {
      const next = plan[turnAction++]
      if (next === 'archives' || next === 'hq') return actions.findIndex(a => a.kind === 'run' && a.server === next)
      return actions.findIndex(a => next === 'credit' ? a.kind === 'credit' : a.kind === 'play' && a.id === next)
    }
    if (phase === 'choice') {
      if (focus?.id === 'flux_capacitor') {
        offers++
        return actions.findIndex(a => charge ? a.kind === 'select' : a.mode === 'decline')
      }
      if (side === 'corp') return 0 // Discard the first card at the hand limit.
      if (focus?.id === 'cleaver') return actions.findIndex(a => a.mode === 'decline')
      return actions.findIndex(a => a.subIndex !== undefined)
    }
    if (phase === 'encounter-ice' && side === 'runner')
      return actions.findIndex(a => method === 'clicks' ? a.kind === 'runner-ability' : a.dynamic === 'auto-pump-and-break')
    return actions.findIndex(a => a.kind === 'rez' && a.id === 'bran_1_0' || a.kind === 'continue')
  }))
  const last = rows.at(-2)
  if (offers !== 1 || last?.type !== 'step' || last.phase !== 'encounter-ice' ||
      last.side !== 'runner' || last.actions[last.choice].kind !== 'continue')
    throw Error('Expected one Flux charge followed by a completed break')
  return rows
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { verify: { type: 'string' } } })
  for (const method of ['clicks', 'cleaver', 'endurance'] as const) for (const charge of [false, true]) {
    const rows = probe(method, charge)
    const input = rows.map(row => JSON.stringify(row) + '\n').join('')
    if (!values.verify) { process.stdout.write(input); continue }
    const result = spawnSync(values.verify, ['verify', '-'], { input, encoding: 'utf8', windowsHide: true })
    if (result.error) throw result.error
    if (!result.stdout) throw Error('Verifier failed: ' + result.stderr)
    const r = JSON.parse(result.stdout), steps = rows.length - 2
    const matched = result.status === 1 && r.passed === false && r.games === 1 && r.truncated === 1 &&
      r.prefixSteps === steps && r.checkedTensors === steps && r.differentTensors === 0 &&
      r.mismatched === 0 && r.unsupported === 0
    console.log(JSON.stringify({ method, charge, steps, matched, prefix: r.prefixSteps,
      first: r.firstUnsupported ?? r.ruleFailures[0] ?? r.tensorFailures[0] }))
    if (!matched) process.exitCode = 1
  }
}
