import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { encounterBranch } from '../../ui/table/runRoute.ts'

const samples = examples('runBranch')

test('Konjin leaves the marker at R&D and returns there only when the encounter resumes', () => {
  // Captures alternate Corp and Runner for each successive decision.
  for (const [i, side] of (['corp', 'runner'] as const).entries()) {
    const approach = samples.view('konjin-leaves-the-marker-and/frames', i)
    const whitespace = approach.servers.find(s => s.id === 'hq')!.ice[0]
    const views = [approach, ...Array.from({ length: 5 }, (_, step) =>
      samples.view('konjin-leaves-the-marker-and/capture', step * 2 + i))]
    assert.ok(views.every(v => v.side === side))
    const branches = views.slice(1).map((v, i) => encounterBranch(views[i], v)).filter(Boolean)
    assert.deepEqual(branches, [
      { direction: 'out', ice: whitespace.uid }, { direction: 'back', ice: whitespace.uid },
    ])
    const forced = views.find(v => v.run?.ice === whitespace.uid)!
    const resumed = views.at(-1)!
    assert.equal(resumed.run?.ice, approach.run?.ice)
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
  const past = samples.view('reencountering-the-ice-just-passed/past')
  const forced = samples.view('reencountering-the-ice-just-passed/forced')
  const ice = past.servers.find(s => s.id === 'hq')!.ice[0]
  assert.deepEqual(encounterBranch(past, forced), { direction: 'out', ice: ice.uid })
  assert.deepEqual(encounterBranch(forced, past), { direction: 'back', ice: ice.uid })
})
