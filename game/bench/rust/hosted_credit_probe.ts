/**
 * Legal Standard prefixes for hosted credit payments and reactions.
 *
 * bun bench/rust/hosted_credit_probe.ts --tensors
 * bun bench/rust/hosted_credit_probe.ts --case keiko --branch use --tensors
 *
 * Compare each case's two branches from the same deal. Use hosted credits
 * or preserve them, accept or decline upkeep, accept or decline Shackleton
 * after spending, and install the Toolkit with or without the HQ discount.
 * The order cases spend identically and pick opposite reactions first.
 * Stop after the effect being probed. The trace has no match outcome.
 */
import { once } from 'node:events'
import { parseArgs } from 'node:util'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import type { View } from '../../types.ts'
import { trace } from './oracle.ts'

const corp: Deck = {
  name: 'Hosted credit probe NBN', format: 'standard', side: 'corp', identity: 'nbn_reality_plus',
  cards: {
    witch_hunt: 2, tomorrows_headline: 1, send_a_message: 3, superconducting_hub: 3,
    palisade: 3, manegarm_skunkworks: 2, regolith_mining_license: 3, hedge_fund: 3,
    predictive_planogram: 3, whitespace: 3, ping: 3, tithe: 3, shackleton_grid: 3,
    spin_doctor: 3, balanced_coverage: 2,
  },
}
const vig: Deck = { ...corp, cards: { ...corp.cards, ubiquitous_vig: 3 } }
delete vig.cards.regolith_mining_license
const runner: Deck = {
  name: 'Hosted credit probe Anarch', format: 'standard', side: 'runner', identity: 'esa_afontov_eco_insurrectionist',
  cards: {
    fencer_fueno: 3, trickster_taka: 3, paladin_poemu: 3, mystic_maemi: 3, keiko: 3,
    the_twinning: 3, fermenter: 3, overclock: 3, sure_gamble: 3, rent_rioters: 3,
    t400_memory_diamond: 3, daily_casts: 3, marjanah: 3, penumbral_toolkit: 2, touchstone: 2, the_back: 1, leech: 1,
  },
}
const reactionRunner: Deck = {
  ...runner, cards: { ...runner.cards, strike_fund: 3, steelskin_scarring: 3 },
}
delete reactionRunner.cards.rent_rioters
delete reactionRunner.cards.daily_casts

// Opening deals include the setup cards, or reach them through ordinary
// draws. The only observations used for action selection are seat views.
const seeds: Record<string, number> = {
  fencer: 605, taka: 23, poemu: 187, maemi: 18, penumbral: 170, discount: 8, keiko: 1649,
  hardware: 536, shackleton: 236, 'taka-upkeep': 25, 'fencer-upkeep': 30, 'maemi-upkeep': 33, 'poemu-upkeep': 63,
  'paired-upkeep': 63, 'strike-upkeep': 110, 'steelskin-upkeep': 247,
  'hardware-order': 74, 'empty-order': 8,
}

type Plan = { sites: string[]; actions: string[]; end: 'break' | 'trash' | 'action' | 'upkeep' }
const companions: Record<string, string> = {
  fencer: 'fencer_fueno', taka: 'trickster_taka', poemu: 'paladin_poemu', maemi: 'mystic_maemi',
}
const { fencer, taka, poemu, maemi } = companions
const plans: Record<string, Plan> = {
  fencer: { sites: ['superconducting_hub', 'palisade', 'manegarm_skunkworks'], actions: [fencer, 'marjanah', 'remote1', 'wait', 'rd'], end: 'trash' },
  taka: { sites: ['palisade'], actions: [taka, 'marjanah', 'wait', 'rd'], end: 'break' },
  poemu: { sites: [], actions: [poemu, 'wait', 'rent_rioters', 'fermenter'], end: 'action' },
  maemi: { sites: [], actions: [maemi, 'wait', 'sure_gamble'], end: 'action' },
  penumbral: { sites: ['regolith_mining_license', 'palisade'], actions: ['penumbral_toolkit', 'marjanah', 'wait', 'remote1'], end: 'break' },
  discount: { sites: [], actions: ['hq', 'penumbral_toolkit'], end: 'action' },
  keiko: { sites: ['superconducting_hub', 'palisade'], actions: ['keiko', taka, 'draw', 'wait', 'draw', 'marjanah', 'the_twinning', 'remote1', 'credit', 'credit', 'credit', 'rd'], end: 'break' },
  hardware: { sites: ['palisade'], actions: ['draw', 'touchstone', 'the_back', 'wait', 'credit', 'marjanah', 'overclock'], end: 'break' },
  shackleton: { sites: ['shackleton_grid', 'palisade'], actions: ['penumbral_toolkit', 'marjanah', 'draw', 'rd'], end: 'break' },
}
for (const [key, card] of Object.entries(companions)) {
  // Install, steal, then bank the two turn-start credits to reach three.
  const second = card === poemu ? ['the_twinning'] : []
  plans[key + '-upkeep'] = {
    sites: ['superconducting_hub'], actions: [card, ...second, 'remote1', 'wait', 'wait'], end: 'upkeep',
  }
}
plans['paired-upkeep'] = {
  sites: ['superconducting_hub'], actions: [poemu, taka, 'remote1', 'wait', 'wait'], end: 'upkeep',
}
plans['strike-upkeep'] = plans['steelskin-upkeep'] = plans['maemi-upkeep']
plans['hardware-order'] = {
  sites: ['regolith_mining_license'], actions: ['the_back', 'touchstone', 'wait', 'the_twinning', 'credit', 'credit', 'overclock'], end: 'trash',
}
plans['empty-order'] = {
  sites: ['ubiquitous_vig'], actions: ['penumbral_toolkit', 'the_twinning', 'credit', 'remote1'], end: 'trash',
}
const reaction = (name: string) => name === 'strike-upkeep' || name === 'steelskin-upkeep'
export const scenarios = Object.keys(plans)
const branches = ['use', 'pass'] as const

function policy(name: string, accept: boolean) {
  const plan = plans[name]
  const order = name.endsWith('-order')
  let installed = 0, script = name === 'discount' && !accept ? 1 : 0, wait = 0, step = -1, done = false, trashed = false
  const funding: { step: number; source: string; pick: number; cost: number }[] = []
  function choose(v: View) {
    step++
    const { actions, phase, side, turn, runner, corp } = v
    const kind = (k: string) => actions.findIndex(a => a.kind === k)
    if (phase === 'mulligan') return kind('keep')
    if (v.funding) {
      const source = v.focus?.id
      // Keep Overclock available so the installed hardware can pay instead.
      const pick = (order || accept || name === 'shackleton') && source !== 'overclock' ? 0 : actions.length - 1
      const amount = actions[pick].mode
      if (!source || typeof amount !== 'number') throw Error('Unexpected payment in ' + name)
      funding.push({ step, source, pick: amount, cost: v.funding.cost })
      return pick
    }
    if (order && actions[0].pickPurpose === 'order') return accept ? 0 : actions.length - 1
    if (plan.end === 'break' && script === plan.actions.length && phase === 'movement' ||
        plan.end === 'upkeep' && turn >= 4 ||
        plan.end === 'trash' && trashed) done = true
    if (done) {
      const pass = actions.findIndex(a => a.kind === 'continue' || a.access === 'leave')
      return pass < 0 ? 0 : pass
    }
    if (phase === 'action' && side === 'corp' && corp.clicks) {
      const id = plan.sites[installed++]
      if (!id) return kind('credit')
      const dest = id === 'superconducting_hub' || id === 'regolith_mining_license' || id === 'ubiquitous_vig' ? 'new' :
        name === 'penumbral' ? 'remote1' : 'rd'
      return actions.findIndex(a => a.kind === 'play' && a.id === id && a.server === dest)
    }
    // A wait uses the remaining clicks for credits before continuing next turn.
    if (phase === 'action' && side === 'runner' && runner.clicks) {
      if (wait && turn === wait) return kind('credit')
      const next = plan.actions[script]
      if (!next) {
        if (plan.end === 'action') done = true
        return kind('credit')
      }
      script++
      if (next === 'wait') { wait = turn; return kind('credit') }
      if (next === 'draw' || next === 'credit') return kind(next)
      if (next === 'hq' || next === 'remote1' || next === 'rd')
        return actions.findIndex(a => a.kind === 'run' && a.server === next)
      return actions.findIndex(a => a.kind === 'play' && a.id === next)
    }
    const rez = actions.findIndex(a => a.kind === 'rez' && (a.id === 'palisade' || a.id === 'shackleton_grid'))
    if (rez >= 0) return rez
    // One automatic break can trigger payment and on-spend abilities
    // several times. Each prompt must settle before the next activation.
    if (phase === 'encounter-ice') {
      const auto = actions.findIndex(a => a.dynamic === 'auto-pump-and-break')
      if (auto >= 0) return auto
    }
    if (phase === 'access') {
      if (order || v.accessing?.id === 'manegarm_skunkworks') {
        trashed = true
        return actions.findIndex(a => a.access === 'trash')
      }
      const leave = actions.findIndex(a => a.access === 'leave')
      return leave < 0 ? 0 : leave
    }
    if (order) {
      const remote = actions.findIndex(a => a.mode === 'remote1' || a.server === 'remote1')
      if (remote >= 0) return remote
    }
    if (name === 'poemu-upkeep' && actions.every(a => a.pickPurpose === 'trash')) {
      return actions.findIndex(a => a.id === (accept ? 'the_twinning' : poemu))
    }
    if (name === 'paired-upkeep' && actions.every(a => a.pickPurpose === 'trash')) {
      return actions.findIndex(a => a.id === (accept ? taka : poemu))
    }
    // Both branches pay Maemi's cost and differ on the trashed event's offer.
    if (reaction(name) && v.focus?.id === maemi) return actions.findIndex(a => a.answer)
    if (name === 'shackleton' || plan.end === 'upkeep') {
      const choice = actions.findIndex(a => a.answer === accept)
      if (choice >= 0) return choice
    }
    const target = v.servers.find(s => s.id === 'rd')?.root[0]
    const pick = actions.findIndex(a => (a.pickPurpose === 'access' && a.card === target?.uid) || a.mode === 'rd' || a.server === 'rd')
    if (pick >= 0) return pick
    const decline = actions.findIndex(a => a.mode === 'decline' || a.answer === false)
    if (decline >= 0) return decline
    for (const k of ['continue', 'pass', 'end-turn']) if (kind(k) >= 0) return kind(k)
    return 0
  }
  return { choose, funding, settled: () => done }
}

export function probe(name: string, branch: typeof branches[number] = 'use', tensors = false) {
  if (!Object.hasOwn(plans, name)) throw Error('Unknown hosted credit case ' + name)
  const list = reaction(name) ? reactionRunner : runner
  const opponent = name === 'empty-order' ? vig : corp
  if (!canPair(opponent, list) || validate(opponent).length || validate(list).length)
    throw Error('Invalid Standard hosted credit registrations')
  const spec = { seed: 'hosted', index: seeds[name], mode: 'economy' as const }
  const plan = policy(name, branch === 'use')
  const picks: number[] = []
  for (const row of trace([opponent, list], { ...spec, limit: 180 }, plan.choose)) {
    if (row.type === 'step') picks.push(row.choice)
    if (plan.settled()) break
  }
  if (!plan.settled()) throw Error('Incomplete hosted credit probe ' + name + '/' + branch)
  // Replaying the prefix gives the oracle the exact stop point, including
  // any RNG calls and the full referee state after the last legal choice.
  let i = 0
  const options = { ...spec, limit: picks.length, tensors }
  const rows = Array.from(trace([opponent, list], options, () => picks[i++]), row =>
    row.type === 'game' ? { ...row, mode: 'hosted-credit', paymentCase: name, branch } : row)
  return { rows, funding: plan.funding }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: {
    case: { type: 'string' }, branch: { type: 'string' }, tensors: { type: 'boolean' },
  } })
  const selected = branches.filter(s => values.branch === undefined || s === values.branch)
  if (!selected.length) throw Error('Expected --branch use|pass')
  for (const name of values.case === undefined ? scenarios : [values.case])
    for (const branch of selected)
      for (const row of probe(name, branch, values.tensors).rows)
        if (!process.stdout.write(JSON.stringify(row) + '\n')) await once(process.stdout, 'drain')
}
