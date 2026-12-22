import assert from 'node:assert/strict'
import test from 'node:test'
import { encounterBranch } from '../../ui/table/runRoute.ts'
import { fixture, next, play, rez, run } from '../rulings/rigCases.ts'

test('Konjin leaves the marker at R&D and returns there only when the encounter resumes', () => {
  const g = fixture()
  const konjin = rez(g, 'konjin', 'rd'), whitespace = rez(g, 'whitespace', 'hq')
  run(g, konjin)
  const seats = ['corp', 'runner'] as const
  const frames = seats.map(side => [g.project(side)])
  const capture = () => seats.forEach((side, i) => frames[i].push(g.project(side)))
  play(g.encounterIce(konjin), d => {
    capture()
    return d.options[0]?.pickPurpose === 'psiBid' ? Number(d.side === 'runner') : next(d)
  })
  capture()
  for (const views of frames) {
    const branches = views.slice(1).map((v, i) => encounterBranch(views[i], v)).filter(Boolean)
    assert.deepEqual(branches, [
      { direction: 'out', ice: whitespace.uid }, { direction: 'back', ice: whitespace.uid },
    ])
    const forced = views.find(v => v.run?.ice === whitespace.uid)!
    const resumed = views.at(-1)!
    for (const update of [{ phase: 'run-end' }, { traversal: null }, { server: 'archives' }])
      assert.equal(encounterBranch(forced, { ...resumed, run: { ...resumed.run!, ...update } }), undefined)
  }
})

test('An encounter during a breach can show a temporary copy but never trace it into a hidden pile', () => {
  const servers = [{ id: 'rd', label: 'R&D', root: [], ice: [] }]
  const run = { server: 'rd', position: 0, phase: 'access', traversal: { reached: true, iceAhead: 0 } }
  const access = { servers, run }
  const temporaryIce = { uid: 'public-portrait', id: 'archangel', rezzed: true }
  const forced = { servers, run: { ...run, phase: 'encounter-ice', ice: temporaryIce.uid, temporaryIce } }
  assert.deepEqual(encounterBranch(access, forced), { direction: 'out', ice: temporaryIce.uid })
  assert.deepEqual(encounterBranch(forced, access), { direction: 'back', ice: undefined })
  assert.equal(encounterBranch(access, { ...forced, run: { ...forced.run, temporaryIce: undefined } }), undefined)
})

test('Reencountering the ice just passed branches behind the marker without changing copies', () => {
  const g = fixture(), ice = rez(g, 'whitespace')
  const r = run(g, ice)
  r.phase = 'movement'
  r.pastIce = { uid: ice.uid, bypassed: false }
  const past = g.project('runner')
  r.phase = 'encounter-ice'
  const forced = g.project('runner')
  assert.deepEqual(encounterBranch(past, forced), { direction: 'out', ice: ice.uid })
  assert.deepEqual(encounterBranch(forced, past), { direction: 'back', ice: ice.uid })
})
