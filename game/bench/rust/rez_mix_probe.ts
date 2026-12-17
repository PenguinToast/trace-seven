/**
 * Simultaneous rez listeners through the Corp's next approach priority.
 * Privileged compact-7 JSONL by default, with one legal prefix per branch.
 *
 * node --experimental-strip-types bench/rust/rez_mix_probe.ts --case wave
 * node --experimental-strip-types bench/rust/rez_mix_probe.ts --verify .neural/progress-e51.exe
 */
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { parseArgs } from 'node:util'
import { decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import type { View } from '../../types.ts'
import { trace } from './oracle.ts'

const proto = 'working_prototype', sand = 'cybersand_harvester', echo = 'echo'
const wave = 'wave', klev = 'klevetnik', barrier = 'ablative_barrier'
const resource = 'telework_contract', message = 'send_a_message', target = 'palisade'

function registration(withEcho: boolean): [Deck, Deck] {
  const corp: Deck = { name: 'Rez mix', identity: 'haas_bioroid_precision_design', side: 'corp', format: 'open', cards: {
    send_a_message: 3, lightning_laboratory: 3, orbital_superiority: 1, superconducting_hub: 3,
    working_prototype: 3, ablative_barrier: 3, wave: 3, klevetnik: 3, hedge_fund: 3,
    palisade: 3, petty_cash: 3, regolith_mining_license: 3, tithe: 3, whitespace: 3,
    cybersand_harvester: 3, [withEcho ? echo : 'b_1001']: 3,
  } }
  const runner: Deck = { ...decks.docklands, format: 'open' }
  assert.ok(canPair(corp, runner) && !validate(corp).length && !validate(runner).length)
  return [corp, runner]
}

const deals = {
  wave: { index: 40, order: 28, ice: wave, support: proto },
  klevetnik: { index: 7, order: 31, ice: klev, support: proto },
  ablative: { index: 14, order: 40, ice: barrier, support: proto },
  harvester: { index: 0, order: 28, ice: wave, support: sand },
  'echo-wave': { index: 50, order: 38, ice: wave, support: echo },
  'echo-prototype': { index: 50, order: 28, ice: echo, support: proto },
}
type Deal = keyof typeof deals
type Branch = 'accept' | 'decline' | 'fail-search'
type Plan = { name: Deal; first: 0 | 1; branch: Branch }
export const scenarios: Plan[] = []
for (const name of Object.keys(deals) as Deal[]) for (const first of [0, 1] as const) {
  scenarios.push({ name, first, branch: 'accept' })
  if (deals[name].ice !== echo) scenarios.push({ name, first, branch: 'decline' })
  if (deals[name].ice === wave) scenarios.push({ name, first, branch: 'fail-search' })
}

export function probe({ name, first, branch }: Plan, tensors = true) {
  const { index, order, ice, support } = deals[name]
  const prompts = ice === echo ? 0 : branch === 'decline' || ice === klev ? 1 : 2
  const limit = order + prompts + 2
  const installs = ice === barrier ? [support, ice, message] : [support, ice]
  let step = -1, searched = false, runnerCredits = 0, initialHQ = 0
  function choose(v: View) {
    step++
    const { actions, phase, side } = v
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    const decline = () => actions.findIndex(a => a.mode === 'decline')
    if (step >= order) {
      assert.equal(side, 'corp')
      assert.equal(v.run?.server, 'hq')
      const subject = v.servers.find(s => s.id === 'hq')!.ice[0]
      assert.ok(subject.id === ice && subject.rezzed)
      const listener = v.servers.flatMap(s => [...s.ice, ...s.root]).find(f => f.id === support && f.rezzed)
      assert.ok(listener)
      const paid = step === limit - 1 || (step > order && first === 1)
      if (support === sand) assert.equal(listener.counters?.credit ?? 0, paid ? 2 : 0)
      else assert.equal(listener.counters?.power, paid ? 2 : 1)
      if (ice === barrier) assert.equal(v.runner.points, 3)
      if (step === order) {
        assert.equal(phase, 'choice')
        assert.equal(v.focus, undefined)
        assert.equal(v.window, undefined)
        assert.equal(v.reaction?.ordering, true)
        assert.deepEqual(actions.map(a => a.id), [ice, support])
        assert.ok(actions.every(a => a.kind === 'choice' && a.trigger === 'rez' && a.pickPurpose === 'order'))
        runnerCredits = v.runner.credits
        initialHQ = v.corp.hand.length
        return first
      }
      if (step === limit - 1) {
        assert.equal(v.window, 'approach-ice')
        assert.equal(v.reaction, undefined)
        assert.equal(v.focus, undefined)
        const taken = branch === 'accept'
        if (ice === echo) assert.equal(subject.counters?.power, 1)
        if (ice === klev) assert.equal(v.runner.credits, runnerCredits + (taken ? 2 : 0))
        if (ice === barrier) assert.equal(v.servers.find(s => s.id === 'rd')!.ice[0]?.id, taken ? target : undefined)
        if (ice === wave) {
          assert.equal(searched, branch !== 'decline')
          assert.equal(v.corp.hand.length, initialHQ + Number(taken))
        }
        return find('continue')
      }
      assert.equal(phase, 'choice')
      assert.equal(v.reaction?.source, ice)
      assert.deepEqual(v.reaction?.pending, first === 0 ? [support] : undefined)
      assert.equal(v.focus?.id, ice === barrier && step === order + 2 ? target : ice)
      if (ice === wave && step === order + 1) {
        assert.deepEqual(actions.map(a => a.answer), [true, false])
        return Number(branch === 'decline')
      }
      if (ice === wave) searched = true
      if (ice === barrier && step === order + 2) {
        assert.deepEqual(actions.map(a => a.server), ['rd', 'archives', 'remote1', 'new'])
        return find('choice', undefined, 'rd')
      }
      const select = find('select', ice === klev ? resource : target)
      assert.ok(select >= 0 && decline() >= 0)
      return branch === 'accept' ? select : decline()
    }
    // Stealing Send a Message supplies threat 3 without a manual score.
    // Decline its free rez so the barrier fires during the second run.
    if (phase === 'access') return actions.findIndex(a => a.access === 'steal')
    if (phase === 'choice' && v.focus?.id === message) return decline()
    if (side === 'corp') {
      if (find('rez', support) >= 0) return find('rez', support)
      if (find('rez', ice) >= 0) return find('rez', ice)
      if (phase === 'action' && v.corp.clicks && installs.length) {
        const id = installs.shift()!
        return find('play', id, id === ice ? 'hq' : id === echo ? 'rd' : 'new')
      }
    } else if (phase === 'action' && v.runner.clicks) {
      if (ice === klev && !v.rig.length) return find('play', resource)
      if (ice === barrier && !v.runner.points) return find('run', undefined, 'remote2')
      // Echo ends the first R&D run, then listens to Wave on HQ.
      if (support === echo && v.runner.clicks === 4) return find('run', undefined, 'rd')
      return find('run', undefined, 'hq')
    }
    for (const kind of ['keep', 'credit', 'continue', 'pass', 'end-turn']) if (find(kind) >= 0) return find(kind)
    throw Error('Unexpected ' + name + ' decision at step ' + step)
  }
  const pair = registration(ice === echo || support === echo)
  const rows = Array.from(trace(pair, { seed: 'mix-e51', index, limit, mode: 'policy', tensors,
    liveIce: tensors, subroutines: tensors, captions: tensors, runHistory: tensors, corpText: tensors }, choose))
  const end = rows.at(-1)!
  assert.ok(end.type === 'end' && end.truncated && end.step === limit)
  return { name, first, branch, order, steps: limit, rows }
}

function verify(file: string, { rows, ...plan }: ReturnType<typeof probe>) {
  const input = rows.map(row => JSON.stringify(row) + '\n').join('')
  const proc = spawnSync(file, ['verify', '-'], { input, encoding: 'utf8', windowsHide: true })
  if (proc.error) throw proc.error
  if (!proc.stdout) throw Error('Verifier failed: ' + proc.stderr)
  const r = JSON.parse(proc.stdout)
  // A complete matching prefix remains a truncated game in the verifier.
  if (proc.status !== 1 || r.passed !== false || r.games !== 1 || r.steps !== plan.steps ||
      r.truncated + r.unsupported + r.mismatched !== 1 || r.prefixSteps > r.checkedTensors ||
      (r.truncated && (r.prefixSteps !== plan.steps || r.checkedTensors !== plan.steps)) ||
      ![r.checkedTensors, r.differentTensors, r.prefixSteps].every(n => Number.isInteger(n) && n >= 0))
    throw Error('Inconsistent native result for ' + plan.name)
  return { ...plan, prefix: r.prefixSteps, checked: r.checkedTensors, matchedPrefix: !!r.truncated && !r.differentTensors,
    stop: r.firstUnsupported ?? r.ruleFailures[0], tensor: r.tensorFailures[0] }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: {
    case: { type: 'string' }, verify: { type: 'string' }, 'rules-only': { type: 'boolean' },
  } })
  if (values.verify && values['rules-only']) throw Error('Verification requires tensors')
  const plans = scenarios.filter(p => values.case === undefined || p.name === values.case)
  if (!plans.length) throw Error('Expected --case ' + Object.keys(deals).join(', '))
  const reports = []
  for (const plan of plans) {
    const p = probe(plan, !values['rules-only'])
    if (values.verify) reports.push(verify(values.verify, p))
    else for (const row of p.rows)
      if (!process.stdout.write(JSON.stringify(row) + '\n')) await once(process.stdout, 'drain')
  }
  if (values.verify) {
    const matchedPrefixes = reports.filter(r => r.matchedPrefix).length
    console.log(JSON.stringify({ cases: reports.length, matchedPrefixes, reports }))
    if (matchedPrefixes !== reports.length) process.exitCode = 1
  }
}
