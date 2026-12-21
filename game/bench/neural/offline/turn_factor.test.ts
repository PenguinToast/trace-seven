import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import test from 'node:test'
import { Match } from '../../../engine.ts'
import { factor } from './turn_factor.ts'

const seed = 'turn-horizon-e1199-repeat-a'
const opponents = ['medium', 'guarded', 'hard'] as const

test('Live and sampled packet bytes match the original worker after removing actual slots', () => {
  const jobs = opponents.flatMap(corp => [{ index: 0, turn: 3, corp }, { index: 1, turn: 6, corp }])
  jobs.push({ index: 2, turn: 998, corp: 'medium' }) // No eligible root.
  const run = factor({ seed, worlds: 2, jobs, limit: 3000 })
  let p = run.initial, live = 0, sampled = 0
  const digest = createHash('sha256'), results = new Set<string>()
  for (;;) {
    digest.update(JSON.stringify(p) + '\n')
    for (const r of p.results) {
      if (r.i === 6) {
        assert.deepEqual(r, { i: 6, branch: 'live', candidate: -1, world: -1,
          kind: 'terminal', winner: 'corp', steps: 336 })
      } else assert.equal(r.branch, 'sample')
      const key = [r.i, r.candidate, r.world].join('/')
      assert.ok(!results.has(key))
      results.add(key)
    }
    assert.equal(p.done, !p.batch.length)
    if (p.done) break
    p = run.step(p.batch.map(f => {
      if (f.branch === 'sample') {
        sampled++
        return f.ownTurn === 2 ? null : 0
      }
      assert.equal(f.branch, 'live')
      live++
      return f.root ? [1, 0] : 0
    }))
  }
  assert.deepEqual([live, sampled, results.size], [163, 478, 25])
  for (let i = 0; i < 6; i++)
    for (const a of [0, 1])
      for (const w of [0, 1]) assert.ok(results.has([i, a, w].join('/')))
  // E1202 worker c293455c, original reply order, done when no retained slots remain.
  assert.equal(digest.digest('hex'), 'ce77fb021671a1aa87a831c175ab770592be6aa51985fe4d49cf2cb72423ce29')
})

test('A successful fork never advances the live game or repeats its prefix', () => {
  const jobs = [{ index: 0, turn: 3, corp: 'medium' as const }]
  assert.throws(() => factor({ seed, jobs, worlds: 1 }), /two sampled worlds/)
  const apply = Match.prototype.apply
  let frozen = false, steps = 0
  Match.prototype.apply = function (...args) {
    if (this['seed'] === seed + '/0') {
      assert.ok(!frozen, 'Unexpected real continuation or replay')
      steps++
    }
    return apply.call(this, ...args)
  }
  try {
    const run = factor({ seed, jobs, worlds: 2 })
    let p = run.initial
    while (!p.done && !p.batch[0].root) p = run.step([0])
    assert.ok(p.batch[0].root && steps > 0)
    assert.equal(steps, p.batch[0].steps)
    frozen = true
    assert.throws(() => run.step([[0, 1, 2]]), /two root actions/)
    assert.throws(() => run.step([[0, 0]]), /distinct/)
    p = run.step([[0, 1]])
    assert.equal(p.batch.length, 4)
    while (!p.done) p = run.step(p.batch.map(f => f.ownTurn === 2 ? null : 0))
    assert.throws(() => run.step([]), /reply count/)
  } finally { Match.prototype.apply = apply }
})
