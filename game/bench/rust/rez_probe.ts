/**
 * Legally shuffled Open matches through a Corp rez and the next ordinary
 * decision. These are differential prefixes, never whole-game coverage.
 *
 * node --experimental-strip-types bench/rust/rez_probe.ts --card plutus --card bloop --tensors
 * node --experimental-strip-types bench/rust/rez_probe.ts --verify path/to/trace7-sim
 *
 * --verify checks both the rules and compact policy inputs. JSONL without
 * --verify contains privileged referee data for offline testing only.
 */
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { parseArgs } from 'node:util'
import { cards, decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import type { View } from '../../types.ts'
import { trace } from './oracle.ts'

export const rezzable = Object.values(cards)
  .filter(c => c.side === 'corp' && ['asset', 'upgrade', 'ice'].includes(c.type))
  .map(c => c.id).sort()

// Provide actual targets for additional costs and optional on-rez effects.
// Reverb on Archives costs 3 with Bloop on HQ. Both can rez on turn one.
type Setup = { support?: string; runner?: string }
const fixtures: Record<string, Setup> = {
  bloop: { support: 'reverb' },
  trieste_model_bioroids: { support: 'bumi_1_0' },
  hakarl_1_0: { support: 'regolith_mining_license' },
  stavka: { support: 'regolith_mining_license' },
  bumi_1_0: { runner: 'botulus' },
  flyswatter: { runner: 'botulus' },
  hafrun: { runner: 'telework_contract' },
  klevetnik: { runner: 'telework_contract' },
}

function registration(id: string, setup: Setup): [Deck, Deck] {
  if (!rezzable.includes(id)) throw Error('Expected a rezzable Corp card ID: ' + id)
  // Trade an import for an in-faction operation to leave influence for
  // every target. Keep the original agenda suite and existing ICE.
  const { seamless_launch, ...base } = decks.built.cards
  base.secure_and_protect = seamless_launch
  const corp: Deck = { name: 'Rez probe', identity: decks.built.identity, side: 'corp', format: 'open', cards: base }
  const runner = { ...decks.docklands, format: 'open', cards: { ...decks.docklands.cards } }
  for (const key of [id, setup.support]) if (key) corp.cards[key] ??= 1
  if (setup.runner) runner.cards[setup.runner] ??= 1
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid probe registration for ' + id)
  return [corp, runner]
}

// Fixture selection only. No reorder, synthetic hands or extra chance calls.
function opening(pair: [Deck, Deck], id: string, setup: Setup) {
  for (let index = 0; index < 2048; index++) {
    const options = { seed: 'corp-rez/' + id, index, mode: 'economy' as const }
    for (const row of trace(pair, { ...options, limit: 1 })) {
      if (row.type !== 'step') continue
      const { corp, runner } = row.state
      if (corp.hand.includes(id) && (!setup.support || corp.hand.includes(setup.support)) &&
          (!setup.runner || runner.hand.includes(setup.runner))) return options
      break
    }
  }
  throw Error('Could not seed required opening cards for ' + id)
}

function policy(id: string, setup: Setup, [corp, runner]: [Deck, Deck]) {
  const stats = { install: -1, rez: -1, revealed: -1, settled: -1, next: -1, blocked: '' }
  const ice = cards[id].type === 'ice'
  const server = ice || ['flagship', 'the_red_room'].includes(id) ? 'hq' : 'new'
  const supportServer = id === 'bloop' ? 'archives' : id === 'trieste_model_bioroids' ? 'hq' : 'new'
  // Fixed Runner script based on registrations, own grip and the visible
  // board. Don't read the identity of any facedown installed card.
  const defenses = Object.keys(corp.cards).filter(k => cards[k].type === 'ice')
  const budget = Math.max(...defenses.map(k => cards[k].cost ?? 0))
  const rig = defenses.map(k => fixtures[k]?.runner).find(k => k && runner.cards[k])
  let step = -1, support = false, runnerInstalled = false
  function choose(v: View) {
    step++
    const find = (kind: string) => v.actions.findIndex(a => a.kind === kind)
    if (v.phase === 'mulligan') return find('keep')
    if (stats.rez >= 0) {
      if (stats.revealed < 0 && v.servers.some(s => (ice ? s.ice : s.root).some(f => f.rezzed && f.id === id)))
        stats.revealed = step
      if (v.phase !== 'choice') {
        if (stats.revealed < 0) stats.blocked = 'target never revealed after rez'
        if (stats.settled < 0) stats.settled = step
        if (v.actions.length > 1) stats.next = step
      }
    }
    if (v.side === 'corp' && stats.rez < 0) {
      if (v.phase === 'action' && v.corp.clicks && (stats.install < 0 || (setup.support && !support))) {
        const target = stats.install < 0
        const key = target ? id : setup.support
        const site = target ? server : supportServer
        const i = v.actions.findIndex(a => a.kind === 'play' && a.id === key && a.server === site)
        if (i < 0) stats.blocked = 'no legal install of ' + key + ' in ' + site
        else {
          if (target) stats.install = step
          else support = true
          return i
        }
      }
      // Trieste needs a live bioroid to mark. Stavka can trash a facedown
      // asset, whereas Hákarl must derez an active one.
      const wait = id === 'trieste_model_bioroids' && !v.servers.some(s => s.ice.some(f => f.rezzed))
      const rez = v.actions.findIndex(a => a.kind === 'rez' &&
        ((a.id === id && !wait) || (setup.support && a.id === setup.support && id !== 'stavka')))
      if (rez >= 0) {
        if (v.actions[rez].id === id) stats.rez = step
        return rez
      }
    }
    if (v.side === 'runner' && v.phase === 'action' && !v.run && v.runner.clicks) {
      if (rig && !runnerInstalled) {
        const i = v.actions.findIndex(a => a.kind === 'play' && a.id === rig)
        if (i < 0) stats.blocked = 'no legal Runner setup for ' + rig
        else {
          runnerInstalled = true
          return i
        }
      }
      const archives = v.servers.find(s => s.id === 'archives')?.ice[0]
      const hq = v.servers.find(s => s.id === 'hq')?.ice[0]
      if (hq && !hq.rezzed && (archives || v.corp.credits >= budget)) {
        const target = archives && !archives.rezzed ? 'archives' : 'hq'
        const run = v.actions.findIndex(a => a.kind === 'run' && a.server === target)
        if (run >= 0) return run
      }
    }
    if (v.phase === 'choice') {
      // Accept optional effects, including nonzero payments when offered.
      const accept = v.actions.findIndex(a => a.answer !== false && a.mode !== 'decline' && a.mode !== 0)
      if (accept >= 0) return accept
    }
    for (const kind of ['continue', 'pass', 'credit', 'end-turn']) {
      const i = find(kind)
      if (i >= 0) return i
    }
    return 0
  }
  return { stats, choose }
}

export function probe(id: string, tensors = false) {
  const setup = fixtures[id] ?? {}
  const pair = registration(id, setup)
  const options = opening(pair, id, setup)
  const { stats, choose } = policy(id, setup, pair)
  // Replay through the selected boundary so the final state and chance tape
  // come from the engine after applying the final legal action.
  let limit = 256
  for (const row of trace(pair, { ...options, limit }, choose)) {
    if (row.type === 'step' && (stats.blocked || stats.next >= 0)) {
      limit = row.step + 1
      break
    }
  }
  const replay = policy(id, setup, pair)
  const rows = Array.from(trace(pair, { ...options, limit, tensors }, replay.choose), row =>
    row.type === 'game' ? { ...row, mode: 'corp-rez', target: id } : row)
  if (JSON.stringify(stats) !== JSON.stringify(replay.stats)) throw Error('Unstable probe for ' + id)
  const last = rows.at(-1)!
  if (last.type !== 'end') throw Error('Missing final state for ' + id)
  if (stats.next < 0 && !stats.blocked) stats.blocked = last.truncated ? 'fixture step limit' : 'terminal before decision'
  return { id, rows, ...stats, steps: last.step, truncated: last.truncated }
}

type Probe = ReturnType<typeof probe>

function verify(executable: string, item: Probe) {
  const input = item.rows.map(r => JSON.stringify(r) + '\n').join('')
  const result = spawnSync(executable, ['verify', '-'], { input, windowsHide: true, encoding: 'utf8' })
  if (result.error) throw result.error
  if (!result.stdout) throw Error('Verifier error for ' + item.id + ': ' + result.stderr)
  const r = JSON.parse(result.stdout)
  const exactRules = !!(r.truncated || r.complete)
  const matched = exactRules && !r.differentTensors
  const expectedPass = matched && !item.truncated
  if (result.status !== (expectedPass ? 0 : 1) || r.passed !== expectedPass ||
      r.games !== 1 || r.steps !== item.steps || r.truncated + r.complete + r.unsupported + r.mismatched !== 1 ||
      ![r.prefixSteps, r.checkedTensors, r.differentTensors].every(n => Number.isInteger(n) && n >= 0) ||
      r.prefixSteps > r.checkedTensors || r.checkedTensors > r.steps || r.differentTensors > r.checkedTensors ||
      (exactRules && (!!r.truncated !== item.truncated || r.prefixSteps !== item.steps || r.checkedTensors !== item.steps)) ||
      r.cardActions[item.id]?.rez?.oracle !== 1)
    throw Error('Inconsistent verifier report for ' + item.id)
  const { id, install, rez, settled } = item
  const stage = (step: number, applying = false) => step < install ? 'setup' : step === install ? 'install' :
    step < rez ? 'before-rez' : step === rez ? 'rez' :
    step < settled || (step === settled && !applying) ? 'resolution' : 'after'
  const rule = r.firstUnsupported ?? r.ruleFailures[0]
  const tensor = r.tensorFailures[0]
  if (!!rule === exactRules || !!tensor !== !!r.differentTensors ||
      [rule, tensor].some(f => f && (!Number.isInteger(f.step) || f.step < 0 || f.step > item.steps)))
    throw Error('Inconsistent verifier diagnostics for ' + id)
  // A successful apply of the rez action alone does not establish that
  // payments, queued effects, state and the following menu all matched.
  const throughRez = r.prefixSteps >= settled && r.checkedTensors > settled && (!tensor || tensor.step > settled)
  return { matched, throughRez, prefix: r.prefixSteps, checked: r.checkedTensors, different: r.differentTensors,
    stop: rule && { id, step: rule.step, stage: stage(rule.step, !!r.unsupported), rez, settled, unsupported: !!r.unsupported,
      reason: rule.reason ?? Object.keys(r.first).join(', ') },
    tensor: tensor && { id, step: tensor.step, stage: stage(tensor.step), field: tensor.field },
  }
}

async function main() {
  const { values } = parseArgs({ options: {
    card: { type: 'string', multiple: true }, verify: { type: 'string' }, tensors: { type: 'boolean' },
  } })
  const targets = values.card ?? rezzable
  if (new Set(targets).size !== targets.length) throw Error('Duplicate target')
  const digest = (file: string) => createHash('sha256').update(readFileSync(file)).digest('hex')
  const verifier = values.verify && digest(values.verify)
  const blocked = [], matched = [], stops = [], tensorFailures = []
  let steps = 0, prefix = 0, checkedTensors = 0, differentTensors = 0, throughRez = 0
  for (const id of targets) {
    const item = probe(id, !!(values.verify || values.tensors))
    if (item.blocked) {
      blocked.push({ id, reason: item.blocked, install: item.install, rez: item.rez, revealed: item.revealed })
      continue
    }
    steps += item.steps
    if (values.verify) {
      const result = verify(values.verify, item)
      prefix += result.prefix
      checkedTensors += result.checked
      differentTensors += result.different
      if (result.throughRez) throughRez++
      if (result.matched) matched.push(id)
      if (result.stop) stops.push(result.stop)
      if (result.tensor) tensorFailures.push(result.tensor)
    } else {
      for (const row of item.rows)
        if (!process.stdout.write(JSON.stringify(row) + '\n')) await once(process.stdout, 'drain')
    }
  }
  const setup = { targets: targets.length, exercised: targets.length - blocked.length, blocked, steps }
  if (values.verify) {
    if (verifier !== digest(values.verify)) throw Error('Verifier changed during this sweep')
    const unsupported = stops.filter(s => s.unsupported).length
    console.log(JSON.stringify({ ...setup, verifier, prefix, throughRez, matchedPrefixes: matched.length, unsupported,
      mismatched: stops.length - unsupported, checkedTensors, differentTensors, matched, stops, tensorFailures }))
  } else console.error(JSON.stringify(setup))
  if (blocked.length || stops.length || tensorFailures.length) process.exitCode = 1
}

if (import.meta.main) await main()
