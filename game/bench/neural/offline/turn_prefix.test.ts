import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import test from 'node:test'
import { Match } from '../../../engine.ts'
import { prefix } from './turn_prefix.ts'

const opponents = ['medium', 'guarded', 'hard'] as const
const seed = 'turn-horizon-e1199-repeat-a'
const job = { index: 0, turn: 3, corp: 'medium' as const }

// Wire checksums from the original batched rollout with only live slots
// retained, replying zero before each root. Includes all row and menu bytes.
for (const [grid, rows, sha] of [
  ['a', 942, '83f2c46e6a8a74478cd9922ee7f2c2a988b0ee8298ee43c98ff96786ebbe5526'],
  ['b', 951, 'dec14311ca7a6bf3e4fea5fd3794e69bab4c2d7c4eab0c2be9cbd2533b03d8bd'],
] as const) {
  test('All 48 live slots match the original batch on grid ' + grid, { timeout: 30_000 }, () => {
    const jobs = Array.from({ length: 16 }, (_, index) => opponents.map(corp =>
      ({ index, corp, turn: [3, 6][(index + Number(grid === 'b')) % 2] }))).flat()
    const run = prefix({ seed: 'turn-horizon-e1199-repeat-' + grid, worlds: 2, jobs, limit: 3000 })
    const digest = createHash('sha256'), stopped = new Set<number>()
    let count = 0, p = run.initial
    for (;;) {
      digest.update(JSON.stringify(p) + '\n')
      assert.equal(p.results.length, 0)
      assert.equal(p.done, !p.batch.length)
      if (p.done) break
      count += p.batch.length
      p = run.step(p.batch.map(f => {
        assert.equal(f.branch, 'live')
        assert.equal(f.side, 'runner')
        assert.ok(!stopped.has(f.i))
        if (!f.root) return 0
        assert.equal(f.turn, jobs[f.i].turn)
        stopped.add(f.i)
        return null
      }))
    }
    assert.deepEqual([count, stopped.size], [rows, 48])
    assert.equal(digest.digest('hex'), sha)
  })
}

test('No engine step, replay or sampled branch can run after the target', () => {
  const run = prefix({ seed, worlds: 2, jobs: [job] })
  let p = run.initial
  while (!p.done && !p.batch[0].root) p = run.step([0])
  assert.equal(p.batch[0].steps, 93)
  const apply = Match.prototype.apply
  Match.prototype.apply = () => { throw Error('Unexpected engine step after root') }
  try {
    assert.throws(() => run.step([[0, 1]]), /null reply/)
    assert.throws(() => run.step([0]), /null reply/)
    assert.deepEqual(run.step([null]), { done: true, batch: [], results: [] })
    assert.throws(() => run.step([]), /reply count/)
  } finally { Match.prototype.apply = apply }
})

test('Pre-root terminal and capped games keep their global slot and no root result is invented', () => {
  const jobs = [job, { index: 2, turn: 998, corp: 'medium' as const }]
  const run = prefix({ seed, worlds: 2, jobs })
  let p = run.initial
  assert.throws(() => run.step([0]), /reply count/)
  assert.throws(() => run.step([0, null]), /Illegal/)
  assert.throws(() => run.step([0, p.batch[1].count]), /Illegal/)
  while (!p.done) p = run.step(p.batch.map(f => f.root ? null : 0))
  assert.deepEqual(p.results, [{ i: 1, branch: 'live', candidate: -1, world: -1,
    kind: 'terminal', winner: 'corp', steps: 336 }])
  const capped = prefix({ seed, worlds: 2, jobs, limit: 1 }).initial
  assert.deepEqual(capped, { batch: [], done: true, results: [0, 1].map(i => ({
    i, branch: 'live', candidate: -1, world: -1, kind: 'invalid', reason: 'step-limit', steps: 1,
  })) })
  assert.throws(() => prefix({ seed, worlds: 1, jobs }), /schedule/)
  assert.throws(() => prefix({ seed, worlds: 2, jobs: [] }), /schedule/)
})
