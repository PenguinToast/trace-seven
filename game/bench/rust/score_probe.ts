/**
 * Legal Open prefixes through scoring a targeted agenda and at least the
 * following Runner action window. Exercise one scripted line per print.
 *
 * node --experimental-strip-types bench/rust/score_probe.ts --card azef_protocol
 * node --experimental-strip-types bench/rust/score_probe.ts --verify .neural/progress-e33.exe
 *
 * By default emit privileged oracle JSONL with compact-5 inputs. Use --rules-only
 * to omit tensors. --verify instead reports prefix coverage and every first gap.
 */
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { parseArgs } from 'node:util'
import { cards, cardLegality, decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import type { View } from '../../types.ts'
import { trace } from './oracle.ts'

export const agendas = Object.values(cards)
  .filter(c => c.side === 'corp' && c.type === 'agenda').map(c => c.id).sort()

type Pair = [Deck, Deck]
const identities: Record<string, string> = {
  weyland_consortium: decks.built.identity, neutral_corp: decks.built.identity,
  haas_bioroid: 'thule_subsea_safety_below', nbn: 'gamenet_where_dreams_are_real',
  jinteki: 'jinteki_restoring_humanity',
}

function registration(id: string): Pair {
  if (!agendas.includes(id)) throw Error('Expected a Corp agenda ID: ' + id)
  // Keep the same 46 cards and 20 points by exchanging agendas of equal
  // printed value. Two copies let the second Megaprix genuinely qualify.
  const corp: Deck = { name: 'Scoring probe', identity: identities[cards[id].faction], side: 'corp', format: 'open',
    cards: {
      send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
      b_1001: 3, csr_campaign: 3, flyswatter: 3, hedge_fund: 3, lamplighter: 3, mahkota_langit_grid: 3,
      napd_cordon: 3, palisade: 3, petty_cash: 3, regolith_mining_license: 3, tithe: 3, whitespace: 3,
    } }
  if (!corp.cards[id]) {
    const n = id === 'megaprix_qualifier' ? 2 : 1
    corp.cards[['', 'superconducting_hub', 'offworld_office', 'send_a_message'][cards[id].points!]] -= n
    corp.cards[id] = n
  }
  const { unity, ...list } = decks.docklands.cards
  const runner: Deck = { ...decks.docklands, format: 'open', cards: { ...list, fermenter: unity } }
  const errors = [...validate(corp), ...validate(runner)]
  if (!canPair(corp, runner) || errors.length) throw Error('Invalid registrations for ' + id + ': ' + errors.join(', '))
  return [corp, runner]
}

type Setup = {
  support?: string; runner?: string; keep?: string; discard?: string; rez?: boolean
  before?: string; run?: string; ability?: boolean; excess?: boolean
}

const asset = 'regolith_mining_license', job = 'telework_contract', hub = 'superconducting_hub'
const setups: Record<string, Setup> = {
  above_the_law: { runner: job },
  aggressive_trendsetting: { support: asset, run: 'remote1' },
  azef_protocol: { support: asset },
  cyberdex_sandbox: { runner: 'fermenter' },
  divested_trust: { support: hub, run: 'remote1' },
  elivagar_bifurcation: { support: asset, rez: true },
  embedded_reporting: { excess: true },
  false_lead: { ability: true },
  flower_sermon: { ability: true },
  hybrid_release: { discard: 'palisade' },
  kimberlite_field: { support: asset, rez: true, runner: job },
  kingmaking: { keep: hub },
  lightning_laboratory: { support: 'palisade', run: 'hq' },
  lotus_haze: { support: 'mahkota_langit_grid', rez: true, ability: true },
  next_big_thing: { ability: true },
  off_the_books: { excess: true },
  project_ingatan: { excess: true, discard: 'palisade' },
  project_yagi_uda: { excess: true, support: 'palisade', keep: 'tithe', run: 'hq', ability: true },
  proprionegation: { run: 'hq', ability: true },
  regenesis: { discard: hub },
  remastered_edition: { support: asset, ability: true },
  sacrifice_zone_expansion: { before: 'archives' },
  sds_drone_deployment: { runner: 'mayfly' },
  send_a_message: { support: 'palisade' },
  sericulture_expansion: { excess: true, support: asset },
  sisyphus_protocol: { support: 'tithe', rez: true, run: 'hq' },
  stegodon_mk_iv: { support: 'palisade', rez: true, before: 'hq', run: 'archives' },
  stoke_the_embers: { support: asset },
  the_basalt_spire: { ability: true },
  transport_monopoly: { run: 'hq', ability: true },
}

// The referee is used only for fixture selection. Never alter shuffles,
// starting resources or the chance tape. Decisions use the acting seat view.
function opening(pair: Pair, id: string, plan: Setup) {
  const needs = [id, plan.support, plan.keep, plan.discard]
  for (let index = 0; index < 4096; index++) {
    const options = { seed: 'score/' + id, index, mode: 'economy' as const }
    for (const row of trace(pair, { ...options, limit: 1 })) {
      if (row.type !== 'step') continue
      const { corp, runner } = row.state
      if (needs.every(k => !k || corp.hand.includes(k)) &&
          (id !== 'megaprix_qualifier' || corp.hand.filter(k => k === id).length === 2) &&
          (!plan.runner || runner.hand.includes(plan.runner))) return options
      break
    }
  }
}

function policy(id: string, plan: Setup) {
  const stats = { installs: [] as number[], scores: [] as number[], score: -1, scored: -1, settled: -1,
    ability: -1, run: -1, boundary: -1, focusChoices: 0 }
  const required = id === 'megaprix_qualifier' ? 2 : 1
  let step = -1, support = plan.support, rig = plan.runner, discard = plan.discard, before = plan.before
  let advances = 0, rezzed = false
  function choose(v: View) {
    step++
    const { actions, side, phase } = v
    const find = (kind: string, card?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!card || a.id === card) && (!server || a.server === server))
    if (phase === 'mulligan') return find('keep')
    if (stats.score >= 0) {
      if (stats.scored < 0 && v.corp.scored.filter(f => f.id === id).length === required) stats.scored = step
      if (stats.scored >= 0 && phase !== 'choice' && stats.settled < 0) stats.settled = step
      if (phase === 'choice' && v.focus?.id === id) stats.focusChoices++
      if (plan.ability && stats.ability < 0 && side === 'corp' &&
          (id !== 'false_lead' || v.active === 'runner') && find('ability', id) >= 0) {
        stats.ability = step
        return find('ability', id)
      }
    }
    if (side === 'corp') {
      if (plan.rez && !rezzed && find('rez', plan.support) >= 0) {
        rezzed = true
        return find('rez', plan.support)
      }
      if (stats.score < 0 && (!plan.excess || advances > cards[id].advancement!) && find('score', id) >= 0) {
        stats.scores.push(step)
        if (stats.scores.length === required) stats.score = step
        advances = 0
        return find('score', id)
      }
      if (phase === 'action' && v.corp.clicks && stats.score < 0 && !discard) {
        if (support) {
          const site = cards[support].type === 'ice' ? 'hq' : 'new'
          const i = find('play', support, site)
          if (i >= 0) {
            support = undefined
            return i
          }
        } else if (stats.installs.length === stats.scores.length) {
          stats.installs.push(step)
          return find('play', id, 'new')
        } else if (find('advance', id) >= 0) {
          advances++
          return find('advance', id)
        }
      }
      if (actions[0].pickPurpose === 'discard') {
        if (discard) {
          const i = actions.findIndex(a => a.id === discard)
          discard = undefined
          return i
        }
        const spare = actions.findIndex(a => a.id !== id && a.id !== plan.keep && a.id !== support)
        if (spare >= 0) return spare
      }
    }
    if (side === 'runner' && phase === 'action' && !v.run && v.runner.clicks) {
      if (rig) {
        const i = find('play', rig)
        rig = undefined
        return i
      }
      if (before) {
        const i = find('run', undefined, before)
        before = undefined
        return i
      }
      if (stats.score >= 0) {
        if (plan.run && stats.run < 0) {
          stats.run = step
          return find('run', undefined, plan.run)
        }
        if (!plan.ability || stats.ability >= 0) stats.boundary = step
      }
    }
    for (const access of ['steal', 'trash', 'leave']) {
      const i = actions.findIndex(a => a.access === access)
      if (i >= 0) return i
    }
    if (phase === 'choice') {
      // Prefer exercising an effect to declining it. Select an actual card
      // for optional searches, installs, payments and multi-card choices.
      if (id === 'kingmaking') {
        const best = actions.findIndex(a => a.mode === '3' || a.kind === 'select' && a.id === hub)
        if (best >= 0) return best
      }
      const useful = actions.findIndex(a => a.answer === true || a.id === 'palisade' && a.kind === 'select')
      if (useful >= 0) return useful
      if (find('select') >= 0) return find('select')
      const option = actions.findIndex(a => a.answer !== false && a.mode !== 'decline' && a.mode !== 0)
      if (option >= 0) return option
    }
    for (const k of ['continue', 'pass', 'credit', 'end-turn']) if (find(k) >= 0) return find(k)
    return 0
  }
  return { choose, stats }
}

export function probe(id: string, tensors = false) {
  const pair = registration(id), setup = setups[id] ?? {}
  const options = opening(pair, id, setup)
  if (!options) throw Error('Opening search exhausted for ' + id)
  const { choose, stats } = policy(id, setup)
  const choices: number[] = []
  for (const row of trace(pair, { ...options, limit: 240 }, choose)) {
    if (row.type === 'step') choices.push(row.choice)
    if (stats.boundary >= 0) break
  }
  let i = 0
  const rows = Array.from(trace(pair, { ...options, limit: choices.length, tensors, liveIce: tensors,
    subroutines: tensors, captions: tensors }, () => choices[i++]), row =>
    row.type === 'game' ? { ...row, mode: 'score', target: id, ...stats } : row)
  const last = rows.at(-1)!
  if (last.type !== 'end' || last.step !== choices.length) throw Error('Incomplete replay for ' + id)
  const blocked = stats.scored < 0 ? 'not scored' : stats.settled < 0 ? 'resolution' :
    stats.boundary < 0 ? 'follow-up' : ''
  return { id, banned: cardLegality(cards[id], 'standard') === 'banned', rows, steps: last.step, ...stats, blocked }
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
      !!tensor !== !!r.differentTensors || r.cardActions[item.id]?.play?.oracle !== item.installs.length ||
      ![r.prefixSteps, r.checkedTensors, r.differentTensors].every(n => Number.isInteger(n) && n >= 0) ||
      r.prefixSteps > r.checkedTensors || r.checkedTensors > item.steps || r.differentTensors > r.checkedTensors ||
      (r.truncated && r.prefixSteps !== item.steps) ||
      [stop, tensor].some(f => f && (!Number.isInteger(f.step) || f.step < 0 || f.step > item.steps)))
    throw Error('Inconsistent verifier report for ' + item.id)
  const { id, score, settled, ability } = item
  function gap(f: Gap) {
    const step = f.step
    const stage = step < score ? 'setup' : step === score ? 'score' :
      step <= settled ? 'resolution' : ability >= 0 && step >= ability ? 'ability' : 'follow-up'
    return { id, step, stage, score, settled, ability }
  }
  // Confirm the post-effect state and legal menu before crediting a score.
  return { prefix: r.prefixSteps, checked: r.checkedTensors, different: r.differentTensors,
    throughScore: r.prefixSteps >= settled && r.checkedTensors > settled && (!tensor || tensor.step > settled),
    matched: !!r.truncated && !tensor,
    stop: stop && { ...gap(stop), unsupported: !!r.unsupported, reason: stop.reason ?? Object.keys(r.first).join(', ') },
    tensor: tensor && { ...gap(tensor), field: tensor.field },
  }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: {
    card: { type: 'string', multiple: true }, verify: { type: 'string' },
    tensors: { type: 'boolean' }, 'rules-only': { type: 'boolean' },
  } })
  if (values['rules-only'] && (values.tensors || values.verify)) throw Error('Verification requires tensors')
  const ids = values.card ?? agendas
  if (ids.length !== new Set(ids).size) throw Error('Duplicate agenda target')
  const digest = (file: string) => createHash('sha256').update(readFileSync(file)).digest('hex')
  const verifier = values.verify && digest(values.verify)
  const blocked = [], matched = [], stops = [], tensorFailures = [], abilities = [], banned = []
  let steps = 0, prefix = 0, checkedTensors = 0, differentTensors = 0, throughScore = 0
  for (const id of ids) {
    const p = probe(id, !values['rules-only'])
    if (p.blocked) {
      blocked.push({ id, reason: p.blocked, score: p.score, settled: p.settled })
      continue
    }
    steps += p.steps
    if (p.ability >= 0) abilities.push(id)
    if (p.banned) banned.push(id)
    if (values.verify) {
      const result = verify(values.verify, p)
      prefix += result.prefix
      checkedTensors += result.checked
      differentTensors += result.different
      if (result.throughScore) throughScore++
      if (result.matched) matched.push(id)
      if (result.stop) stops.push(result.stop)
      if (result.tensor) tensorFailures.push(result.tensor)
    } else {
      for (const row of p.rows)
        if (!process.stdout.write(JSON.stringify(row) + '\n')) await once(process.stdout, 'drain')
    }
  }
  const setup = { targets: ids.length, exercised: ids.length - blocked.length, blocked, steps, banned, abilities }
  if (values.verify) {
    if (verifier !== digest(values.verify)) throw Error('Verifier changed during sweep')
    const unsupported = stops.filter(s => s.unsupported).length
    console.log(JSON.stringify({ ...setup, verifier, prefix, throughScore, matchedPrefixes: matched.length, unsupported,
      mismatched: stops.length - unsupported, checkedTensors, differentTensors, matched, stops, tensorFailures }))
  } else console.error(JSON.stringify(setup))
  if (blocked.length || stops.length || tensorFailures.length) process.exitCode = 1
}
