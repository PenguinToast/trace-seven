/**
 * Open score windows through the next priority or actual terminal result.
 * Cases 0–7 include empty Archives, 8–13 shrinking R&D, 14–24 Big Deal,
 * and 25–28 Azef Protocol with Word on the Street. Private referee JSONL.
 *
 * node --experimental-strip-types bench/rust/score_order_probe.ts [--case N] [--verify EXE]
 */
import { spawnSync } from 'node:child_process'
import { parseArgs } from 'node:util'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import type { View } from '../../types.ts'
import { trace } from './oracle.ts'

const precision = 'haas_bioroid_precision_design', poetri = 'poetri_luxury_brands_all_the_rage'
const tao = 'tao_salonga_telepresence_magician', recall = 'perfect_recall', lamp = 'lamplighter'
const send = 'send_a_message', office = 'offworld_office', hub = 'superconducting_hub', big = 'big_deal'
const azef = 'azef_protocol', word = 'word_on_the_street', pantograph = 'pantograph', hedge = 'hedge_fund'

const credits = (n: number): string[] => Array(n).fill('credit')
const normal = [office, 'advance', 'advance', 'advance', 'advance']
const program = ['sure_gamble', pantograph, 'nanuq']
const message = [send, 'palisade', 'advance', ...credits(13), big]
const support = ['palisade', 'whitespace'], grip = ['sure_gamble', word, 'simulchip', 'mayfly']
// Cards are played in order. Spend unused clicks on credits.
const deals = {
  plain: [18, office, normal, []],
  runner: [18, office, normal, program],
  lamp: [182, office, [office, recall, lamp, ...credits(2), ...normal.slice(1)], [pantograph, 'remote1']],
  tiny: [1, hub, [hub, 'advance', 'advance'], []],
  message: [53, send, message, [pantograph]],
  office: [18, office, [office, ...credits(12), big], program],
  word: [10, office, [hedge, ...credits(8), office, big], [word]],
  older: [11, send, message, [word, 'credit', 'nanuq']],
  victory: [50, send, [hedge, ...normal, ...normal, send, 'advance', ...credits(3), big], [pantograph]],
  sameTurn: [38, azef, [...support, ...credits(13), azef, big], grip],
  priorTurn: [38, azef, [...support, azef, 'advance', 'advance', 'advance'], grip],
} as const

type Plan = {
  name: keyof typeof deals
  corp?: number[]
  runner?: number[]
  rd?: number
  draw?: boolean
  recover?: boolean
  rez?: boolean
  install?: boolean
  thule?: boolean
  lethal?: boolean
}

export function* plans(): Generator<Plan> {
  for (const i of [0, 1]) {
    yield { name: 'plain', corp: [i] }
    yield { name: 'runner', corp: [i], runner: i ? [1] : [0, 0], install: true }
    for (const j of [0, 1]) yield { name: 'lamp', corp: [i + 2 * j, i ? 2 : 1, j], runner: [i], install: !i, recover: true }
  }
  for (const rd of [0, 1, 2]) for (const i of [0, 1])
    yield { name: 'tiny', rd, corp: [i], draw: rd === 2 || rd === 1 && !i }
  for (const i of [0, 1]) {
    yield { name: 'message', corp: [i], runner: [i], rez: !i, install: !i, recover: !i }
    yield { name: 'office', corp: [i], runner: i ? [1] : [0, 1], install: true, recover: !i }
    yield { name: 'word', corp: [i], recover: !i }
  }
  // Thule has no Corp identity listener on score. Runner reactions still suspend the operation.
  yield { name: 'message', thule: true, rez: true, install: true }
  yield { name: 'office', thule: true, install: true, runner: [1] }
  yield { name: 'word', thule: true }
  yield { name: 'older', corp: [1], runner: [1, 0], rez: true }
  yield { name: 'victory' }
  for (const name of ['sameTurn', 'priorTurn'] as const) for (const lethal of [false, true]) yield { name, lethal }
}

function decks(plan: Plan): [Deck, Deck] {
  const target = deals[plan.name][1]
  const corp: Deck = {
    name: 'Scoring', format: 'open', side: 'corp',
    identity: target === azef ? 'weyland_consortium_built_to_last' : target === hub ? poetri
      : plan.thule ? 'thule_subsea_safety_below' : precision,
    cards: {
      send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
      b_1001: 3, csr_campaign: 3, flyswatter: 3, hedge_fund: 3, lamplighter: 3, mahkota_langit_grid: 3,
      palisade: 3, regolith_mining_license: 3, tithe: 3, whitespace: 3, perfect_recall: 3, big_deal: 2,
    },
  }
  if (target === azef) {
    delete corp.cards[office]
    Object.assign(corp.cards, { azef_protocol: 3, perfect_recall: 2, napd_cordon: 1 })
  }
  const magician = ['runner', 'lamp', 'message', 'office', 'older'].includes(plan.name)
  const runner: Deck = {
    name: 'Payday', format: 'open', side: 'runner', identity: magician ? tao : 'lat_ethical_freelancer',
    cards: {
      aircheck: 3, azimat: 3, beta_build: 3, propeller: 3, pantograph: 3, nanuq: 3, coalescence: 3,
      conduit: 3, cordyceps: 3, creative_commission: 3, word_on_the_street: 3, sure_gamble: 3,
      mantle: 3, simulchip: 3, mayfly: 3,
    },
  }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid score-window registrations')
  return [corp, runner]
}

function policy(plan: Plan) {
  const [, target, plays, rig] = deals[plan.name]
  const corp = [...plays]
  // By turn 11 a 45-card deck has lost five opening cards and eleven mandatory
  // draws. Leave zero to two cards at the final advance, without editing R&D.
  if (plan.rd !== undefined)
    corp.push(...credits(plan.rd), ...Array(29 - plan.rd).fill('draw'), 'advance')
  let c = 0, r = 0, co = 0, ro = 0
  return ({ actions, phase, side, focus }: View) => {
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    if (actions.length === 1) return 0
    if (phase === 'mulligan') return find('keep')
    if (phase === 'choice') {
      const first = actions[0], id = focus?.id
      if (first.trigger === 'score') return side === 'corp' ? plan.corp?.[co++] ?? 0 : plan.runner?.[ro++] ?? 0
      if (first.pickPurpose === 'discard')
        return Math.max(0, actions.findIndex(a => ![big, send, office, azef].includes(a.id!)))
      if (first.pickPurpose === 'advance') return actions.findIndex(a => a.id === target)
      if (id === azef) return plan.lethal ? 1 : 0
      if (id === big || id === hub) return actions.findIndex(a => a.answer === (id === big || !!plan.draw))
      if (id === precision && plan.recover || id === pantograph && plan.install || id === send && plan.rez ||
          id === poetri || id === lamp || first.pickPurpose === 'replace' && side === 'runner') return 0
      const remote = actions.findIndex(a => a.server === 'new')
      if (remote >= 0) return remote
      return actions.findIndex(a => a.mode === 'decline' || a.answer === false)
    }
    const score = find('score')
    if (score >= 0) return score
    if (side === 'corp' && plan.name === 'lamp') {
      const rez = actions.findIndex(a => a.kind === 'rez' && (a.id === recall || a.id === lamp))
      if (rez >= 0) return rez
    }
    if (phase === 'action') {
      const next = side === 'corp' ? corp[c++] : rig[r++]
      if (!next || next === 'mayfly' && !plan.lethal) return find('credit')
      if (['advance', 'draw', 'credit'].includes(next)) return find(next)
      if (next === 'remote1') return find('run', undefined, next)
      const server = side === 'runner' || next === big || next === hedge ? undefined : next === 'whitespace' ? 'rd'
        : next === 'palisade' ? 'hq' : next === lamp || next === recall ? 'remote1' : 'new'
      return find('play', next, server)
    }
    return find('jack-out') >= 0 ? find('jack-out') : find('continue')
  }
}

export function probe(plan: Plan) {
  const [index, target] = deals[plan.name], pair = decks(plan), choose = policy(plan)
  const spec = { seed: 'e81score', index, mode: 'policy' as const, limit: 480 }
  const picks: number[] = []
  for (const row of trace(pair, spec, v => {
    const i = choose(v)
    picks.push(i)
    return i
  })) {
    const terminal = row.type === 'end' && row.winner && row.state.corp.scored.includes(target)
    const priority = row.type === 'step' && row.view.corp.scored.includes(target) && row.phase !== 'choice'
    if (!terminal && !priority) continue
    let i = 0
    return Array.from(trace(pair, { ...spec, limit: picks.length, tensors: true,
      liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('Score window did not resolve')
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { case: { type: 'string' }, verify: { type: 'string' } } })
  const cases = [...plans()]
  if (values.case !== undefined && !cases[Number(values.case)]) throw Error('Unknown score-order case')
  for (const [index, plan] of cases.entries()) {
    if (values.case !== undefined && index !== Number(values.case)) continue
    const rows = probe(plan)
    const input = rows.map(row => JSON.stringify(row) + '\n').join('')
    if (!values.verify) { process.stdout.write(input); continue }
    const result = spawnSync(values.verify, ['verify', '-'], { input, encoding: 'utf8', windowsHide: true })
    if (result.error) throw result.error
    if (!result.stdout) throw Error('Verifier failed: ' + result.stderr)
    const r = JSON.parse(result.stdout), steps = rows.length - 2, end = rows.at(-1)!
    const terminal = end.type === 'end' && !end.truncated
    const matched = result.status === (terminal ? 0 : 1) && r.passed === terminal && r.games === 1 &&
      r.truncated === Number(!terminal) && r.complete === Number(terminal) &&
      r.prefixSteps === steps && r.checkedTensors === steps && r.differentTensors === 0 &&
      r.mismatched === 0 && r.unsupported === 0
    console.log(JSON.stringify({ index, ...plan, steps, terminal, matched, prefix: r.prefixSteps,
      first: r.firstUnsupported ?? r.ruleFailures[0] ?? r.tensorFailures[0] }))
    if (!matched) process.exitCode = 1
  }
}
