import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import test from 'node:test'
import { Match } from '../../../engine.ts'
import { POLICY_LIMIT } from '../../rust/tensor.ts'
import { repeat } from './turn_repeat.ts'

const seed = 'turn-horizon-e1199-repeat-a'
const opponents = ['medium', 'guarded', 'hard'] as const
const one = { seed, worlds: 2, jobs: [{ index: 0, turn: 3, corp: 'medium' as const }] }

test('Replica zero reproduces the original live and actual packets after dropping sampled slots', () => {
  const jobs = opponents.flatMap(corp => [{ index: 0, turn: 3, corp }, { index: 1, turn: 6, corp }])
  jobs.push({ index: 2, turn: 998, corp: 'medium' })
  const run = repeat({ seed, worlds: 2, jobs, limit: 3000, replica: 0 })
  const digest = createHash('sha256'), ends = new Set<string>()
  let p = run.initial, live = 0, actual = 0
  for (;;) {
    digest.update(JSON.stringify(p) + '\n')
    for (const r of p.results) {
      assert.equal(r.branch, r.i === 6 ? 'live' : 'actual')
      assert.equal(r.world, -1)
      const key = r.i + '/' + r.candidate
      assert.ok(!ends.has(key))
      ends.add(key)
    }
    assert.equal(p.done, !p.batch.length)
    if (p.done) break
    p = run.step(p.batch.map(f => {
      assert.equal(f.side, 'runner')
      if (f.branch === 'live') live++
      else {
        assert.equal(f.branch, 'actual')
        actual++
      }
      return f.root ? [1, 0] : 0
    }))
  }
  assert.deepEqual([live, actual, ends.size], [163, 625, 13])
  // Captured with the E1204 driver, before adding the replica option.
  assert.equal(digest.digest('hex'), 'c83332559db74409920d8f1aa4d8c62965286ffa1093d8f23934228d47dad5fe')
})

test('Both candidates keep identical real prefixes and use a common, disjoint chance range per replica', () => {
  const apply = Match.prototype.apply
  const steps = new WeakMap<Match, number>(), cursors: number[] = [], roots = new Set<string>()
  Match.prototype.apply = function (...args) {
    const n = steps.get(this) ?? 0
    if (n === 93) {
      assert.equal(this['seed'], seed + '/0')
      cursors.push(this['randomIndex'])
    }
    steps.set(this, n + 1)
    return apply.call(this, ...args)
  }
  try {
    for (const replica of [0, 1, 2, 3]) {
      const session = repeat({ ...one, limit: 94, replica })
      let p = session.initial
      const hash = createHash('sha256')
      while (!p.done) {
        assert.equal(p.batch.length, 1)
        const f = p.batch[0]
        hash.update(JSON.stringify(f))
        if (f.root) assert.equal(f.steps, 93)
        p = session.step([f.root ? [0, 1] : 0])
      }
      roots.add(hash.digest('hex'))
      assert.deepEqual(p.results.map(r => [r.branch, r.candidate, r.kind, r.steps]),
        [['actual', 0, 'invalid', 94], ['actual', 1, 'invalid', 94]])
    }
  } finally { Match.prototype.apply = apply }
  assert.equal(roots.size, 1)
  assert.equal(cursors.length, 8)
  for (const [i, n] of cursors.entries()) assert.equal(n, cursors[0] + Math.floor(i / 2) * 2 ** 32)
})

test('Repeats enforce two distinct moves, four replica IDs and independent censoring limits', () => {
  for (const replica of [-1, 1.5, 4, NaN])
    assert.throws(() => repeat({ ...one, replica }), /replica/)
  assert.throws(() => repeat({ ...one, replica: 0, worlds: 1 }), /two-world/)
  assert.throws(() => repeat({ ...one, replica: 1, limit: POLICY_LIMIT + 1 }), /schedule/)
  const early = repeat({ ...one, replica: 3, limit: 1 }).initial
  assert.ok(early.done && early.results[0].branch === 'live' && early.results[0].steps === 1)
  const session = repeat({ ...one, replica: 2, limit: POLICY_LIMIT })
  let p = session.initial
  while (!p.done && !p.batch[0].root) p = session.step([0])
  assert.ok(p.batch[0].root)
  assert.throws(() => session.step([[0, 1, 2]]), /two root actions/)
  assert.throws(() => session.step([[1, 1]]), /distinct/)
  assert.throws(() => session.step([[0, p.batch[0].count]]), /Illegal/)
})
