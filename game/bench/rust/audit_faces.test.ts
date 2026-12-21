import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, put, run } from '../../tests/rulings/rigCases.ts'
import { compactBoard } from './audit_faces.ts'

test('the private referee never extends revealed hand handles beyond the current HQ breach', () => {
  const g = fixture()
  const one = add(g, 'nico_campaign'), two = add(g, 'hedge_fund'), three = add(g, 'sure_gamble')
  const r = run(g)
  r.flags['breaching:hq'] = g.flags['breach:hq'] = 1
  r.flags['seenHQ:' + one.uid] = 1
  for (const current of [true, false]) {
    if (!current) g.flags['breach:hq'] = 2
    for (const seat of ['corp', 'runner'] as const) {
      const lean = compactBoard(g, seat)
      const full = g.project(seat)
      for (const owner of ['corp', 'runner'] as const) {
        const ids = (p: typeof lean) => p[owner].hand.map(f => [f.uid, f.id])
        assert.deepEqual(ids(lean), ids(full))
      }
      if (seat === 'runner') {
        assert.deepEqual(lean.corp.hand.map(f => f.id), [undefined, current ? one.id : undefined])
        assert.equal(lean.corp.hand.some(f => f.uid === one.uid), current)
        assert.equal(lean.corp.hand.some(f => f.uid === two.uid), false)
      } else assert.equal(lean.runner.hand.some(f => f.uid === three.uid), false)
    }
  }
})

test('recognizing unrezzed ice does not reveal live strength or subroutines', () => {
  const g = fixture()
  const ice = put(g, 'bran_1_0', 'hq')
  const read = () => compactBoard(g, 'runner').servers.find(s => s.id === 'hq')!.ice[0]
  assert.deepEqual(read(), { uid: ice.uid })
  ice.marks.runnerSeen = 1
  assert.deepEqual(read(), { uid: ice.uid, seenId: ice.id })
  ice.rezzed = true
  const full = g.project('runner').servers.find(s => s.id === 'hq')!.ice[0]
  assert.equal(read().id, ice.id)
  assert.equal(read().strength, full.strength)
  assert.ok(full.subs?.length)
  assert.deepEqual(read().subs, full.subs)
})
