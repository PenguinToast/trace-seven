import assert from 'node:assert/strict'
import test from 'node:test'
import { probe } from './entry_probe.ts'

type Plan = Parameters<typeof probe>[0]
type Pieces = { id?: string, rezzed?: boolean, counters?: { power?: number, virus?: number, credit?: number } }[]
const air = 'airbladex_jsrf_ed', zato = 'zato_city_grid', baklan = 'baklan_bochkin'
function sample(plan: Plan) {
  const rows = probe(plan).filter(r => r.type === 'step')
  const last = rows.at(-1)!, rig: Pieces = last.state.rig
  const ice: Pieces = last.state.servers.flatMap(s => s.ice)
  const choices = rows.filter(r => r.phase === 'choice')
  const order = choices.find(r => r.actions[0].pickPurpose === 'order')
  const focus = (id: string) => choices.filter(r => r.view.focus && 'id' in r.view.focus && r.view.focus.id === id)
  const power = (id: string) => rig.find(p => p.id === id)?.counters?.power ?? 0
  return { rows, last, rig, ice, choices, order, focus, power }
}

test('Baker redirects only its own run and spends stealth only when switching servers', () => {
  const basic = sample({ name: 'baker' })
  const stay = sample({ name: 'baker', redirect: 'stay' })
  const redirect = sample({ name: 'baker', redirect: 'rd' })
  const target = ({ rows }: typeof basic) => rows.find(r => r.phase === 'access')!.view.accessing!.from
  const offer = ({ choices }: typeof basic) => choices.find(r => r.actions[0].pickPurpose === 'targetServer')
  assert.equal(offer(basic), undefined)
  assert.deepEqual(offer(stay)!.actions.map(a => a.mode), ['stay', 'hq', 'rd'])
  assert.deepEqual([basic, stay, redirect].map(target), ['archives', 'archives', 'rd'])
  assert.deepEqual([basic, stay, redirect].map(s => s.rig[0].counters?.credit), [1, 1, 0])
  assert.equal(target(sample({ name: 'maintenance' })), 'hq')
})

test('Zero-strength host removal cancels pending listeners and preserves earlier payouts', () => {
  for (const first of [0, 1] as const) {
    const { last, power, order } = sample({ name: 'chisel', first })
    assert.deepEqual(order!.actions.map(a => a.card), ['hq.ice.0.hosted.0', 'rig.0'])
    assert.deepEqual(last.state.corp.discard, ['flyswatter'])
    assert.deepEqual(last.state.runner.discard, ['chisel'])
    assert.equal(power(baklan), first)
    const event = sample({ name: 'event', first })
    assert.deepEqual(event.order!.actions.map(a => a.card), ['hq.ice.0.hosted.0', 'runner.other.0'])
    assert.equal(event.ice.length, first)
  }
  const grid = sample({ name: 'grid' })
  assert.equal(grid.ice.length, 0)
  assert.equal(grid.focus(zato).length, 0)
  assert.equal(grid.rows.find(r => r.phase === 'access')!.view.accessing?.id, zato)
})

test('Airblade can prevent either printed Sandstone or the selected Zato instruction', () => {
  const sand = sample({ name: 'blade', prevent: [1] })
  const grid = sample({ name: 'blade', prevent: [2] })
  assert.deepEqual(sand.order!.actions.map(a => a.card), ['remote1.ice.0', 'remote1.root.0'])
  assert.equal(sand.ice[0].counters?.virus, undefined)
  assert.equal(grid.ice[0].counters?.virus, 1)
  assert.equal(sand.focus(zato).length, 2)
  assert.equal(grid.focus(zato).length, 1)
  const selected = grid.focus(zato)[0]
  assert.equal(selected.actions[0].pickPurpose, 'fireSub')
  assert.equal(selected.step + 1, grid.focus(air)[1].step)
  assert.equal(grid.power(air), 2)
})

test('Zato first cancels the printed trigger on trash, or permits a fresh interruption if prevented', () => {
  const trash = sample({ name: 'blade', first: 1, trash: true })
  assert.equal(trash.focus(air).length, 1)
  assert.deepEqual(trash.last.state.corp.discard, ['sandstone'])
  const grid = sample({ name: 'blade', first: 1, prevent: [1] })
  assert.equal(grid.ice[0].counters?.virus, 1)
  const both = sample({ name: 'blade', first: 1, prevent: [1, 2] })
  assert.equal(both.ice[0].counters?.virus, undefined)
  assert.equal(both.focus(air).length, 2)
  assert.equal(both.power(air), 1)
})

test('A bypass skips remaining encounter listeners and derez cancels the Lethe tag and Reality Plus', () => {
  const gain = sample({ name: 'lethe' })
  const draw = sample({ name: 'lethe', first: 1, draw: true })
  const derez = sample({ name: 'lethe', derez: true })
  assert.equal(gain.power(baklan), 1)
  assert.equal(draw.power(baklan), 0)
  assert.equal(gain.last.state.runner.tags, 1)
  assert.equal(draw.last.state.runner.tags, 1)
  assert.equal(derez.last.state.runner.tags, 0)
  assert.ok(!derez.ice[0].rezzed)
  assert.equal(derez.focus('nbn_reality_plus').length, 0)
  assert.equal(gain.last.state.corp.credits, derez.last.state.corp.credits + 2)
  assert.equal(draw.last.state.corp.hand.length, derez.last.state.corp.hand.length + 2)
})

test('Capybara does not invalidate the separate Jeitinho listener in the heap', () => {
  for (const first of [0, 1] as const) {
    const { order, rig, last } = sample({ name: 'heap', first, derez: true })
    assert.equal(order!.actions[0].trigger, 'bypass')
    assert.deepEqual(order!.actions.map(a => a.card), ['rig.0', 'runner.discard.0'])
    assert.deepEqual(rig.map(p => p.id), ['jeitinho'])
    assert.equal(last.state.runner.clicks, order!.state.runner.clicks - 1)
    assert.equal(last.state.runner.credits, order!.state.runner.credits - 1)
    assert.equal(last.state.runner.tags, 0)
  }
  const keep = sample({ name: 'heap', first: 1 })
  assert.equal(keep.last.state.runner.tags, 1)
  assert.equal(keep.rig.length, 2)
})

test('Konjin returns to the outer ice after a forced encounter, including after Chisel', () => {
  const block = sample({ name: 'konjin', prevent: [2] })
  const bids = (row: typeof block.rows[number]) => row.actions[0].pickPurpose === 'psiBid'
  assert.equal(block.choices.filter(bids).length, 0)
  const tie = sample({ name: 'konjin', tie: true })
  assert.equal(tie.choices.filter(bids).length, 2)
  assert.equal(tie.focus(air).length, 2)
  const inner = sample({ name: 'konjin', prevent: [3] })
  assert.equal(inner.focus(air).length, 3)
  assert.equal(inner.last.state.runner.credits, 1)
  const trash = sample({ name: 'forced' })
  assert.deepEqual(trash.last.state.corp.discard, ['paywall'])
  assert.equal(trash.focus(air).length, 2)
  const resume = trash.rows[trash.focus('konjin').at(-1)!.step + 1]
  assert.equal(resume.phase, 'encounter-ice')
  assert.equal(resume.view.run?.server, 'rd')
  assert.equal(resume.view.run?.position, 1)
  assert.equal(trash.rows.filter(r => r.phase === 'access').at(-1)!.view.accessing?.from, 'rd')
})
