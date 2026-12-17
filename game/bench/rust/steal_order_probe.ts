/**
 * Legal Open breaches through the response after a steal. The stolen
 * agenda can still supply a Corp trigger from the Runner's score area.
 * Case numbers are zero-based. Default stdout is private referee JSONL.
 *
 * node --experimental-strip-types bench/rust/steal_order_probe.ts [--case N] [--verify EXE]
 * 0 empty HQ, 22 Tao + Hermes, 28 Lamplighter moves, 84 Divested Trust first,
 * 92 a trashed Tucana returned to HQ with its steal ability still pending.
 */
import { spawnSync } from 'node:child_process'
import { parseArgs } from 'node:util'
import { decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import type { View } from '../../types.ts'
import { trace } from './oracle.ts'

const poetri = 'poetri_luxury_brands_all_the_rage', epiphany = 'epiphany_analytica_nations_undivided'
const recall = 'perfect_recall', phat = 'phat_gioan_baotixita', vera = 'vera_ivanovna_shuyskaya'
const room = 'the_red_room', lamp = 'lamplighter', tao = 'tao_salonga_telepresence_magician'
const send = 'send_a_message', office = 'offworld_office', headline = 'tomorrows_headline'
const divest = 'divested_trust', spire = 'the_basalt_spire'

// Registration, shuffle index and agenda. Each alternative uses the same
// actual opening hand, including the branches with no targets left in HQ.
const deals = {
  ordinary: ['poetri', 25, office], message: ['poetri', 117, send], noIce: ['poetri', 41, send],
  epiphany: ['power', 20, office], tag: ['power', 20, headline], inert: ['power', 0, send],
  lamp: ['power', 0, send], phat: ['phat', 10, office], vera: ['vera', 10, office],
  tagPower: ['phat', 11, headline], tagDamage: ['vera', 11, headline],
  divest: ['trust', 80, office], spire: ['trust', 452, spire], tucana: ['trust', 232, spire],
  retained: ['trust', 173, spire],
} as const
type Deal = keyof typeof deals
type Plan = {
  name: Deal
  corp: number[]
  runner?: number
  tao?: boolean
  hermes?: boolean
  install?: boolean
  swap?: boolean
  rez?: boolean
  phat?: boolean
  vera?: boolean
  divest?: boolean
  recover?: boolean
}

export function* plans(): Generator<Plan> {
  for (const first of [0, 1]) yield { name: 'ordinary', corp: [first] }
  for (const name of ['message', 'noIce'] as const)
    for (const first of [0, 1, 2]) for (const second of [0, 1])
      yield { name, corp: [first, second], rez: second === 1 }
  for (const first of [0, 1]) for (const install of [false, true])
    yield { name: 'ordinary', corp: [first], hermes: true, install }
  for (const first of [0, 1]) for (const second of [0, 1])
    yield { name: 'message', corp: [first, second], hermes: true, install: true, rez: true }
  for (const runner of [0, 1]) for (const first of [0, 1])
    yield { name: 'ordinary', corp: [first], runner, tao: true, hermes: true, swap: true, install: true }
  for (const swap of [false, true]) for (const first of [0, 2])
    yield { name: 'lamp', corp: [first, 1, 0], tao: true, swap }
  for (const name of ['epiphany', 'phat', 'tagDamage'] as const)
    for (const first of [0, 1, 2]) for (const second of [0, 1])
      yield { name, corp: [first, second], vera: second === 1, phat: first > 0 }
  for (const name of ['tag', 'tagPower', 'inert'] as const)
    for (const first of [0, 1, 2, 3]) for (const second of [0, 2])
      yield { name, corp: [first, second, first % 2], vera: second === 2, phat: first > 0 }
  for (const first of [0, 1]) for (const reveal of [false, true])
    yield { name: 'vera', corp: [first], vera: reveal, phat: reveal }
  for (const first of [0, 1]) for (const accept of [false, true])
    yield { name: 'divest', corp: [first], divest: accept }
  for (const name of ['spire', 'tucana'] as const)
    for (const first of [0, 1, 2]) for (const second of [0, 1])
      yield { name, corp: [first, second], divest: true, recover: true }
  yield { name: 'retained', corp: [0, 1], recover: true }
}

function registration(plan: Plan): [Deck, Deck] {
  const [group] = deals[plan.name]
  const cards: Deck['cards'] = {
    send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
    b_1001: 3, csr_campaign: 3, flyswatter: 3, hedge_fund: 3, lamplighter: 3, mahkota_langit_grid: 3,
    palisade: 3, regolith_mining_license: 3, tithe: 3, whitespace: 3,
  }
  let identity = epiphany
  if (group === 'poetri') {
    identity = poetri
    delete cards.hedge_fund
    Object.assign(cards, { [recall]: 3, nico_campaign: 3, bass_ch1r180g4: 3 })
  } else if (group === 'trust') {
    identity = 'weyland_consortium_built_to_last'
    delete cards.superconducting_hub
    delete cards.send_a_message
    Object.assign(cards, { [divest]: 3, [spire]: 3, [recall]: 3, tucana: 3 })
  } else {
    if (group === 'vera') identity = 'editorial_division_ad_nihilum'
    delete cards.orbital_superiority
    if (group === 'power') Object.assign(cards, { [recall]: 3, [room]: 3, [headline]: 1 })
    else Object.assign(cards, { [vera]: 3, [phat]: 3, [headline]: 1 })
  }
  const corp: Deck = { name: 'Steal reactions', side: 'corp', format: 'open', identity, cards }
  const { unity, ...list } = decks.docklands.cards
  const runner: Deck = plan.tao ? {
    name: 'Magician', format: 'open', side: 'runner', identity: tao, cards: {
      aircheck: 3, azimat: 3, beta_build: 3, burner: 3, cataloguer: 3, chromatophores: 3,
      coalescence: 3, conduit: 3, cordyceps: 3, creative_commission: 3, endurance: 3,
      sure_gamble: 3, hermes: 3, flux_capacitor: 3, mayfly: 3,
    },
  } : { name: 'Hands off', side: 'runner', format: 'open', identity: decks.docklands.identity,
    cards: { ...list, hermes: unity } }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid steal-order registrations')
  return [corp, runner]
}

function policy(plan: Plan) {
  const [group, , agenda] = deals[plan.name]
  const retained = plan.name === 'retained'
  const trust = group === 'trust' && !retained, empty = group === 'poetri'
  const turn = trust || empty ? 3 : plan.name === 'lamp' ? 2 : 1
  const remote = trust ? 'remote2' : 'remote1'
  const grid = plan.name === 'tucana' ? 'tucana' : recall
  const plays = plan.name === 'lamp' ? [send, recall, lamp, 'flyswatter']
    : retained ? [agenda, 'tucana', recall]
    : empty ? [agenda, recall]
    : trust ? [divest, 'advance', 'advance', plan.name === 'divest' ? 'credit' : 'hedge_fund', 'advance', agenda, grid]
    : group === 'power' ? [agenda, recall, room] : [agenda, phat, vera]
  let installed = false, ran = false, orders = 0
  return (v: View) => {
    const { actions, phase, side } = v
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    if (actions.length === 1) return 0
    if (phase === 'mulligan') return find('keep')
    if (phase === 'choice') {
      const id = v.focus?.id
      if (actions[0].pickPurpose === 'order') return side === 'corp' ? plan.corp[orders++] : plan.runner ?? -1
      if (actions[0].pickPurpose === 'access') {
        if (retained && find('choice', 'tucana') >= 0) return find('choice', 'tucana')
        return actions.findIndex(a => a.id !== grid)
      }
      if (id === 'hermes') {
        const target = v.servers.find(s => s.ice.length)?.ice[0]
        return actions.findIndex(a => a.card === target?.uid)
      }
      if (id === tao) return plan.swap ? 0 : actions.findIndex(a => a.mode === 'decline')
      if (id === lamp) return 0 // Pay to avoid the tag and continue the run.
      if (id === poetri && plan.install) return 0
      if (id === send && plan.rez && actions.some(a => a.id === 'palisade'))
        return actions.findIndex(a => a.id === 'palisade')
      if (id === phat && plan.phat) return actions.length - 1
      if ((id === vera && plan.vera) || (id === divest && plan.divest) || (id === spire && plan.recover)) return 0
      const decline = actions.findIndex(a => a.mode === 'decline' || a.answer === false)
      return decline < 0 ? 0 : decline
    }
    if (phase === 'action' && side === 'corp') {
      const next = plays.shift()
      // Empty HQ by installing each remaining card over three turns.
      if (!next && empty && v.corp.hand.length) return find('play', v.corp.hand[0].id!, 'new')
      if (!next || next === 'credit') return find('credit')
      if (next === 'advance') return find('advance', divest)
      const server = next === grid || next === lamp || next === 'tucana' ? remote : next === room || next === 'flyswatter' ? 'hq'
        : next === 'hedge_fund' ? undefined : 'new'
      return find('play', next, server)
    }
    if (phase === 'action') {
      if (v.turn !== turn || ran) return find('credit')
      if (plan.hermes && !installed) {
        installed = true
        return find('play', 'hermes')
      }
      ran = true
      return find('run', undefined, remote)
    }
    if (phase === 'access') {
      if (retained && v.focus?.id === 'tucana') return actions.findIndex(a => a.access === 'trash')
      return actions.findIndex(a => a.access === 'steal' || a.access === 'leave')
    }
    if (find('score', divest) >= 0) return find('score', divest)
    const rez = actions.findIndex(a => a.kind === 'rez' && [recall, 'tucana', room, phat, vera, lamp].includes(a.id!))
    return rez >= 0 ? rez : find('continue')
  }
}

export function probe(plan: Plan) {
  const pair = registration(plan), choose = policy(plan)
  const [, index] = deals[plan.name]
  const spec = { seed: 'e79-steal', index, mode: 'policy' as const, limit: 186 }
  const choices: number[] = []
  let stolen = false, followedUp = plan.name !== 'retained'
  for (const row of trace(pair, spec, v => {
    const i = choose(v)
    choices.push(i)
    return i
  })) {
    if (row.type !== 'step') continue
    if (row.actions[row.choice].access === 'steal') stolen = true
    // Exercise the next click after the recovered upgrade's effect ends.
    if (stolen && row.phase === 'action') followedUp = true
    if (!stolen || !followedUp || row.phase !== 'response' || row.view.run) continue
    let i = 0
    return Array.from(trace(pair, { ...spec, limit: choices.length, tensors: true,
      liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }, () => choices[i++]))
  }
  throw Error('Expected a steal and a completed breach')
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { case: { type: 'string' }, verify: { type: 'string' } } })
  const cases = [...plans()]
  if (values.case !== undefined && !cases[Number(values.case)]) throw Error('Unknown steal-order case')
  for (const [index, plan] of cases.entries()) {
    if (values.case !== undefined && index !== Number(values.case)) continue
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
    console.log(JSON.stringify({ index, ...plan, steps, matched, prefix: r.prefixSteps,
      first: r.firstUnsupported ?? r.ruleFailures[0] ?? r.tensorFailures[0] }))
    if (!matched) process.exitCode = 1
  }
}
