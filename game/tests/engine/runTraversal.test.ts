import assert from 'node:assert/strict'
import test from 'node:test'
import { add, exercise, fixture, install, live, scored } from '../rulings/corpRulingsHelpers.ts'

test('Passing ice, encountering it again and redirecting during that encounter preserve the actual run path', () => {
  const g = fixture()
  g.serial = 2
  g.active = 'runner'
  install(g, 'palisade', 'rd')
  const outer = live(g, 'tithe', 'rd')
  install(g, 'whitespace', 'archives')
  install(g, 'whitespace', 'archives')
  add(g, 'offworld_office', 'discard')
  scored(g, 'sisyphus_protocol')
  const redirect = scored(g, 'proprionegation', 1)
  g.manualWindows.runner = true

  const encounters: [string, number][] = []
  const gaps: number[] = []
  let reached = false
  exercise(g.makeRun('rd'), d => {
    const r = g.project('runner').run!
    assert.deepEqual(r.traversal, g.project('corp').run?.traversal)
    assert.ok(r.traversal)
    const { iceAhead } = r.traversal
    if (d.phase === 'access') {
      assert.equal(r.server, 'archives')
      assert.deepEqual(r.traversal, { iceAhead: 0, reached: true })
      reached = true
    } else assert.equal(r.traversal.reached, false)
    if (d.window === 'encounter-ice' && d.side === 'runner') {
      assert.equal(r.ice, outer.uid)
      encounters.push([r.server, iceAhead])
    }
    if (d.window === 'movement' || d.window === 'inward') gaps.push(iceAhead)
    const use = d.options.findIndex(o => o.mode === 'pay' ||
      (d.window === 'encounter-ice' && o.card === redirect.uid))
    return use >= 0 ? use : Math.max(0, d.options.findIndex(o => o.kind === 'continue'))
  })
  assert.deepEqual(encounters, [['rd', 2], ['rd', 1], ['archives', 2]])
  assert.deepEqual(gaps, [1, 1, 0])
  assert.ok(reached)
  assert.equal(g.project('runner').run, undefined)
})

test('A standalone breach or forced encounter outside a run has no traversal', () => {
  const g = fixture()
  const ice = live(g, 'tithe', 'rd')
  g.manualWindows.runner = true
  for (const flow of [g.breach('rd'), g.encounterIce(ice)]) {
    let decisions = 0
    exercise(flow, () => {
      decisions++
      for (const seat of ['corp', 'runner'] as const)
        assert.equal(g.project(seat).run?.traversal, null)
      return 0
    })
    assert.ok(decisions)
  }
})
