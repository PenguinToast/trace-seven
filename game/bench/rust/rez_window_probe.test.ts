import assert from 'node:assert/strict'
import test from 'node:test'
import { plans, probe } from './rez_window_probe.ts'

type Step = Extract<ReturnType<typeof probe>[number], { type: 'step' }>
type Piece = { id?: string, strength?: number, rezzed?: boolean, counters?: { power?: number } }
const echo = 'hq.ice.0', wave = 'hq.ice.1', grid = 'hq.root.0'
const ice = (r: Step): Piece[] => r.state.servers.find(s => s.id === 'hq')!.ice
const rig = (r: Step): Piece[] => r.state.rig
const menu = (r: Step) => r.actions.map(a => a.card)
const subjects = (r: Step) => r.actions.map(a => a.triggerSubject)
const pick = (r: Step) => r.actions[r.choice]

function sample(index: number) {
  const rows = probe(plans[index]).filter(r => r.type === 'step')
  const orders = rows.filter(r => r.actions[0].trigger === 'rez')
  const last = rows.at(-1)!
  const prompts = (id: string) => rows.filter(r => r.phase === 'choice' && r.actions[0].pickPurpose !== 'replace' &&
    r.view.focus && 'id' in r.view.focus && r.view.focus.id === id)
  return { last, orders, prompts }
}

test('Laboratory publishes both ice, orders Barry twice and resumes the Corp queue after a Wave search', () => {
  const { orders: [runner, corp, after, next], prompts, last } = sample(0)
  assert.ok(ice(runner).every(p => p.rezzed && !p.counters))
  assert.deepEqual(menu(runner), ['runner.identity', 'runner.identity'])
  assert.deepEqual(subjects(runner), [echo, wave])
  assert.equal(runner.side, 'runner')
  assert.equal(corp.side, 'corp')
  assert.deepEqual(prompts('barry_baz_wong_tri_maf_veteran').map(r => pick(r).id), ['the_twinning', 'backstitching'])
  assert.deepEqual(rig(corp).map(p => p.id), ['the_twinning', 'backstitching'])
  assert.deepEqual(menu(corp), [echo, grid, wave, echo, grid])
  assert.deepEqual(subjects(corp), [echo, echo, undefined, wave, wave])
  assert.deepEqual(prompts('wave').map(r => pick(r).id ?? pick(r).answer), [true, 'palisade'])
  assert.equal(after.state.corp.hand.at(-1), 'palisade')
  assert.deepEqual(menu(after), [echo, grid, echo, grid])
  assert.deepEqual(subjects(next), [echo, undefined, wave])
  assert.equal(ice(last)[0].counters?.power, 2)
  assert.deepEqual([last.side, last.window], ['runner', 'initiation'])
})

test('Derezzing a subject removes its printed ability and public label, preserving other queued listeners', () => {
  const { orders: [runner, corp, after], prompts, last } = sample(1)
  assert.deepEqual(subjects(runner), [wave, echo])
  assert.equal(pick(runner).triggerSubject, echo)
  assert.deepEqual(menu(corp), [wave, echo, grid, echo, grid])
  assert.deepEqual(subjects(corp), [undefined, wave, wave, echo, echo])
  assert.deepEqual(menu(after), [echo, grid, echo])
  assert.deepEqual(subjects(after), [undefined, undefined, echo])
  assert.equal(prompts('wave').length, 0)
  assert.equal(ice(last)[0].counters?.power, 2)
  assert.equal(ice(last)[0].strength, 3)
  assert.ok(!ice(last)[1].rezzed)
})

test('The two Grid matches were already collected, but pending Echo triggers need a live source', () => {
  const early = sample(2)
  assert.deepEqual(menu(early.orders[2]), [grid, wave])
  assert.equal(ice(early.last)[0].counters?.power ?? 0, 0)
  assert.equal(ice(early.last)[1].strength, 6)
  const both = sample(3)
  assert.deepEqual(both.prompts('brasilia_government_grid').map(r => pick(r).id), ['wave', 'echo'])
  assert.ok(ice(both.last).every(p => !p.rezzed))
  assert.deepEqual(ice(both.last).map(p => p.strength), [3, 6])
  assert.equal(ice(sample(4).last)[0].counters?.power, 1)
})

test('Approach resumes Corp priority after any of the three sources resolves first', () => {
  for (const [index, expected] of [[5, 2], [6, 2], [7, 1]]) {
    const { orders, last } = sample(index)
    assert.deepEqual(menu(orders[0]), [wave, echo, grid])
    assert.ok(subjects(orders[0]).every(s => s === undefined))
    assert.equal(ice(last)[0].counters?.power, expected)
    assert.equal(ice(last)[1].strength, index === 5 ? 3 : 6)
    assert.deepEqual([last.side, last.window], ['corp', 'approach-ice'])
  }
})

test('On Corp turn two distinct Prototypes and Echo finish before Barry can install', () => {
  for (const index of [8, 9]) {
    const { orders, prompts, last } = sample(index)
    const [first, next] = orders.slice(-2)
    assert.deepEqual(menu(first), [echo, 'remote1.root.0', 'remote2.root.0'])
    assert.ok(subjects(first).every(s => s === undefined))
    const [install] = prompts('barry_baz_wong_tri_maf_veteran')
    assert.ok(install.step > next.step)
    const roots: Piece[] = install.state.servers.flatMap(s => s.root)
    assert.deepEqual(roots.map(p => p.counters?.power), [3, 2])
    assert.equal(ice(install)[0].counters?.power, 1)
    assert.deepEqual(rig(last).map(p => p.id), index === 8 ? ['backstitching'] : [])
    assert.deepEqual([last.side, last.window], ['corp', 'response'])
  }
})
