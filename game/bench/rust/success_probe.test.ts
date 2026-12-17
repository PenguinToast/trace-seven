import assert from 'node:assert/strict'
import test from 'node:test'
import { plans, probe } from './success_probe.ts'

type Plan = Parameters<typeof probe>[0]
function sample(plan: Plan) {
  const rows = probe(plan).filter(r => r.type === 'step')
  const orders = rows.filter(r => r.actions[0].trigger === 'success')
  return { rows, orders, last: rows.at(-1)!, paths: orders.map(r => r.actions.map(a => a.card)) }
}
const identity = 'runner.identity', event = 'runner.other.0', hosted = 'rd.ice.0.hosted.0'

test('First success on the mark orders Sable and Virtuoso alongside Leech and Jailbreak', () => {
  for (const p of plans()) {
    const marked = p.name === 'markedRD' || p.name === 'markedHQ'
    if (!marked && p.name !== 'unmarked') continue
    const { rows, last, paths } = sample(p)
    assert.deepEqual(paths[0], marked ? [identity, 'rig.0', 'rig.1', event] : ['rig.1', event])
    assert.equal(last.view.runner.clicks, marked ? 2 : 1)
    const accesses = rows.filter(r => r.phase === 'access').map(r => r.view.run?.server)
    assert.deepEqual(accesses, p.name === 'markedHQ' ? ['hq', 'hq', 'hq']
      : marked ? ['rd', 'rd', 'hq'] : ['rd', 'rd'])
  }
})

test('Light the Fire! resolves from the heap and suppresses Daily Quest throughout the window', () => {
  for (const p of plans()) {
    if (p.name !== 'fire') continue
    const { orders, paths, last } = sample(p)
    assert.deepEqual(paths[0], [identity, 'rig.0', 'runner.discard.0'])
    assert.equal(orders[1].state.corp.discard.includes('daily_quest'), p.order[0] === 2)
    assert.deepEqual(last.state.corp.discard, ['daily_quest'])
    assert.equal(last.view.runner.credits, 1)
    assert.equal(last.phase, 'action')
  }
  const { last } = sample({ name: 'active', order: [1] })
  assert.equal(last.view.runner.credits, 4)
  assert.equal(last.phase, 'access')
})

test('An install cannot add a fresh Leech to the queue or transfer an old pending trigger', () => {
  const keep = sample({ name: 'depths', order: [3, 0, 0] })
  assert.deepEqual(keep.paths.slice(0, 2), [
    [identity, hosted, 'rig.0', event], [identity, hosted, 'rig.0'],
  ])
  const replace = sample({ name: 'replace', order: [3, 0] })
  const unhost = sample({ name: 'replaceHost', order: [3, 1] })
  const tree = sample({ name: 'tree', order: [2, 0] })
  assert.deepEqual(replace.paths[1], [identity, hosted])
  assert.deepEqual(unhost.paths[1], [identity, 'rig.0'])
  assert.deepEqual(tree.paths[1], [identity, event])
  for (const [s, counters] of [[keep, [1, 0]], [replace, [0]], [unhost, [1, 0]], [tree, [0]]] as const) {
    const rig: { id?: string, counters?: { virus?: number } }[] = s.last.state.rig
    assert.deepEqual(rig.filter(p => p.id === 'leech').map(p => p.counters?.virus ?? 0), counters)
  }
  assert.equal(keep.last.view.runner.credits, unhost.last.view.runner.credits + 2)
})

test('Jailbreak finishes the Class Act selection before the next success order', () => {
  const { rows, orders, paths } = sample({ name: 'draw', order: [2, 1] })
  const after = rows[orders[0].step + 1]
  assert.equal(after.actions[0].pickPurpose, 'discard')
  assert.equal(after.actions.length, 2)
  assert.equal(after.view.run?.phase, 'success')
  assert.equal(orders[1].step, after.step + 1)
  assert.deepEqual(paths[1], [identity, 'rig.1'])
})

test('Runner orders resolve before the Corp chooses when to advance or pay', () => {
  for (const i of [0, 1]) {
    const { rows, paths, last } = sample({ name: 'handoff', order: [i, i] })
    assert.deepEqual(paths, [[identity, 'rig.0'], ['corp.identity', 'remote1.root.0']])
    const advance = rows.find(r => r.actions[0].pickPurpose === 'advance')!
    assert.equal(advance.view.runner.credits, i ? 4 : 2)
    assert.equal(last.view.runner.credits, 4)
  }
})

test('Manifold can restrict the bid before Daily Quest pays, including a run ending before access', () => {
  for (const p of plans()) {
    if (p.name !== 'psi') continue
    const { rows, paths, last } = sample(p)
    assert.deepEqual(paths, [[identity, 'rig.0'], ['remote1.root.0', 'corp.other.0']])
    const bids = rows.filter(r => r.actions[0].pickPurpose === 'psiBid')
    assert.deepEqual(bids.map(r => r.side), ['corp', 'runner'])
    assert.deepEqual(bids[1].actions.map(a => a.mode), p.order[1] ? [0, 1] : [0, 1, 2])
    assert.equal(last.phase, p.bid === 1 ? 'access' : 'action')
    assert.equal(last.view.runner.credits, p.bid === 1 ? 2 : 3)
  }
})
