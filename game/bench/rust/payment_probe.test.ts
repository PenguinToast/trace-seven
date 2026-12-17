import assert from 'node:assert/strict'
import test from 'node:test'
import { validate } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { probe, scenarios } from './payment_probe.ts'

type Step = Extract<ReturnType<typeof probe>['rows'][number], { type: 'step' }>

function balances({ view }: Step) {
  const installed = view.rig.map(f => (f as { counters?: { credit?: number } }).counters?.credit ?? 0)
  return [view.runner.credits, view.run?.credits ?? 0, ...installed]
}

test('Legal Standard games pay exactly three credits across every allocation and reach the next decision', () => {
  for (const name of scenarios) for (const split of ['min', 'mix', 'max'] as const) {
    const { rows, funding } = probe(name, split)
    const header = rows[0], before = rows[funding[0].step + 1], after = rows.at(-2)!, end = rows.at(-1)!
    assert.ok(header.type === 'game' && canPair(header.corp, header.runner))
    for (const deck of [header.corp, header.runner]) assert.deepEqual(validate(deck), [])
    assert.ok(before.type === 'step' && after.type === 'step')
    assert.ok(end.type === 'end' && end.truncated && !end.winner)
    const total = (r: Step) => balances(r).reduce((a, b) => a + b)
    assert.equal(total(before) - total(after), 3, name + '/' + split)
    if (funding[0].cost === 1) {
      assert.equal(after.phase, 'encounter-ice')
      const ice = after.view.servers.find(s => s.id === 'rd')!.ice[0]
      assert.ok('subs' in ice)
      assert.deepEqual(ice.subs, [[1, 0]])
    } else {
      assert.equal(after.view.corp.discard.at(-1), name === 'remote' ? 'regolith_mining_license' : 'manegarm_skunkworks')
    }
    for (const { step, modes, pick } of funding) {
      const row = rows[step + 1]
      assert.ok(row.type === 'step' && row.side === 'runner' && row.phase === 'choice')
      assert.deepEqual(row.actions.map(a => a.mode), modes)
      assert.equal(row.actions[row.choice].mode, pick)
      assert.ok(modes.every((n, i) => n >= 0 && n === modes[0] - i))
    }
  }
})

test('Temporary credits precede installed sources, with separate pump and break payments', () => {
  const { rows, funding } = probe('mixed-break', 'min', true)
  const expected = ['run', 'overclock', 'mantle.0', 'cezve.1']
  assert.deepEqual(funding.map(f => f.source), [...expected, ...expected])
  assert.deepEqual(funding.map(f => f.cost), [1, 1, 1, 1, 2, 2, 2, 2])
  const first = rows[funding[0].step + 1]
  assert.ok(first.type === 'step' && first.view.runner.scored.includes('witch_hunt'))
  assert.equal(first.view.corp.badPub, 1)
  assert.equal(first.view.run?.credits, 6)
  assert.ok(rows.every(r => r.type !== 'step' || r.tensor?.length))
  const repeat = probe('mixed-break', 'min')
  assert.deepEqual(repeat.funding, funding)
  assert.deepEqual(repeat.rows.map(r => r.type === 'step' && r.choice), rows.map(r => r.type === 'step' && r.choice))
  assert.deepEqual(probe('mixed-break', 'max').funding.map(f => [f.source, f.pick]), [['run', 1], ['overclock', 2]])
})

test('Trash allocation is atomic in either installation order and excludes Cezve on remotes', () => {
  for (const name of ['mixed-trash', 'reverse-trash']) {
    const { rows, funding } = probe(name)
    const order = name === 'mixed-trash' ? ['azimat.0', 'cezve.1'] : ['cezve.0', 'azimat.1']
    assert.deepEqual(funding.map(f => f.source), ['run', 'overclock', ...order])
    assert.deepEqual(funding.map(f => f.pick), [0, 1, 1, 1])
    for (const { step } of funding) {
      const row = rows[step + 1]
      assert.ok(row.type === 'step')
      assert.deepEqual(balances(row), [3, 6, 2, 2])
      assert.deepEqual(row.view.corp.discard, [])
    }
    const after = rows.at(-2)!
    assert.ok(after.type === 'step')
    assert.deepEqual(balances(after), [3, 5, 1, 1])
  }
  const remote = probe('remote', 'min').funding
  assert.equal(remote.length, 1)
  assert.equal(remote[0].source, 'azimat.1')
  assert.deepEqual(remote[0].modes, [2, 1])
  assert.equal(remote[0].pick, 1)
  assert.deepEqual(probe('double-azimat', 'max').funding.map(f => [f.source, f.pick]), [['azimat.0', 2], ['azimat.1', 1]])
  assert.deepEqual(probe('double-mantle', 'min').funding.map(f => f.source), ['mantle.0', 'mantle.1', 'mantle.0', 'mantle.1'])
})
