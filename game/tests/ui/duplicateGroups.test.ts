import assert from 'node:assert/strict'
import test from 'node:test'
import { moveRig, rigRows, rigSections, type RigOrder } from '../../ui/table/rigOrder.ts'
import { copyKey, copyGroups, groupByFirst, remoteGroups } from '../../ui/table/duplicateGroups.ts'
import { fixture, put, rez } from '../rulings/rigCases.ts'

test('Only exposed matching remotes group, with the same neighbors from both seats', () => {
  const game = fixture()
  const a = rez(game, 'nico_campaign', 'new')
  const hidden = put(game, 'nico_campaign', 'new')
  const b = rez(game, 'nico_campaign', 'new')
  a.counters.credit = 3
  b.counters.credit = 9

  for (const seat of ['corp', 'runner'] as const) {
    const { servers } = game.project(seat)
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
    assert.ok(remoteGroups(servers, seat, true, [b.server!]).every(g => g.size === 1))
  }

  put(game, 'palisade', b.server)
  assert.ok(remoteGroups(game.project('corp').servers, 'corp', true).every(g => g.size === 1))
  const c = rez(game, 'nico_campaign', 'new')
  put(game, 'manegarm_skunkworks', c.server)
  assert.ok(remoteGroups(game.project('runner').servers, 'runner', true).every(g => g.size === 1))
})

test('Grouping keeps the individual rig targets, excluding hosts, hidden faces and other sides of a card', () => {
  const game = fixture()
  const a = put(game, 'daily_casts')
  const spare = put(game, 'telework_contract')
  const b = put(game, 'daily_casts')
  const rig = game.project('runner').rig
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
