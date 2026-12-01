import assert from 'node:assert/strict'
import test from 'node:test'
import { copyKey, groupByFirst, remoteGroups } from '../../ui/table/duplicateGroups.ts'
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
