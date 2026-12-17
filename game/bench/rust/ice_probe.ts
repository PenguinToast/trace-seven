/**
 * Legal Open facechecks, one short scripted line per ICE design. The extra
 * suite covers return runs, breaking and copied subroutines.
 * node --experimental-strip-types bench/rust/ice_probe.ts --card konjin
 * node --experimental-strip-types bench/rust/ice_probe.ts --suite extra
 * node --experimental-strip-types bench/rust/ice_probe.ts --verify .neural/progress-e34.exe
 *
 * Default stdout is privileged oracle JSONL with compact-5 observations.
 * --rules-only omits tensors. --verify instead prints a differential report.
 */
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { parseArgs } from 'node:util'
import { cards, cardLegality, decks, validate, type Deck } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { canPair } from '../../lists.ts'
import type { View } from '../../types.ts'
import { trace } from './oracle.ts'

export const ice = Object.values(cards).filter(c => c.side === 'corp' && c.type === 'ice').map(c => c.id).sort()

type Pair = [Deck, Deck]
type Setup = {
  support?: string; keep?: string; discard?: string; advance?: number; server?: string
  rig?: string[]; prior?: boolean; rez?: boolean; credits?: number; draw?: boolean
  threat?: boolean; tagged?: boolean
}
type Scenario = { runs: number; breaker?: boolean; relocate?: boolean; setup?: Setup }

const asset = 'regolith_mining_license', program = 'mayfly', hardware = 't400_memory_diamond'
const armed = { rig: [program] }, two = { rig: [program, 'marjanah'] }
const setups: Record<string, Setup> = {
  ablative_barrier: { threat: true, keep: 'palisade' },
  afshar: { server: 'hq' },
  akhet: { advance: 3 },
  ansel_1_0: { ...armed, keep: 'palisade' },
  ansel_2_0: { ...armed, keep: 'palisade' },
  anvil: { ...armed, support: asset },
  attini: { threat: true, credits: 6 },
  ballista: armed,
  biawak: { rig: [program, 'telework_contract'] },
  bloop: { ...two, support: 'reverb', prior: true },
  boto: { threat: true },
  bran_1_0: { keep: 'palisade' },
  bumi_1_0: { rig: ['botulus', program] },
  capacitor: { tagged: true },
  cloud_eater: { ...two, draw: true },
  colossus: { rig: [program, 'telework_contract'], advance: 3 },
  doomscroll: { tagged: true },
  drafter: { discard: 'tithe', keep: 'palisade' },
  event_horizon: { ...armed, credits: 6 },
  f2p: armed,
  flyswatter: { rig: ['botulus'] },
  gold_farmer: { credits: 6 },
  grubber: { credits: 6 },
  hafrun: armed,
  hagen: armed,
  hakarl_1_0: { support: asset, rez: true },
  hammer: { rig: [program, hardware] },
  jaguarundi: { threat: true },
  klevetnik: { rig: ['telework_contract'] },
  konjin: { support: 'tithe', prior: true },
  lethe: { ...armed, discard: 'tithe' },
  lycian_multi_munition: armed,
  mestnichestvo: { advance: 1 },
  mycoweb: { discard: 'tithe' },
  palisade: { server: 'new' },
  pharos: { advance: 3 },
  phoneutria: { draw: true },
  scatter_field: { keep: 'palisade' },
  sorocaban_blade: { rig: [hardware, program] },
  starlit_knight: { threat: true, tagged: true },
  stavka: { ...two, support: asset },
  syailendra: { advance: 3, support: 'offworld_office' },
  trebuchet: armed,
  tree_line: { advance: 1 },
  tributary: { keep: 'palisade' },
  tyr: { rig: [program, hardware] },
  vasilisa: { support: 'offworld_office' },
  vicsek: { tagged: true },
  winchester: { rig: [program, hardware], server: 'hq' },
}

const scenarios: Record<string, Scenario> = {
  gold_farmer: { runs: 2, breaker: true, setup: armed },
  knowledge_seeker: { runs: 3 },
  lethe: { runs: 2, breaker: true },
  mycoweb: { runs: 1, setup: { support: 'whitespace', prior: true } },
  sandstone: { runs: 2 },
  starlit_knight: { runs: 2 },
  tatu_bola: { runs: 2, breaker: true, setup: { ...armed, keep: 'palisade' } },
  tributary: { runs: 2, relocate: true },
}
export const extra = Object.keys(scenarios).sort()

function registration(id: string): Pair {
  if (!ice.includes(id)) throw Error('Expected an ICE card ID: ' + id)
  const corp: Deck = { name: 'Facecheck', identity: decks.built.identity, side: 'corp', format: 'open',
    cards: {
      send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
      b_1001: 3, csr_campaign: 3, flyswatter: 3, hedge_fund: 3, lamplighter: 3, mahkota_langit_grid: 3,
      napd_cordon: 3, palisade: 3, petty_cash: 3, regolith_mining_license: 3, tithe: 3, whitespace: 3,
    } }
  if (!corp.cards[id]) {
    delete corp.cards.b_1001
    corp.cards[id] = 3
  }
  if (id === 'bloop') {
    delete corp.cards.csr_campaign
    corp.cards.reverb = 3
  }
  const { unity, tread_lightly, ...list } = decks.docklands.cards
  const runner: Deck = { ...decks.docklands, format: 'open',
    cards: { ...list, mayfly: 3, botulus: unity, t400_memory_diamond: 3, transfer_of_wealth: tread_lightly } }
  const errors = [...validate(corp), ...validate(runner)]
  if (!canPair(corp, runner) || errors.length) throw Error('Invalid registrations for ' + id + ': ' + errors.join(', '))
  return [corp, runner]
}

const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
const office = 'offworld_office', transfer = 'transfer_of_wealth'

// Select a shuffled opening, never edit the state, either deck order, or RNG.
function opening([corp, runner]: Pair, id: string, plan: Setup, suite: string) {
  const needs = [id, plan.support, plan.keep, plan.discard]
  const seed = suite + '/' + id
  for (let index = 0; index < 4096; index++) {
    const g = new Match(seed + '/' + index, corp, runner, undefined, undefined, false, 'open', timing, 'headless')
    if (needs.every(k => !k || g.corp.hand.some(c => c.id === k)) &&
        (!plan.threat || g.corp.hand.filter(c => c.id === office).length >= 2) &&
        (!plan.tagged || g.runner.hand.some(c => c.id === transfer)) &&
        (!plan.rig || plan.rig.every(k => g.runner.hand.some(c => c.id === k))))
      return { seed, index, mode: 'economy' as const }
  }
  throw Error('Opening search exhausted for ' + id)
}

function policy(id: string, plan: Setup, scenario?: Scenario) {
  const stats = { install: -1, attack: -1, approach: -1, rez: -1, settled: -1, advances: 0, prior: -1,
    rig: [] as number[], scores: [] as number[], tag: -1, firstTurn: -1,
    again: [] as number[], fullBreak: -1, boundary: -1 }
  const server = plan.server ?? 'archives'
  let support = plan.support, discard = plan.discard, prior = plan.prior, draw = plan.draw
  const rig = [...(plan.rig ?? [])]
  let agenda = false
  function choose(v: View, step: number) {
    const { actions: a, side, phase } = v
    const find = (kind: string, card?: string, site?: string) =>
      a.findIndex(x => x.kind === kind && (!card || x.id === card) && (!site || x.server === site))
    if (phase === 'mulligan') return find('keep')
    if (stats.attack >= 0) {
      if (v.run?.phase === 'approach-ice' && stats.approach < 0) stats.approach = step
      if (!v.run && phase === 'action') {
        if (stats.settled < 0) stats.settled = step
        if (!scenario || stats.again.length + 1 >= scenario.runs) stats.boundary = step
        else if (side === 'runner' && v.runner.clicks && (!scenario.relocate || v.turn > stats.firstTurn)) {
          if (scenario.breaker && !v.rig.some(c => c.id === program)) {
            if (find('play', program) >= 0) return find('play', program)
          } else if (!scenario.breaker || v.runner.credits >= (id === 'lethe' ? 8 : 6)) {
            stats.again.push(step)
            return find('run', undefined, scenario.relocate ? 'rd' : server)
          }
        }
      }
      if (scenario?.breaker && stats.again.length && phase === 'encounter-ice' && side === 'runner') {
        const i = a.findIndex(x => x.id === program && x.dynamic === 'auto-pump-and-break')
        if (i >= 0) {
          stats.fullBreak = step
          return i
        }
      }
    }
    if (side === 'corp') {
      if (agenda && find('score', office) >= 0) {
        stats.scores.push(step)
        agenda = false
        return find('score', office)
      }
      if (stats.approach >= 0 && stats.rez < 0 && find('rez', id) >= 0) {
        stats.rez = step
        return find('rez', id)
      }
      if (plan.support && (plan.rez || plan.prior) && stats.attack < 0 && find('rez', plan.support) >= 0)
        return find('rez', plan.support)
      if (phase === 'action' && stats.attack < 0 && v.corp.clicks && !discard) {
        if (plan.threat && stats.scores.length < 2) {
          if (!agenda) {
            agenda = true
            return find('play', office, 'new')
          }
          return find('advance', office) >= 0 ? find('advance', office) : find('credit')
        }
        if (support) {
          const i = find('play', support, plan.prior ? 'hq' : 'new')
          support = undefined
          return i
        }
        if (stats.install < 0) {
          stats.install = step
          return find('play', id, server)
        }
        if (stats.advances < (plan.advance ?? 0) && find('advance', id) >= 0) {
          stats.advances++
          return find('advance', id)
        }
      }
      if (a[0].pickPurpose === 'discard') {
        if (discard) {
          const i = a.findIndex(x => x.id === discard)
          discard = undefined
          return i
        }
        const i = a.findIndex(x => x.id !== id && x.id !== support && x.id !== plan.keep &&
          (!plan.threat || x.id !== office))
        if (i >= 0) return i
      }
    }
    if (side === 'runner' && phase === 'action' && v.runner.clicks && !v.run && stats.attack < 0) {
      if (rig.length && find('play', rig[0]) >= 0) {
        stats.rig.push(step)
        return find('play', rig.shift())
      }
      if (draw) {
        draw = false
        return find('draw')
      }
      if (stats.install >= 0 && stats.advances === (plan.advance ?? 0) && !rig.length) {
        if (plan.tagged && stats.tag < 0) {
          stats.tag = step
          return find('play', transfer)
        }
        if (prior) {
          stats.prior = step
          prior = false
          return find('run', undefined, 'hq')
        }
        if (v.corp.credits >= (cards[id].cost ?? 0) && v.runner.credits >= (plan.credits ?? 0) &&
            (id !== 'vertigo' || v.runner.clicks === 1)) {
          stats.attack = step
          stats.firstTurn = v.turn
          return find('run', undefined, server === 'new' ? 'remote1' : server)
        }
      }
    }
    for (const access of ['steal', 'leave', 'trash']) {
      const i = a.findIndex(x => x.access === access)
      if (i >= 0) return i
    }
    if (phase === 'choice') {
      // Prefer resolving optional effects, paying taxes and continuing
      // the encounter to jacking out. Only break on scripted return runs.
      if (v.traceBid || v.psiBid) return v.psiBid && side === 'corp' ? 1 : 0
      if (id === 'lycian_multi_munition' && a.length === 7) return 6 // all three subtypes
      // Mycoweb copies Tithe's credit gain normally. The extra scenario
      // copies its damage and then Whitespace's credit loss.
      if (id === 'mycoweb' && a[0].pickPurpose === 'fireSub') return scenario ? 0 : 1
      if (a.some(x => x.pickPurpose === 'replace')) {
        const keepIce = a.findIndex(x => x.mode === 'decline')
        if (keepIce >= 0) return keepIce
      }
      const trash = a.findIndex(x => x.mode === 'trash')
      if (trash >= 0) return trash
      const useful = a.findIndex(x =>
        x.pickPurpose === 'jackOut' ? x.answer === false :
        x.answer === true || x.mode === 'take-tag' || x.mode === 'pay' ||
        x.kind === 'select' && (x.id === plan.keep || x.id === plan.support || x.id === plan.discard))
      if (useful >= 0) return useful
      if (find('select') >= 0) return find('select')
      const option = a.findIndex(x => x.answer !== false && x.mode !== 'decline' && x.mode !== 0)
      if (option >= 0) return option
    }
    for (const kind of ['continue', 'pass', 'credit', 'end-turn']) if (find(kind) >= 0) return find(kind)
    return 0
  }
  return { stats, choose }
}

type Suite = 'facecheck' | 'extra'

export function probe(id: string, tensors = false, suite: Suite = 'facecheck') {
  const pair = registration(id), scenario = suite === 'extra' ? scenarios[id] : undefined
  if (suite === 'extra' && !scenario) throw Error('No extra scenario for ' + id)
  const plan = { ...setups[id], ...scenario?.setup }
  const options = opening(pair, id, plan, suite)
  const { stats, choose } = policy(id, plan, scenario)
  const choices: { index: number; key: string }[] = []
  const observed = { encounter: -1, finish: -1, fired: [] as number[], nested: [] as string[], broken: -1,
    encounters: [] as number[], finishes: [] as number[] }
  // Monitor actual engine occurrences. A single closing pass can resolve
  // multiple subroutines and leave no encounter on the next projection.
  class Observer extends Match {
    override triggers(w: Parameters<Match['triggers']>[0]) {
      if (stats.attack >= 0 && w.target) {
        const step = choices.length - 1
        if (this.run?.ice?.id === id && w.batch?.some(x => x.event === 'fullBreak')) observed.broken = step
        if (w.target.id === id) {
          if (w.event === 'encounter') observed.encounters.push(step)
          if (w.event === 'fire') observed.fired.push(step)
          if (w.event === 'encounterEnd') observed.finishes.push(step)
        } else if (w.event === 'encounter') observed.nested.push(w.target.id)
      }
      return super.triggers(w)
    }
  }
  const g = new Observer(options.seed + '/' + options.index, ...pair, undefined, undefined, false, 'open', timing, 'headless')
  while (!g.winner && choices.length < 240 && stats.boundary < 0) {
    const side = g.actingSeat, v = g.project(side)
    const index = choose(v, choices.length)
    if (!v.actions[index]) throw Error('No legal selection for ' + id + ' at ' + choices.length + ' (' + v.phase + ')')
    const { key } = v.actions[index]
    choices.push({ index, key })
    g.apply(side, key)
  }
  observed.encounter = observed.encounters[0] ?? -1
  observed.finish = observed.finishes[0] ?? -1
  let i = 0
  const replay = (v: View) => {
    const { index, key } = choices[i++]
    if (v.actions[index]?.key !== key) throw Error('Action drift in ' + id + ' at ' + (i - 1))
    return index
  }
  const rows = Array.from(trace(pair, { ...options, limit: choices.length, tensors, liveIce: tensors,
    subroutines: tensors, captions: tensors }, replay), row =>
    row.type === 'game' ? { ...row, mode: 'ice', target: id, suite, ...stats, ...observed } : row)
  const last = rows.at(-1)!
  if (last.type !== 'end' || last.step !== choices.length || last.winner !== (g.winner ?? null))
    throw Error('Incomplete replay for ' + id)
  const blocked = stats.install < 0 ? 'install' : stats.attack < 0 ? 'attack' :
    stats.approach < 0 ? 'approach' : stats.rez < 0 ? 'rez' : observed.encounter < 0 ? 'encounter' :
    observed.finish < 0 ? 'encounter end' :
    !observed.fired.some(step => step <= observed.finish) && id !== 'konjin' ? 'fire' :
    scenario && observed.finishes.length !== scenario.runs ? 'encounter count' :
    scenario?.breaker && (stats.fullBreak < 0 || observed.broken < stats.fullBreak) ? 'break' :
    stats.boundary < 0 ? 'follow-up' : ''
  return { id, suite, banned: cardLegality(cards[id], 'standard') === 'banned', rows, steps: last.step,
    ...stats, ...observed, blocked }
}

type Probe = ReturnType<typeof probe>
type Gap = { step: number; field?: string; reason?: string }

function verify(executable: string, item: Probe) {
  const input = item.rows.map(r => JSON.stringify(r) + '\n').join('')
  const proc = spawnSync(executable, ['verify', '-'], { input, windowsHide: true, encoding: 'utf8' })
  if (proc.error) throw proc.error
  if (!proc.stdout) throw Error('Verifier failed: ' + proc.stderr)
  const r = JSON.parse(proc.stdout)
  const stop: Gap | undefined = r.firstUnsupported ?? r.ruleFailures[0]
  const tensor: Gap | undefined = r.tensorFailures[0]
  // These are deliberately truncated games. A matching verifier still exits 1.
  if (proc.status !== 1 || r.passed !== false || r.games !== 1 || r.steps !== item.steps ||
      r.truncated + r.unsupported + r.mismatched !== 1 || !!stop === !!r.truncated ||
      !!tensor !== !!r.differentTensors || r.cardActions[item.id]?.play?.oracle !== 1 ||
      ![r.prefixSteps, r.checkedTensors, r.differentTensors].every(n => Number.isInteger(n) && n >= 0) ||
      r.prefixSteps > r.checkedTensors || r.checkedTensors > item.steps || r.differentTensors > r.checkedTensors ||
      (r.truncated && r.prefixSteps !== item.steps) ||
      [stop, tensor].some(f => f && (!Number.isInteger(f.step) || f.step < 0 || f.step > item.steps)))
    throw Error('Inconsistent verifier report for ' + item.id)
  const { id, attack, rez, encounter, finish, settled, boundary } = item
  function gap(f: Gap) {
    const step = f.step
    const stage = step < attack ? 'setup' : step < rez ? 'approach' :
      step === rez ? 'rez' : step < encounter ? 'on-rez' :
      step <= finish ? 'encounter' : step < settled ? 'run' : step < boundary ? 'repeat' : 'follow-up'
    return { id, step, stage, attack, rez, encounter, finish, settled, boundary }
  }
  // Confirm the post-effect state and legal menu before crediting the full facecheck.
  return { prefix: r.prefixSteps, checked: r.checkedTensors, different: r.differentTensors,
    throughRun: r.prefixSteps >= boundary && r.checkedTensors > boundary && (!tensor || tensor.step > boundary),
    matched: !!r.truncated && !tensor,
    stop: stop && { ...gap(stop), unsupported: !!r.unsupported, reason: stop.reason ?? Object.keys(r.first).join(', ') },
    tensor: tensor && { ...gap(tensor), field: tensor.field },
  }
}

async function sweep(ids: string[], suite: Suite, tensors: boolean, executable?: string) {
  const blocked = [], matched = [], stops = [], tensorFailures = [], nested = [], banned = []
  let steps = 0, prefix = 0, checkedTensors = 0, differentTensors = 0, throughRun = 0
  let firing = 0, fired = 0, encounters = 0, fullBreaks = 0
  for (const id of ids) {
    const p = probe(id, tensors, suite)
    if (p.blocked) {
      blocked.push({ id, reason: p.blocked, attack: p.attack, rez: p.rez, encounter: p.encounter, finish: p.finish })
      continue
    }
    steps += p.steps
    if (p.nested.length) nested.push({ id, encounters: p.nested })
    if (p.fired.length) firing++
    fired += p.fired.length
    encounters += p.encounters.length
    if (p.broken >= 0) fullBreaks++
    if (p.banned) banned.push(id)
    if (executable) {
      const result = verify(executable, p)
      prefix += result.prefix
      checkedTensors += result.checked
      differentTensors += result.different
      if (result.throughRun) throughRun++
      if (result.matched) matched.push(id)
      if (result.stop) stops.push(result.stop)
      if (result.tensor) tensorFailures.push(result.tensor)
    } else {
      for (const row of p.rows)
        if (!process.stdout.write(JSON.stringify(row) + '\n')) await once(process.stdout, 'drain')
    }
  }
  if (blocked.length || stops.length || tensorFailures.length) process.exitCode = 1
  const setup = { targets: ids.length, exercised: ids.length - blocked.length, blocked, steps, banned,
    encounters, firing, fired, fullBreaks, nested }
  if (!executable) return setup
  const unsupported = stops.filter(s => s.unsupported).length
  return { ...setup, prefix, throughRun, matchedPrefixes: matched.length, unsupported,
    mismatched: stops.length - unsupported, checkedTensors, differentTensors, matched, stops, tensorFailures }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: {
    card: { type: 'string', multiple: true }, verify: { type: 'string' }, suite: { type: 'string', default: 'all' },
    tensors: { type: 'boolean' }, 'rules-only': { type: 'boolean' },
  } })
  if (values['rules-only'] && (values.tensors || values.verify)) throw Error('Verification requires tensors')
  const { suite, verify: executable } = values
  if (!['all', 'facecheck', 'extra'].includes(suite)) throw Error('Expected --suite all, facecheck or extra')
  const ids = values.card ?? (suite === 'extra' ? extra : ice)
  if (ids.length !== new Set(ids).size) throw Error('Duplicate ICE target')
  const digest = (file: string) => createHash('sha256').update(readFileSync(file)).digest('hex')
  const verifier = executable && digest(executable)
  const tensors = !values['rules-only']
  const facecheck = suite !== 'extra' ? await sweep(ids, 'facecheck', tensors, executable) : undefined
  const more = suite === 'all' ? ids.filter(id => extra.includes(id)) : ids
  const additional = suite !== 'facecheck' && more.length ? await sweep(more, 'extra', tensors, executable) : undefined
  if (executable && verifier !== digest(executable)) throw Error('Verifier changed during sweep')
  const output = JSON.stringify({ verifier, facecheck, extra: additional })
  if (executable) console.log(output)
  else console.error(output)
}
