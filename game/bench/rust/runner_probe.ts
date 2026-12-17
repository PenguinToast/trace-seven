/**
 * Isolate Runner installs on validated Open registrations with manual timing.
 * From game/, emit JSONL for the verifier or profile first stops per design.
 *
 * node --experimental-strip-types bench/rust/runner_probe.ts --card time_bomb
 * node --experimental-strip-types bench/rust/runner_probe.ts --verify bench/rust/target/release/trace7-sim.exe
 *
 * These are intentionally truncated prefixes. A match is evidence only
 * through the first ordinary Runner decision after installing the card.
 */
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { parseArgs } from 'node:util'
import { cards, decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import type { Face, View } from '../../types.ts'
import { trace } from './oracle.ts'

export const installable = Object.values(cards)
  .filter(c => c.side === 'runner' && ['hardware', 'program', 'resource'].includes(c.type))
  .map(c => c.id).sort()

function registration(id: string): [Deck, Deck] {
  if (!installable.includes(id)) throw Error('Expected an installable Runner card ID: ' + id)
  const corp = { ...decks.built, format: 'open' }
  const base = decks.docklands
  const runner = { ...base, format: 'open', cards: { ...base.cards, [id]: base.cards[id] ?? 1 } }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid probe registration for ' + id)
  return [corp, runner]
}

// Seed selection is fixture setup. Neither policy reads the referee state.
function opening(pair: [Deck, Deck], id: string) {
  for (let index = 0; index < 512; index++) {
    const options = { seed: 'runner-install/' + id, index, mode: 'economy' as const }
    for (const row of trace(pair, { ...options, limit: 1 })) {
      if (row.type !== 'step') continue
      if (row.state.runner.hand.includes(id) && row.state.corp.hand.some(k => k && cards[k].type === 'ice'))
        return options
      break
    }
  }
  throw Error('Could not seed the target and ice for ' + id)
}

function policy(id: string) {
  let step = -1, guard = false
  const stats = { install: -1, next: -1, credits: 0, central: false, blocked: '' }
  const installed = (f: Face): boolean => f.id === id || !!f.hosted?.some(installed)
  function choose(v: View) {
    step++
    const find = (kind: string) => v.actions.findIndex(a => a.kind === kind)
    if (v.phase === 'mulligan') return find('keep')
    if (v.phase === 'action' && v.side === 'corp' && !guard) {
      const i = v.actions.findIndex(a => a.kind === 'play' && a.server === 'hq' && a.id && cards[a.id].type === 'ice')
      if (i < 0) throw Error('Missing ice for ' + id)
      guard = true
      return i
    }
    if (v.phase === 'action' && v.side === 'runner' && !v.run) {
      if (stats.install >= 0) {
        stats.next = step
        if (!v.rig.some(installed) && !v.servers.some(s => s.ice.some(installed) || s.root.some(installed)))
          stats.blocked = 'target absent after play'
      } else if (v.runner.clicks > 0) {
        const play = v.actions.findIndex(a => a.kind === 'play' && a.id === id)
        if (play >= 0) {
          stats.install = step
          return play
        }
        // Some prints exceed the opening credit pool, even by a full turn.
        if (v.runner.credits < (cards[id].cost ?? 0) && find('credit') >= 0) {
          stats.credits++
          return find('credit')
        }
        // An empty Archives gives a legal successful central run, satisfying
        // a prerequisite that cannot be met by raising credits alone.
        const run = v.actions.findIndex(a => a.kind === 'run' && a.server === 'archives')
        if (!stats.central && run >= 0) {
          stats.central = true
          return run
        }
        stats.blocked = v.runner.hand.some(f => f.id === id)
          ? 'not offered after setup' : 'target left grip'
      }
    }
    for (const kind of ['continue', 'pass', 'credit', 'end-turn']) {
      const i = find(kind)
      if (i >= 0) return i
    }
    const decline = v.actions.findIndex(a => a.mode === 'decline' || a.answer === false)
    return decline < 0 ? 0 : decline
  }
  return { stats, choose }
}

export function probe(id: string) {
  const pair = registration(id)
  const options = opening(pair, id)
  // Locate the boundary first, then let the oracle write a real final
  // state, including any chance calls made by the last selected action.
  const { stats, choose } = policy(id)
  let limit = 96
  for (const row of trace(pair, { ...options, limit }, choose)) {
    if (row.type === 'step' && (stats.next >= 0 || stats.blocked)) {
      limit = row.step + 1
      break
    }
  }
  const replay = policy(id)
  const rows = Array.from(trace(pair, { ...options, limit }, replay.choose), row =>
    row.type === 'game' ? { ...row, mode: 'runner-install', target: id } : row)
  if (JSON.stringify(stats) !== JSON.stringify(replay.stats)) throw Error('Unstable probe for ' + id)
  const last = rows.at(-1)!
  if (last.type !== 'end' || !last.truncated) throw Error('Unexpected terminal game for ' + id)
  return { id, rows, ...stats, steps: last.step }
}

type Probe = ReturnType<typeof probe>

function verify(executable: string, item: Probe) {
  const input = item.rows.map(r => JSON.stringify(r) + '\n').join('')
  const result = spawnSync(executable, ['verify', '-'], { input, windowsHide: true, encoding: 'utf8' })
  if (result.error) throw result.error
  if (result.status !== 1 || !result.stdout) throw Error('Verifier error for ' + item.id + ': ' + result.stderr)
  const r = JSON.parse(result.stdout)
  if (r.passed !== false || r.games !== 1 || r.steps !== item.steps ||
      r.truncated + r.unsupported + r.mismatched !== 1 || (r.truncated && r.prefixSteps !== item.steps))
    throw Error('Inconsistent verifier report for ' + item.id)
  const stage = (step: number) => step < item.install ? 'setup' : step === item.install ? 'install' : 'after'
  const first = r.firstUnsupported ?? Object.values<{ step: number }>(r.first)[0]
  if (!!first === !!r.truncated || (first && !Number.isInteger(first.step)))
    throw Error('Missing or inconsistent first stop for ' + item.id)
  return { prefix: r.prefixSteps, stop: first && {
    id: item.id, step: first.step, stage: stage(first.step), install: item.install,
    reason: first.reason ?? Object.keys(r.first).join(', '), unsupported: !!r.unsupported,
  } }
}

async function main() {
  const { values } = parseArgs({ options: {
    card: { type: 'string', multiple: true }, verify: { type: 'string' },
  } })
  const targets = values.card ?? installable
  if (new Set(targets).size !== targets.length) throw Error('Duplicate target')
  const digest = (file: string) => createHash('sha256').update(readFileSync(file)).digest('hex')
  const verifier = values.verify && digest(values.verify)
  const matched: string[] = [], blocked: object[] = [], stops = []
  const funded: string[] = [], central: string[] = []
  let steps = 0, prefix = 0
  for (const id of targets) {
    const item = probe(id)
    if (item.credits) funded.push(id)
    if (item.central) central.push(id)
    if (item.blocked || item.install < 0 || item.next < 0) {
      blocked.push({ id, reason: item.blocked || 'probe limit', install: item.install })
      continue
    }
    steps += item.steps
    if (values.verify) {
      const result = verify(values.verify, item)
      prefix += result.prefix
      if (result.stop) stops.push(result.stop)
      else matched.push(id)
    } else {
      for (const row of item.rows)
        if (!process.stdout.write(JSON.stringify(row) + '\n')) await once(process.stdout, 'drain')
    }
  }
  const setup = { targets: targets.length, exercised: targets.length - blocked.length, funded, central, blocked, steps }
  if (values.verify) {
    if (verifier !== digest(values.verify)) throw Error('Verifier changed during this sweep')
    const unsupported = stops.filter(s => s.unsupported).length
    console.log(JSON.stringify({ ...setup, verifier, prefix, matchedPrefixes: matched.length,
      unsupported, mismatched: stops.length - unsupported, matched, stops }))
  } else console.error(JSON.stringify(setup))
  if (blocked.length || stops.length) process.exitCode = 1
}

if (import.meta.main) await main()
