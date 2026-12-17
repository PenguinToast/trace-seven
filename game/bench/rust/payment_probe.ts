/**
 * Ordinary Standard games stopped just after one Runner payment sequence.
 * Run from game/ and pipe JSONL to the native verifier. These prefixes are
 * regression fixtures and carry no evidence about finished-game strength.
 *
 * bun bench/rust/payment_probe.ts --tensors
 * bun bench/rust/payment_probe.ts --case mixed-break --split min --tensors
 */
import { once } from 'node:events'
import { parseArgs } from 'node:util'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import type { View } from '../../types.ts'
import { trace } from './oracle.ts'

const corp: Deck = {
  name: 'Payment probe NBN', format: 'standard', side: 'corp', identity: 'nbn_reality_plus',
  cards: {
    witch_hunt: 3, tomorrows_headline: 1, send_a_message: 3, superconducting_hub: 1,
    palisade: 3, manegarm_skunkworks: 3, regolith_mining_license: 3, hedge_fund: 3,
    predictive_planogram: 3, whitespace: 3, ping: 3, tithe: 3, government_subsidy: 3,
    spin_doctor: 3, balanced_coverage: 2,
  },
}
const runner: Deck = {
  name: 'Payment probe Criminal', format: 'standard', side: 'runner',
  identity: 'zahya_sadeghi_versatile_smuggler',
  cards: {
    azimat: 3, mantle: 3, cezve: 3, marjanah: 3, overclock: 3, sure_gamble: 3,
    mutual_favor: 3, red_team: 3, telework_contract: 3, carmen: 3, t400_memory_diamond: 2,
    verbal_plasticity: 2, pennyshaver: 2, docklands_pass: 2, jailbreak: 2,
  },
}

// These seeds deal each required card naturally, allowing the manual policy
// to keep both opening hands. The reverse pair changes only installation order.
const cases: Record<string, { index: number; install: string[]; card: string; event?: boolean; bad?: boolean }> = {
  mantle: { index: 7, install: ['mantle', 'marjanah'], card: 'palisade' },
  azimat: { index: 24, install: ['azimat'], card: 'manegarm_skunkworks' },
  cezve: { index: 30, install: ['cezve', 'marjanah'], card: 'palisade' },
  overclock: { index: 52, install: ['marjanah'], card: 'palisade', event: true },
  'bad-pub': { index: 4, install: ['marjanah'], card: 'palisade', bad: true },
  'double-mantle': { index: 208, install: ['mantle', 'mantle', 'marjanah'], card: 'palisade' },
  'double-azimat': { index: 85, install: ['azimat', 'azimat'], card: 'manegarm_skunkworks' },
  'mixed-break': { index: 3584, install: ['mantle', 'cezve', 'marjanah'], card: 'palisade', bad: true, event: true },
  'mixed-trash': { index: 525, install: ['azimat', 'cezve'], card: 'manegarm_skunkworks', bad: true, event: true },
  'reverse-trash': { index: 525, install: ['cezve', 'azimat'], card: 'manegarm_skunkworks', bad: true, event: true },
  remote: { index: 42, install: ['cezve', 'azimat'], card: 'regolith_mining_license' },
}
export const scenarios = Object.keys(cases)
const splits = ['min', 'mix', 'max'] as const
type Split = typeof splits[number]
type FundingStep = { step: number; source: string; cost: number; modes: number[]; pick: number }

// Each focus in a multi-source payment offers a bounded range. Identify the
// specific copy in the acting view, including two copies of the same program.
function contribution(v: View, step: number, split: Split): FundingStep {
  const { cost, sources } = v.funding!
  const account = sources.find(s => s.assigned === undefined)
  if (!account) throw Error('Missing unassigned source')
  const slot = v.rig.findIndex(f => f.uid === account.uid)
  const source = account.kind !== 'card' ? account.kind :
    slot >= 0 ? v.rig[slot].id + '.' + slot : v.runner.other.find(f => f.uid === account.uid)?.id
  if (!source) throw Error('Missing funding source in acting view')
  const modes = v.actions.map(a => {
    if (typeof a.mode !== 'number') throw Error('Expected numeric contributions')
    return a.mode
  })
  const lo = Math.min(...modes), hi = Math.max(...modes)
  const pick = split === 'max' ? hi : split === 'min' || source === 'run' ? lo : Math.max(lo, Math.min(1, hi))
  return { step, source, cost, modes, pick }
}

function policy(name: string, split: Split) {
  const { install, card, event, bad } = cases[name]
  const remote = card === 'regolith_mining_license'
  const server = remote ? 'remote1' : 'rd'
  const funding: FundingStep[] = []
  let step = -1, settled = false
  function choose(v: View) {
    step++
    const { actions, runner, corp, rig, servers, phase, side } = v
    const kind = (what: string) => actions.findIndex(a => a.kind === what)
    const plays = (id: string, destination?: string) =>
      actions.findIndex(a => a.kind === 'play' && a.id === id && a.server === destination)
    if (v.funding) {
      const payment = contribution(v, step, split)
      funding.push(payment)
      return payment.modes.indexOf(payment.pick)
    }
    if (funding.length) {
      settled = true
      const pass = actions.findIndex(a => a.kind === 'continue' || a.access === 'leave')
      return pass < 0 ? 0 : pass
    }
    if (phase === 'mulligan') return kind('keep')
    if (phase === 'action' && side === 'corp' && corp.clicks) {
      if (bad && !corp.badPub && !servers.some(s => s.id === 'remote1')) return plays('witch_hunt', 'new')
      if (!servers.some(s => [...s.ice, ...s.root].some(f => f.id === card))) return plays(card, remote ? 'new' : server)
      return kind('credit')
    }
    if (phase === 'action' && side === 'runner' && runner.clicks) {
      const run = (where: string) => actions.findIndex(a => a.kind === 'run' && a.server === where)
      // Steal Witch Hunt, then wait a turn so Marjanah has no discount.
      if (bad && !corp.badPub) return run('remote1')
      if (rig.length < install.length) return plays(install[rig.length])
      // Preserve a legal all-pool option except in the deliberately tight remote.
      if ((bad && v.turn === 1) || (!remote && runner.credits < (event ? 4 : 3))) return kind('credit')
      return event ? plays('overclock') : run(server)
    }
    if (card === 'palisade' && kind('rez') >= 0 && v.run) return kind('rez')
    if (v.run?.server === server && phase === 'encounter-ice' && side === 'runner') {
      const i = actions.findIndex(a => a.dynamic === 'auto-pump-and-break')
      if (i >= 0) return i
    }
    if (phase === 'access') {
      const take = actions.findIndex(a => a.access === 'steal' || a.access === 'trash')
      if (take >= 0) return take
    }
    const destination = actions.findIndex(a => a.server === server || a.mode === server)
    if (destination >= 0) return destination
    const target = servers.find(s => s.id === server)?.root[0]
    const access = actions.findIndex(a => a.pickPurpose === 'access' && a.card === target?.uid)
    if (access >= 0) return access
    const decline = actions.findIndex(a => a.mode === 'decline' || a.answer === false)
    if (decline >= 0) return decline
    for (const k of ['continue', 'pass', 'end-turn']) if (kind(k) >= 0) return kind(k)
    return 0
  }
  return { choose, funding, settled: () => settled }
}

export function probe(name: string, split: Split = 'mix', tensors = false) {
  if (!Object.hasOwn(cases, name)) throw Error('Unknown payment case ' + name)
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid Standard payment registrations')
  const spec = { seed: 'payment', index: cases[name].index, mode: 'economy' as const }
  const plan = policy(name, split)
  // Replay the same legal indices up to the first post-debit decision. This
  // gives trace() an exact limit and preserves its real final state and RNG.
  const picks: number[] = []
  for (const row of trace([corp, runner], { ...spec, limit: 120 }, plan.choose)) {
    if (row.type === 'step') picks.push(row.choice)
    if (plan.settled()) break
  }
  if (!plan.settled()) throw Error('Payment not reached: ' + name + '/' + split)
  let i = 0
  const options = { ...spec, limit: picks.length, tensors }
  const rows = Array.from(trace([corp, runner], options, () => picks[i++]), row =>
    row.type === 'game' ? { ...row, mode: 'payment', paymentCase: name, split } : row)
  return { rows, funding: plan.funding }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: {
    case: { type: 'string' }, split: { type: 'string' }, tensors: { type: 'boolean' },
  } })
  const selected = splits.filter(s => values.split === undefined || s === values.split)
  if (!selected.length) throw Error('Expected --split min|mix|max')
  for (const name of values.case === undefined ? scenarios : [values.case])
    for (const split of selected)
      for (const row of probe(name, split, values.tensors).rows)
        if (!process.stdout.write(JSON.stringify(row) + '\n')) await once(process.stdout, 'drain')
}
