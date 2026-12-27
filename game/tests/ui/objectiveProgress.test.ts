import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import type { Job } from '../../heist/model.ts'
import type { View } from '../../types.ts'
import { objectiveAdvance, raidRoute } from '../../ui/table/objectiveProgress.ts'

const samples = examples('objectiveProgress')

function raid(job: Job) {
  const base = samples.view('raid/base')
  return (progress: number, ...targets: string[]): View => ({
    ...base, heist: { job, progress, targets, pushing: false, bonus: false, intel: [] },
  })
}

test('Skyhook hands off both ways, once per breach, never on reset or payout', () => {
  const skyhook = raid('skyhook')
  const first = skyhook(0, 'rd'), middle = skyhook(1, 'hq'), last = skyhook(2, 'rd')
  first.run = { server: 'hq', phase: 'access', position: 0,
    replacement: { server: 'hq', target: 'rd', source: { id: 'beatriz_friere_gonzalez', uid: 'tool' } } }
  assert.deepEqual(objectiveAdvance(first, middle), { from: 'rd', to: 'hq' })
  assert.deepEqual(objectiveAdvance(middle, last), { from: 'hq', to: 'rd' })
  assert.equal(objectiveAdvance(first, last), undefined)
  assert.equal(objectiveAdvance(middle, first), undefined)
  assert.equal(objectiveAdvance(middle, skyhook(1, 'hq')), undefined)
  assert.equal(raidRoute(skyhook(3)), undefined)
  const relay = raid('relay')
  assert.equal(raidRoute(relay(0, 'rd', 'hq')), undefined)
  assert.equal(objectiveAdvance(relay(0, 'hq', 'rd'), relay(1, 'rd')), undefined)
})

test('Sluice follows the actual breach and never guesses between two remotes', () => {
  const sluice = raid('sluice')
  const a = sluice(0, 'remote1', 'remote2'), b = sluice(1, 'archives')
  assert.equal(objectiveAdvance(a, sluice(0, 'remote2')), undefined)
  assert.deepEqual(objectiveAdvance(a, b), { from: undefined, to: 'archives' })
  a.run = { server: 'remote2', phase: 'access', position: 0 }
  assert.deepEqual(objectiveAdvance(a, b), { from: 'remote2', to: 'archives' })
  assert.equal(objectiveAdvance(a, { ...b, winner: 'runner' }), undefined)
})
