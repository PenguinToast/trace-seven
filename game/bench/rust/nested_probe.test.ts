import assert from 'node:assert/strict'
import test from 'node:test'
import { probe } from './nested_probe.ts'

type Plan = Parameters<typeof probe>[0]
type Pieces = { id?: string, rezzed?: boolean, counters?: { power?: number } }[]
const barry = 'barry_baz_wong_tri_maf_veteran'
function sample(plan: Plan) {
  const rows = probe(plan).filter(r => r.type === 'step')
  const last = rows.at(-1)!
  const setup = rows.find(r => r.actions[0].pickPurpose === 'fireSub')
  const install = rows.find(r => r.view.focus && 'id' in r.view.focus && r.view.focus.id === barry)
  const access = rows.filter(r => r.phase === 'access')
  const ice: Pieces = last.state.servers.flatMap(s => s.ice)
  return { rows, last, setup, install, access, ice }
}

test('Tucana can pause the steal for Barry only if the new ice is actually rezzed', () => {
  const rich = sample({ name: 'steal', defer: true, split: 3 })
  const poor = sample({ name: 'steal', split: 3 })
  assert.deepEqual(rich.ice.map(p => p.id), ['palisade', 'sleipnir'])
  assert.equal(rich.ice[1].rezzed, true)
  assert.equal(rich.install!.view.accessing?.id, 'offworld_office')
  assert.equal(rich.install!.actions[rich.install!.choice].id, 'the_twinning')
  assert.equal(rich.install!.step + 1, rich.access[1].step)
  assert.equal(rich.access[1].view.accessing?.id, 'tucana')
  assert.equal(rich.access[1].view.accessing?.index, 2)
  assert.ok(!poor.ice[1].rezzed)
  assert.equal(poor.install, undefined)
  assert.equal(poor.last.state.rig.length, 0)
  const decline = sample({ name: 'steal', decline: true })
  assert.equal(decline.ice[1].rezzed, true)
  assert.equal(decline.install!.actions[decline.install!.choice].mode, 'decline')
  assert.equal(decline.last.state.rig.length, 0)
})

test('A trashed Tucana finishes the nested rez without repeating either access', () => {
  const { last, install, access } = sample({ name: 'steal', trash: true })
  assert.deepEqual(access.map(r => r.view.accessing?.id), ['tucana', 'offworld_office'])
  assert.deepEqual(install!.state.corp.discard, ['tucana'])
  assert.equal(install!.view.accessing?.index, 2)
  assert.equal(last.state.rig.length, 1)
  assert.equal(last.phase, 'response')
})

test('Barry resolves before both ordered Corp rez triggers, all inside the original breach', () => {
  for (const order of [0, 1] as const) {
    const { rows, install, last, access } = sample({ name: 'wave', order })
    const choice = rows[install!.step + 1], offer = rows[choice.step + 1]
    assert.deepEqual(choice.actions.map(a => a.card), ['remote1.ice.0', 'remote2.root.0'])
    assert.equal(choice.actions[0].trigger, 'rez')
    assert.equal(choice.view.accessing?.id, 'offworld_office')
    const count = (i: number) => {
      const root: Pieces = rows[i].state.servers.find(s => s.id === 'remote2')!.root
      return root[0].counters?.power
    }
    assert.equal(count(offer.step), order + 1)
    assert.equal(count(last.step), 2)
    assert.equal(offer.state.corp.hand.length + 1, last.state.corp.hand.length)
    assert.equal(access[1].view.accessing?.id, 'tucana')
  }
})

test('Free rez from the top five or an R&D search resumes the Corp action after the Runner choice', () => {
  for (const plan of [{ name: 'test' }, { name: 'test', order: 1, decline: true }, { name: 'eminent' }] as const) {
    const { last, ice, install, rows } = sample(plan)
    if (plan.name === 'test') {
      const order = rows.find(r => r.actions[0].trigger === 'score')!
      assert.deepEqual(order.actions.map(a => a.card), ['corp.scored.0', 'corp.identity'])
    }
    assert.equal(install!.side, 'runner')
    assert.equal(install!.view.accessing, undefined)
    assert.equal(ice[0].id, 'm_i_c')
    assert.equal(ice[0].rezzed, true)
    assert.equal(last.state.corp.credits, install!.state.corp.credits)
    assert.equal(last.state.rig.length, 'decline' in plan ? 0 : 1)
    assert.equal(last.side, 'corp')
    assert.equal(last.phase, 'action')
  }
})

test('Mycoweb resolves only the selected click loss before the real M.I.C. encounter', () => {
  const { rows, setup, last } = sample({ name: 'inner' })
  assert.equal(setup!.actions[setup!.choice].mode, 1)
  assert.equal(setup!.state.runner.clicks, 3)
  const next = rows[setup!.step + 1]
  assert.equal(next.state.run?.phase, 'movement')
  assert.equal(next.state.runner.clicks, 2)
  assert.equal(last.state.runner.clicks, 0)
  const across = sample({ name: 'myco', sub: 0 })
  assert.equal(across.last.state.runner.clicks, 2)
  assert.equal(across.access.length, 1)
})

test('Zato trashes before the copied effect and both copy paths respect zero clicks and end-run', () => {
  const fired = sample({ name: 'zato' }), kept = sample({ name: 'zato', keep: true })
  assert.equal(fired.last.state.corp.discard.at(-1), 'm_i_c')
  assert.equal(fired.last.state.runner.clicks, 2)
  assert.equal(kept.last.state.runner.clicks, 1)
  assert.equal(kept.ice[0].id, 'm_i_c')
  for (const name of ['myco', 'zato'] as const) {
    const empty = sample({ name, last: true })
    assert.equal(empty.setup!.state.runner.clicks, 0)
    assert.equal(empty.last.state.runner.clicks, 0)
    assert.equal(empty.access.length, 1)
    const stop = sample({ name, sub: 2 })
    assert.equal(stop.last.state.runner.clicks, 3)
    assert.equal(stop.access.length, 0)
  }
})
