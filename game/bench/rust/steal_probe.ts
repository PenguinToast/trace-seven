/**
 * Open registrations, manual timing, an ordinary shuffle and a real breach.
 * Each prefix includes the first decision after the effect under test. These
 * are privileged referee fixtures, never training games or policy inputs.
 *
 * node --experimental-strip-types bench/rust/steal_probe.ts --card bellona
 * node --experimental-strip-types bench/rust/steal_probe.ts --card the_basalt_spire --variant tucana-first
 * node --experimental-strip-types bench/rust/steal_probe.ts --extras --verify .neural/progress-e35.exe
 * --extras adds refusals, an Archives steal and both orders of simultaneous triggers.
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
import { agendas } from './score_probe.ts'

export { agendas }
type Variant = 'steal' | 'decline' | 'archives' | 'agenda-first' | 'tucana-first' | 'install-first' | 'charge-first'
export const costs = ['bellona', 'melies_city_luxury_line', 'sds_drone_deployment']
const countdown = 'project_vacheron'
const stolenAbilities = ['oracle_thinktank', 'next_big_thing']
type Setup = { support?: string; rig?: string[]; installAfter?: string; swap?: string; tucana?: boolean; order?: string }
const plans: Record<string, Setup> = {
  // Keep a choice of programs for the printed cost.
  sds_drone_deployment: { rig: ['marjanah', 'mayfly'] },
  // Exercise an optional Runner install before resolving Corp damage.
  fujii_asset_retrieval: { rig: ['pantograph'], swap: 'pantograph', installAfter: 'telework_contract' },
  // Hermes returns an unrezzed card. Send a Message rezzes one instead.
  offworld_office: { support: 'palisade', rig: ['hermes'], swap: 'hermes' },
  send_a_message: { support: 'palisade' },
  // The operation gives the Corp an actual card to recover from Archives.
  the_basalt_spire: { support: 'hedge_fund' },
}

function extras(id: string): Variant[] {
  if (costs.includes(id)) return ['decline']
  if (id === countdown) return ['archives']
  if (id === 'the_basalt_spire' || id === 'send_a_message') return ['agenda-first', 'tucana-first']
  if (id === 'offworld_office') return ['install-first', 'charge-first']
  return []
}

function setup(id: string, variant: Variant): Setup {
  if (variant !== 'steal' && !extras(id).includes(variant)) throw Error('Unsupported steal variant for ' + id)
  if (variant === 'agenda-first' || variant === 'tucana-first')
    return { tucana: true, order: variant === 'agenda-first' ? id : 'tucana',
      support: id === 'send_a_message' ? 'palisade' : undefined }
  if (variant === 'install-first' || variant === 'charge-first')
    return { rig: ['daeg_first_net_cat', 'pantograph'], installAfter: 'propeller',
      order: variant === 'install-first' ? 'pantograph' : 'daeg_first_net_cat' }
  return plans[id] ?? {}
}

function registration(id: string, plan: Setup): [Deck, Deck] {
  if (!agendas.includes(id)) throw Error('Expected a Corp agenda ID: ' + id)
  const identities: Record<string, string> = {
    weyland_consortium: decks.built.identity, neutral_corp: decks.built.identity,
    haas_bioroid: id === 'melies_city_luxury_line' ? 'thule_subsea_safety_below' : 'haas_bioroid_precision_design',
    nbn: 'gamenet_where_dreams_are_real', jinteki: 'jinteki_restoring_humanity',
  }
  const corp: Deck = { name: 'Steal probe', identity: identities[cards[id].faction], side: 'corp', format: 'open',
    cards: {
      send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
      b_1001: 3, csr_campaign: 3, flyswatter: 3, hedge_fund: 3, lamplighter: 3, mahkota_langit_grid: 3,
      napd_cordon: 3, palisade: 3, petty_cash: 3, regolith_mining_license: 3, tithe: 3, whitespace: 3,
    } }
  if (!corp.cards[id]) {
    const quantity = id === 'sting' ? 2 : 1
    corp.cards[['', 'superconducting_hub', 'offworld_office', 'send_a_message'][cards[id].points!]] -= quantity
    corp.cards[id] = quantity
  }
  if (plan.tucana) {
    delete corp.cards.mahkota_langit_grid
    corp.cards.tucana = 3
  }
  const { unity, ...list } = decks.docklands.cards
  const runner: Deck = { ...decks.docklands, format: 'open', cards: { ...list, [plan.swap ?? 'fermenter']: unity } }
  if (plan.installAfter === 'propeller') {
    const { telework_contract, ...base } = list
    runner.cards = { ...base, marjanah: base.marjanah - 1, pantograph: 2, daeg_first_net_cat: 2, propeller: 2 }
  }
  const errors = [...validate(corp), ...validate(runner)]
  if (!canPair(corp, runner) || errors.length) throw Error('Invalid registrations for ' + id + ': ' + errors.join(', '))
  return [corp, runner]
}

// Fixture generation can select a seed by opening hands. It cannot change
// card order, cards, counters, priority or the engine's subsequent RNG.
function opening(pair: [Deck, Deck], id: string, plan: Setup) {
  const needs = [...(plan.rig ?? []), plan.installAfter]
  for (let index = 0; index < 4096; index++) {
    const options = { seed: 'steal/' + id, index, mode: 'economy' as const }
    for (const row of trace(pair, { ...options, limit: 1 })) {
      if (row.type !== 'step') continue
      const { corp, runner } = row.state
      if (corp.hand.includes(id) && (!plan.support || corp.hand.includes(plan.support)) &&
          (!plan.tucana || corp.hand.includes('tucana')) &&
          (id !== 'sting' || corp.hand.filter(c => c === id).length === 2) &&
          needs.every(k => !k || runner.hand.includes(k))) return options
      break
    }
  }
  throw Error('Opening search exhausted for ' + id)
}

// Each side chooses from its own legal menu. The Runner attacks the first
// public remote, without consulting the Corp's chosen card or hidden zones.
function policy(id: string, plan: Setup, variant: Variant) {
  const stats = { install: -1, run: -1, access: -1, stolen: -1, settled: -1,
    ability: -1, boundary: -1, reactions: [] as number[] }
  const rig = [...(plan.rig ?? [])]
  const archive = variant === 'archives'
  const delayed = id === countdown && !archive
  const activate = stolenAbilities.includes(id)
  let tick = -1, support = plan.support, scoredSting = false, upgrade = plan.tucana
  function choose(v: View) {
    const step = ++tick
    const { actions, side, phase } = v
    const find = (kind: string, card?: string, site?: string) =>
      actions.findIndex(a => a.kind === kind && (!card || a.id === card) && (!site || a.server === site))
    if (phase === 'mulligan') return find('keep')
    if (stats.access >= 0) {
      if (stats.stolen < 0 && v.runner.scored.some(p => p.id === id)) stats.stolen = step
      if (stats.settled < 0 && !v.run && phase !== 'choice') stats.settled = step
      if (phase === 'choice' && stats.settled < 0) stats.reactions.push(step)
      if (phase === 'action') {
        if (activate && side === 'corp' && stats.ability < 0 && find('ability', id) >= 0) {
          stats.ability = step
          return find('ability', id)
        }
        if (activate ? stats.ability >= 0 : side === 'runner' && (!delayed || v.runner.points > 0))
          stats.boundary = step
      }
    }
    if (side === 'corp') {
      if (plan.tucana && find('rez', 'tucana') >= 0) return find('rez', 'tucana')
      if (archive && phase === 'action' && v.corp.clicks && stats.access < 0 &&
          v.corp.hand.length <= v.corp.handSize) return find('draw')
      if (id === 'sting' && !scoredSting && find('score', id) >= 0) {
        scoredSting = true
        return find('score', id)
      }
      if (!archive && phase === 'action' && v.corp.clicks && stats.access < 0) {
        if (support) {
          const i = find('play', support, cards[support].type === 'ice' ? 'hq' : undefined)
          if (i >= 0) {
            support = undefined
            return i
          }
        } else if (id === 'sting' && !scoredSting) {
          if (find('advance', id) >= 0) return find('advance', id)
          if (find('play', id, 'new') >= 0) return find('play', id, 'new')
        } else if (stats.install < 0 && find('play', id, 'new') >= 0) {
          stats.install = step
          return find('play', id, 'new')
        } else if (upgrade) {
          upgrade = false
          return find('play', 'tucana', 'remote1')
        }
      }
      if (actions[0].pickPurpose === 'discard') {
        const i = actions.findIndex(a => archive ? a.id === id : a.id !== id && a.id !== support)
        if (i >= 0) return i
      }
    }
    if (side === 'runner' && phase === 'action' && v.runner.clicks && stats.run < 0) {
      if (rig.length) return find('play', rig.shift())
      const site = archive ? 'archives' : v.servers.find(s => s.id.startsWith('remote'))?.id
      if (site && (id !== 'sting' || v.corp.scored.some(p => p.id === 'sting'))) {
        const i = find('run', undefined, site)
        if (i >= 0) {
          stats.run = step
          return i
        }
      }
    }
    if (phase === 'access') {
      const steal = actions.findIndex(a => a.access === 'steal')
      const leave = actions.findIndex(a => a.access === 'leave')
      if (v.focus?.id === id && steal >= 0) {
        stats.access = step
        return variant === 'decline' ? leave : steal
      }
      if (v.focus?.id === 'tucana') return actions.findIndex(a => a.access === 'trash')
      if (leave >= 0) return leave
    }
    if (phase === 'choice') {
      if (plan.tucana && actions[0].pickPurpose === 'access') return find('choice', 'tucana')
      if (plan.order && actions[0].trigger === 'steal') return actions.findIndex(a => a.id === plan.order)
      if (plan.tucana && find('select', 'tithe') >= 0) return find('select', 'tithe')
      if (plan.tucana && find('choice', undefined, 'rd') >= 0) return find('choice', undefined, 'rd')
      const wanted = actions.findIndex(a => a.kind === 'select' && a.id &&
        (a.id === plan.installAfter || a.id === plan.support || a.id === 'mayfly'))
      if (wanted >= 0) return wanted
      if (actions[0].pickPurpose === 'replace') {
        const keep = actions.findIndex(a => a.mode === 'decline')
        if (keep >= 0) return keep
      }
      const yes = actions.findIndex(a => a.answer === true || a.mode === 'pay' || a.kind === 'select')
      if (yes >= 0) return yes
    }
    for (const kind of ['continue', 'pass', 'credit', 'end-turn']) if (find(kind) >= 0) return find(kind)
    return 0
  }
  return { choose, stats }
}

export function probe(id: string, tensors = false, variant: Variant = 'steal') {
  const plan = setup(id, variant)
  const pair = registration(id, plan)
  const options = opening(pair, id, plan)
  const { choose, stats } = policy(id, plan, variant)
  const choices: number[] = []
  for (const row of trace(pair, { ...options, limit: 360, mode: 'policy' }, choose)) {
    if (row.type === 'step') choices.push(row.choice)
    if (stats.boundary >= 0) break
  }
  let i = 0
  const rows = Array.from(trace(pair, { ...options, mode: 'policy', limit: choices.length,
    tensors, liveIce: tensors, subroutines: tensors, captions: tensors }, () => choices[i++]), row =>
    row.type === 'game' ? { ...row, mode: 'steal', target: id, variant, ...stats } : row)
  const end = rows.at(-1)
  if (end?.type !== 'end' || end.step !== choices.length) throw Error('Incomplete replay for ' + id)
  const ordered = !plan.order || stats.reactions.some(k => {
    const row = rows[k + 1]
    if (row.type !== 'step') return false
    const choice = row.actions[row.choice]
    return choice.trigger === 'steal' && choice.id === plan.order
  })
  const blocked = stats.run < 0 ? 'run' : stats.access < 0 ? 'access' :
    (stats.stolen < 0) !== (variant === 'decline') ? 'transfer' : stats.settled < 0 ? 'resolution' :
      !ordered ? 'trigger order' : stats.boundary < 0 ? 'follow-up' : ''
  return { id, variant, banned: cardLegality(cards[id], 'standard') === 'banned', rows, steps: end.step, ...stats, blocked }
}

type Probe = ReturnType<typeof probe>
type Gap = { step: number; field?: string; reason?: string }

// Prefix matches are intentionally incomplete games. A verifier declaring a
// complete game or quietly missing observations is an error, never a pass.
function verify(executable: string, p: Probe) {
  const input = p.rows.map(r => JSON.stringify(r) + '\n').join('')
  const proc = spawnSync(executable, ['verify', '-'], { input, windowsHide: true, encoding: 'utf8' })
  if (proc.error) throw proc.error
  if (!proc.stdout) throw Error('Verifier failed: ' + proc.stderr)
  const r = JSON.parse(proc.stdout)
  const stop: Gap | undefined = r.firstUnsupported ?? r.ruleFailures[0]
  const tensor: Gap | undefined = r.tensorFailures[0]
  const installs = p.variant === 'archives' ? 0 : p.id === 'sting' ? 2 : 1
  if (proc.status !== 1 || r.passed !== false || r.games !== 1 || r.complete !== 0 || r.steps !== p.steps ||
      ![r.truncated, r.unsupported, r.mismatched].every(n => n === 1 || n === 0) ||
      r.truncated + r.unsupported + r.mismatched !== 1 || !!stop === !!r.truncated ||
      !!tensor !== !!r.differentTensors || (r.cardActions[p.id]?.play?.oracle ?? 0) !== installs ||
      ![r.prefixSteps, r.checkedTensors, r.differentTensors].every(n => Number.isInteger(n) && n >= 0) ||
      r.prefixSteps > r.checkedTensors || r.checkedTensors > p.steps || r.differentTensors > r.checkedTensors ||
      (r.truncated && r.prefixSteps !== p.steps) ||
      [stop, tensor].some(f => f && (!Number.isInteger(f.step) || f.step < 0 || f.step > p.steps)))
    throw Error('Inconsistent verifier report for ' + p.id + ' ' + p.variant)
  const { id, variant, run, access, stolen, settled, ability } = p
  function gap({ step }: Gap) {
    const stage = step < run ? 'setup' : step < access ? 'run' : step === access ? 'access' :
      step <= stolen ? 'transfer' : step <= settled ? 'resolution' :
        ability >= 0 && step >= ability ? 'ability' : 'follow-up'
    return { id, variant, step, stage, access, stolen, settled }
  }
  return {
    prefix: r.prefixSteps, checked: r.checkedTensors, different: r.differentTensors,
    throughSteal: stolen >= 0 && r.prefixSteps >= settled && r.checkedTensors > settled &&
      (!tensor || tensor.step > settled) && (!stop || stop.step > settled),
    matched: !!r.truncated && !tensor,
    stop: stop && { ...gap(stop), unsupported: !!r.unsupported, reason: stop.reason ?? Object.keys(r.first).join(', ') },
    tensor: tensor && { ...gap(tensor), field: tensor.field },
  }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: {
    card: { type: 'string', multiple: true }, variant: { type: 'string' },
    verify: { type: 'string' }, extras: { type: 'boolean' },
    tensors: { type: 'boolean' }, 'rules-only': { type: 'boolean' },
  } })
  if (values['rules-only'] && (values.tensors || values.verify)) throw Error('Verification requires tensors')
  const ids = values.card ?? agendas
  if (ids.length !== new Set(ids).size || ids.some(id => !agendas.includes(id)))
    throw Error('Expected distinct Corp agenda IDs')
  if (values.variant !== undefined && (values.extras || ids.length !== 1))
    throw Error('--variant requires exactly one --card and cannot be combined with --extras')
  const digest = (file: string) => createHash('sha256').update(readFileSync(file)).digest('hex')
  const verifier = values.verify && digest(values.verify)
  const blocked = [], matched = [], stops = [], tensorFailures = [], abilities = []
  const banned: string[] = [], runnerChoices: string[] = []
  let steps = 0, prefix = 0, checkedTensors = 0, differentTensors = 0, throughSteal = 0, exercised = 0, steals = 0
  for (const id of ids) {
    const variants: Variant[] = ['steal']
    if (values.extras) variants.push(...extras(id))
    if (values.variant !== undefined && values.variant !== 'steal') {
      const selected = extras(id).find(variant => variant === values.variant)
      if (!selected) throw Error('Unsupported steal variant for ' + id)
      variants[0] = selected
    }
    for (const variant of variants) {
      const p = probe(id, !values['rules-only'], variant)
      if (p.blocked) {
        blocked.push({ id, variant, reason: p.blocked, access: p.access, stolen: p.stolen })
        continue
      }
      exercised++
      if (p.stolen >= 0) steals++
      steps += p.steps
      if (p.ability >= 0) abilities.push(id)
      if (p.banned && !banned.includes(id)) banned.push(id)
      if (!runnerChoices.includes(id) && p.reactions.some(i => {
        const row = p.rows[i + 1]
        return row.type === 'step' && row.side === 'runner'
      })) runnerChoices.push(id)
      if (values.verify) {
        const result = verify(values.verify, p)
        prefix += result.prefix
        checkedTensors += result.checked
        differentTensors += result.different
        if (result.throughSteal) throughSteal++
        if (result.matched) matched.push({ id, variant })
        if (result.stop) stops.push(result.stop)
        if (result.tensor) tensorFailures.push(result.tensor)
      } else {
        for (const row of p.rows)
          if (!process.stdout.write(JSON.stringify(row) + '\n')) await once(process.stdout, 'drain')
      }
    }
  }
  const setup = { targets: ids.length, exercised, steals, blocked, steps, banned, abilities, runnerChoices }
  if (values.verify) {
    if (verifier !== digest(values.verify)) throw Error('Verifier changed during sweep')
    const unsupported = stops.filter(s => s.unsupported).length
    console.log(JSON.stringify({ ...setup, verifier, prefix, throughSteal, matchedPrefixes: matched.length,
      unsupported, mismatched: stops.length - unsupported, checkedTensors, differentTensors,
      matched, stops, tensorFailures }))
  } else console.error(JSON.stringify(setup))
  if (blocked.length || stops.length || tensorFailures.length) process.exitCode = 1
}
