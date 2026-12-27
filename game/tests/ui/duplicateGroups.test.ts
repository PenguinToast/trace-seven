import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { moveRig, rigRows, rigSections, type RigOrder } from '../../ui/table/rigOrder.ts'
import { copyKey, copyGroups, groupByFirst, remoteGroups } from '../../ui/table/duplicateGroups.ts'

const samples = examples('duplicateGroups')

test('Only exposed matching remotes group, with the same neighbors from both seats', () => {
  const a = { uid: 'g5ibMmY0Gkawvg', id: 'nico_campaign', server: 'remote1', counters: { credit: 3 } }
  const hidden = { uid: 'hahhS6LcUiz6o_', id: 'nico_campaign', server: 'remote2' }
  const b = { uid: '4sJawpSCKu-6Hl', id: 'nico_campaign', server: 'remote3', counters: { credit: 9 } }
  for (const [index, seat] of (['corp', 'runner'] as const).entries()) {
    const { servers } = samples.view('only-exposed-matching-remotes-group/view', index)
    const original = servers.map(s => s.id)
    const row = remoteGroups(servers, seat, true)
    const grouped = row.filter(s => s.size > 1)
    const expected = seat === 'corp' ? [a, b] : [b, a]
    assert.deepEqual(grouped.map(g => g.item.id), expected.map(c => c.server))
    assert.deepEqual(grouped.map(g => g.item.root[0].uid), expected.map(c => c.uid))
    assert.deepEqual(grouped.map(g => g.item.root[0].counters?.credit), expected.map(c => c.counters.credit))
    assert.equal(row.find(g => g.item.id === hidden.server)?.size, 1)
    assert.deepEqual(servers.map(s => s.id), original)
    assert.ok(remoteGroups(servers, seat, false).every(g => g.size === 1))
    assert.ok(remoteGroups(servers, seat, true, [b.server]).every(g => g.size === 1))
    // A protecting ice or an additional root makes that remote unique.
    const withIce = servers.map(s => s.id === b.server ? { ...s, ice: [{ uid: 'ice' }] } : s)
    assert.ok(remoteGroups(withIce, seat, true).every(g => g.size === 1))
    const multi = servers.map(s => s.id === b.server ? { ...s, root: [...s.root, { uid: 'upgrade' }] } : s)
    assert.ok(remoteGroups(multi, seat, true).every(g => g.size === 1))
  }
})

test('Grouping keeps the individual rig targets, excluding hosts, hidden faces and other sides of a card', () => {
  const a = { uid: 'iYqiyUwnMWTIqI', id: 'daily_casts' }
  const spare = { uid: 'g5ibMmY0Gkawvg', id: 'telework_contract' }
  const b = { uid: 'RbKZJrJRmEN_Nz', id: 'daily_casts' }
  const rig = samples.view('grouping-keeps-the-individual-rig/rig').rig
  const row = groupByFirst(rig, copyKey)
  assert.deepEqual(row.map(g => [g.item.uid, g.index, g.size]), [
    [a.uid, 0, 2], [b.uid, 1, 2], [spare.uid, 0, 1],
  ])
  assert.deepEqual(rig.map(f => f.uid), [a.uid, spare.uid, b.uid])
  const f = rig[0]
  assert.equal(copyKey({ ...f, hosted: [{ uid: 'child' }] }), undefined)
  assert.equal(copyKey({ ...f, facedown: true }), undefined)
  assert.equal(copyKey({ uid: f.uid }), undefined)
  assert.notEqual(copyKey({ ...f, face: 1 }), copyKey(f))
})

test('Local layouts preserve copy identity, separate modes and never reveal facedown types', () => {
  const rig = [
    { id: 'leech', uid: 'support' },
    { id: 'daily_casts', uid: 'cash1' },
    { id: 'cleaver', uid: 'breaker' },
    { id: 'daily_casts', uid: 'cash2' },
    { id: 'hantu', uid: 'known', facedown: true },
    { uid: 'unknown' },
  ]
  const ids = (grouped: boolean, order: RigOrder) =>
    rigSections(rig, grouped, order).map(([type, cards]) => [type, cards.map(f => f.uid)])
  assert.deepEqual(ids(true, {}), [
    ['program', ['breaker', 'support']], ['resource', ['cash1', 'cash2']], ['facedown', ['known', 'unknown']],
  ])
  const stacks = copyGroups(rig, copyKey).map(stack => stack.map(f => f.uid))
  const all = moveRig([stacks.flat()], stacks[1], 0, 0)![0]
  const order = { all, program: ['support', 'removed', 'breaker'] }
  assert.deepEqual(ids(false, order), [['all', ['cash1', 'cash2', 'support', 'breaker', 'known', 'unknown']]])
  assert.deepEqual(ids(true, order)[0], ['program', ['support', 'breaker']])
  assert.deepEqual(moveRig([stacks.flat()], stacks[0], 0, 4)?.[0], ['cash1', 'cash2', 'breaker', 'support', 'known', 'unknown'])
  assert.equal(moveRig([stacks.flat()], stacks[1], 0, 3), undefined)
  assert.equal(moveRig([stacks.flat()], stacks[0], 0, -1), undefined)
  const groupedRows = moveRig([all], ['support', 'breaker'], 1, 0)!
  assert.deepEqual(groupedRows, [['cash1', 'cash2', 'known', 'unknown'], ['support', 'breaker']])
  rig.push({ id: 'carmen', uid: 'new' })
  const rows = rigRows(rig, true, { groupedRows })
  assert.deepEqual(rows[1][0][1].map(f => f.uid), ['support', 'breaker', 'new'])
  assert.equal(rows[0][1][0], 'facedown')
  assert.deepEqual(moveRig(groupedRows, groupedRows[1], 0, 2), [all])
  assert.deepEqual(ids(true, order)[0], ['program', ['support', 'breaker', 'new']])
  assert.deepEqual(rig.map(f => f.uid), ['support', 'cash1', 'breaker', 'cash2', 'known', 'unknown', 'new'])
})
