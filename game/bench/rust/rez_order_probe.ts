/**
 * Fixed Open deals through the priority window after a manual rez order.
 * Default stdout is privileged oracle JSONL with compact-7 observations.
 * The longer 48-branch Laboratory test runs only with --case lab-mix.
 *
 * node --experimental-strip-types bench/rust/rez_order_probe.ts --case lab
 * node --experimental-strip-types bench/rust/rez_order_probe.ts --case lab-mix --verify .neural/trace7-sim.exe
 * node --experimental-strip-types bench/rust/rez_order_probe.ts --case lab-barrier --verify .neural/trace7-sim.exe
 * node --experimental-strip-types bench/rust/rez_order_probe.ts --verify .neural/trace7-sim.exe
 */
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { parseArgs } from 'node:util'
import { decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import type { View } from '../../types.ts'
import { trace } from './oracle.ts'

const lab = 'lightning_laboratory', proto = 'working_prototype', grid = 'brasilia_government_grid'
const barrier = 'ablative_barrier', palisade = 'palisade'
const pair: [Deck, Deck] = [
  { name: 'Rez orders', identity: 'thule_subsea_safety_below', side: 'corp', format: 'open', cards: {
    send_a_message: 3, lightning_laboratory: 3, orbital_superiority: 1, superconducting_hub: 3,
    working_prototype: 3, ablative_barrier: 3, brasilia_government_grid: 3, echo: 3, hedge_fund: 3,
    palisade: 3, petty_cash: 3, regolith_mining_license: 3, tithe: 3, whitespace: 3, lamplighter: 3, b_1001: 3,
  } },
  { ...decks.docklands, format: 'open' },
]

const deals = {
  lab: { index: 681, order: 99, installs: [proto, palisade, palisade, lab], sources: [proto, proto] },
  'lab-mix': { index: 297, order: 99, installs: [proto, palisade, 'echo', lab], sources: ['echo', proto, 'echo', proto] },
  ablative: { index: 38, order: 28, installs: [proto, barrier], sources: [barrier, proto] },
  grid: { index: 72, order: 72, installs: ['echo', grid, palisade], sources: ['echo', grid] },
}
type Deal = keyof typeof deals

// Reverse the two physical Laboratory selections independently of trigger
// order. For Brasília, cross both orders with accepting or skipping the boost.
export function probe(name: Deal, first: number, alternate: boolean, tensors = false, tail = 0) {
  const { index, order, installs, sources } = deals[name]
  const laboratory = name === 'lab' || name === 'lab-mix'
  const limit = order + sources.length + Number(name === 'grid')
  // For the four-trigger queue, select from three remaining entries, then
  // two. The engine resolves the final entry without prompting again.
  const picks = [first, Math.floor(tail / 2), tail % 2]
  const pending: { source: string; target?: string }[] = []
  let echoPower = 0, protoPower = 1
  let step = -1, installed = 0, ran = false, picked = 0
  function choose(v: View) {
    step++
    const { side, phase, actions } = v
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    if (step >= order && step < order + sources.length - 1) {
      assert.equal(side, 'corp')
      assert.equal(phase, 'choice')
      assert.equal(v.focus, undefined)
      assert.equal(v.window, undefined)
      assert.ok(actions.every(a => a.kind === 'choice' && a.trigger === 'rez' && a.pickPurpose === 'order'))
      const ice = v.servers.find(s => s.id === 'hq')!.ice
      if (step === order) {
        const subjects = ice.map(f => f.uid)
        if (alternate) subjects.reverse()
        for (const [i, source] of sources.entries())
          pending.push({ source, target: laboratory ? subjects[Math.floor(i * 2 / sources.length)] : undefined })
      }
      assert.deepEqual(actions.map(a => a.id), pending.map(p => p.source))
      // Only copies with more than one remaining trigger get a subject.
      assert.deepEqual(actions.map(a => a.triggerSubject),
        pending.map(p => pending.some(q => p !== q && q.source === p.source) ? p.target : undefined))
      if (name !== 'grid') assert.equal(v.servers.flatMap(s => s.root).find(f => f.id === proto)?.counters?.power, protoPower)
      if (name === 'lab-mix') {
        assert.equal(v.run?.phase, 'initiation')
        assert.ok(ice.every(f => f.rezzed))
        assert.equal(ice[1].counters?.power ?? 0, echoPower)
      }
      const pick = picks[step - order]
      const [chosen] = pending.splice(pick, 1)
      if (chosen.source === proto) protoPower++
      if (chosen.source === 'echo' && chosen.target === ice[1]?.uid) echoPower++
      return pick
    }
    if (step === limit - 1) {
      assert.equal(side, laboratory ? 'runner' : 'corp')
      assert.equal(v.window, laboratory ? 'initiation' : 'approach-ice')
      if (name === 'grid') {
        const [echo, ice] = v.servers.find(s => s.id === 'hq')!.ice
        assert.equal(!!echo.rezzed, alternate)
        assert.equal(ice.strength, alternate ? 2 : 5)
      } else {
        const support = v.servers.flatMap(s => s.root).find(f => f.id === proto)
        assert.equal(support?.counters?.power, laboratory ? 3 : 2)
        if (name === 'lab-mix') assert.equal(v.servers.find(s => s.id === 'hq')!.ice[1].counters?.power, 1)
      }
      return find('continue')
    }
    if (step > order) {
      assert.equal(v.focus?.id, grid)
      assert.deepEqual(actions.map(a => a.id ?? a.mode), ['echo', 'decline'])
      assert.deepEqual(v.reaction?.pending, first ? ['echo'] : undefined)
      return Number(alternate)
    }
    if (phase === 'choice' && v.focus?.id === lab) {
      if (actions[0].answer === true) return 0
      return Number(picked++ === 0 && alternate)
    }
    if (actions[0].pickPurpose === 'replace') return actions.findIndex(a => a.mode === 'decline')
    if (side === 'corp') {
      const rez = actions.findIndex(a => a.kind === 'rez' && (!laboratory || a.id === proto))
      if (rez >= 0) return rez
      if (find('score', lab) >= 0) return find('score', lab)
      if (phase === 'action' && v.corp.clicks) {
        // First rez Echo on a separate run so the Grid only reacts to Palisade.
        if (installed < installs.length && !(name === 'grid' && installed === 1 && !ran)) {
          const id = installs[installed++]
          return find('play', id, id === proto || id === lab ? 'new' : 'hq')
        }
        if (find('advance', lab) >= 0) return find('advance', lab)
      }
    } else if (phase === 'action' && v.runner.clicks &&
        (!laboratory || v.corp.scored.some(f => f.id === lab)) && (!ran || v.servers.find(s => s.id === 'hq')!.ice.length === 2)) {
      ran = true
      return find('run', undefined, 'hq')
    }
    for (const kind of ['keep', 'credit', 'continue', 'pass', 'end-turn']) if (find(kind) >= 0) return find(kind)
    throw Error('Unexpected ' + name + ' decision at step ' + step)
  }
  const options = { seed: 'orders-e48/' + (laboratory ? 'lab' : name), index, limit, mode: 'policy' as const, tensors,
    liveIce: tensors, subroutines: tensors, captions: tensors, runHistory: tensors, corpText: tensors }
  const rows = Array.from(trace(pair, options, choose))
  const end = rows.at(-1)!
  assert.ok(end.type === 'end' && end.truncated && end.step === limit)
  return { name, first, alternate, order, ...(name === 'lab-mix' ? { picks } : {}), steps: limit, rows }
}

const tranquility = 'tranquility_home_grid', hub = 'superconducting_hub', asset = 'regolith_mining_license'
const barrierPair: [Deck, Deck] = [
  { ...pair[0], cards: Object.fromEntries(Object.entries(pair[0].cards)
    .map(([key, count]) => [key === grid ? tranquility : key, count])) },
  pair[1],
]

// The Laboratory and Hub supply threat 3. The Laboratory rezzes two ice,
// each with its own Prototype trigger. Interrupt before, between or after
// those triggers and keep the destination Grid only on the payout branches.
export const barrierPlans = [0, 1, 2].flatMap(before =>
  (['decline', 'replace', 'gain', 'draw'] as const).map(branch => ({ before, branch })))

export function labBarrier(before: number, branch: typeof barrierPlans[number]['branch'], tensors = false) {
  const order = 207, limit = order + 4 + (branch === 'decline' ? 0 : branch === 'replace' ? 2 : 3)
  const installs = [hub, tranquility, proto, barrier, 'whitespace', lab]
  let next = 0, ordered = 0, step = -1
  function choose(v: View) {
    step++
    const { actions, side, phase } = v
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    if (step >= order) {
      assert.equal(v.run?.phase, 'initiation')
      const support = v.servers.flatMap(s => s.root).find(p => p.id === proto)
      if (step === limit - 1) {
        assert.equal(side, 'runner')
        assert.equal(v.window, 'initiation')
        assert.equal(support?.counters?.power, 3)
        assert.equal(v.corp.credits, branch === 'gain' ? 2 : 0)
        return find('continue')
      }
      assert.equal(side, 'corp')
      assert.equal(phase, 'choice')
      if (actions[0].trigger === 'rez') {
        if (!ordered) {
          const ice = v.servers.find(s => s.id === 'hq')!.ice
          assert.deepEqual(actions.map(a => a.id), [barrier, proto, proto])
          assert.deepEqual(actions.map(a => a.triggerSubject), [undefined, ...ice.map(p => p.uid)])
        }
        ordered++
        const wantsBarrier = support?.counters?.power === before + 1 && actions.some(a => a.id === barrier)
        return actions.findIndex(a => a.id === (wantsBarrier ? barrier : proto))
      }
      assert.equal(support?.counters?.power, before + 1)
      assert.deepEqual(v.reaction?.pending ?? [], Array(2 - before).fill(proto))
      if (v.focus?.id === barrier)
        return actions.findIndex(a => branch === 'decline' ? a.mode === 'decline' : a.id === asset)
      if (v.focus?.id === tranquility) return Number(branch === 'draw')
      assert.equal(v.focus?.id, asset)
      if (actions[0].pickPurpose === 'replace')
        return actions.findIndex(a => branch === 'replace' ? a.id === tranquility : a.mode === 'decline')
      return find('choice', undefined, 'remote2')
    }
    if (phase === 'choice' && v.focus?.id === hub) return actions.findIndex(a => a.answer === false)
    if (phase === 'choice' && v.focus?.id === lab) return 0
    if (actions[0].pickPurpose === 'replace') return actions.findIndex(a => a.mode === 'decline')
    if (side === 'corp') {
      for (const id of [tranquility, proto]) if (find('rez', id) >= 0) return find('rez', id)
      for (const id of [hub, lab]) if (find('score', id) >= 0) return find('score', id)
      if (phase === 'action') {
        const id = installs[next]
        if (id) {
          const play = find('play', id, id === barrier || id === 'whitespace' ? 'hq' : 'new')
          if (play >= 0) { next++; return play }
        }
        for (const id of [hub, lab]) if (find('advance', id) >= 0) return find('advance', id)
      }
    } else if (phase === 'action' && v.corp.scored.some(f => f.id === lab)) return find('run', undefined, 'hq')
    for (const kind of ['keep', 'credit', 'continue', 'pass', 'end-turn']) if (find(kind) >= 0) return find(kind)
    throw Error('Unexpected Laboratory decision at step ' + step)
  }
  assert.ok(canPair(...barrierPair) && !barrierPair.some(d => validate(d).length))
  const rows = Array.from(trace(barrierPair, { seed: 'lab-barrier', index: 123, limit, mode: 'policy', tensors,
    liveIce: tensors, subroutines: tensors, captions: tensors, runHistory: tensors, corpText: tensors }, choose))
  const end = rows.at(-1)!
  assert.ok(end.type === 'end' && end.truncated && end.step === limit && ordered === 2)
  return { name: 'lab-barrier', before, branch, order, steps: limit, rows }
}

function verify(file: string, { rows, ...plan }: ReturnType<typeof probe | typeof labBarrier>) {
  const input = rows.map(row => JSON.stringify(row) + '\n').join('')
  const proc = spawnSync(file, ['verify', '-'], { input, encoding: 'utf8', windowsHide: true })
  if (proc.error) throw proc.error
  if (!proc.stdout) throw Error('Verifier failed: ' + proc.stderr)
  const r = JSON.parse(proc.stdout)
  // The verifier exits 1 even on a matching truncated prefix.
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
  if (!canPair(...pair) || pair.some(d => validate(d).length)) throw Error('Invalid rez order registration')
  const names = (Object.keys(deals) as Deal[]).filter(name => values.case === undefined ? name !== 'lab-mix' : values.case === name)
  if (!names.length && values.case !== 'lab-barrier') throw Error('Expected --case lab, lab-mix, lab-barrier, ablative or grid')
  const reports: ReturnType<typeof verify>[] = []
  async function emit(p: ReturnType<typeof probe | typeof labBarrier>) {
    if (values.verify) reports.push(verify(values.verify, p))
    else for (const row of p.rows)
      if (!process.stdout.write(JSON.stringify(row) + '\n')) await once(process.stdout, 'drain')
  }
  if (values.case === 'lab-barrier') for (const { before, branch } of barrierPlans)
    await emit(labBarrier(before, branch, !values['rules-only']))
  for (const name of names) for (const first of deals[name].sources.keys()) {
    for (const alternate of name === 'ablative' ? [false] : [false, true]) for (let tail = 0; tail < (name === 'lab-mix' ? 6 : 1); tail++) {
      await emit(probe(name, first, alternate, !values['rules-only'], tail))
    }
  }
  if (values.verify) {
    const matchedPrefixes = reports.filter(r => r.matchedPrefix).length
    console.log(JSON.stringify({ cases: reports.length, matchedPrefixes, reports }))
    if (matchedPrefixes !== reports.length) process.exitCode = 1
  }
}
