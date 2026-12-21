import assert from 'node:assert/strict'
import test from 'node:test'
import { play, setup } from '../sim.ts'
import { rollout } from './turn_rollout.ts'

const seed = 'turn-rollout-diagnostic'
const jobs = (['medium', 'guarded', 'hard'] as const).map((corp, index) => ({ index, corp, turn: index + 1 }))
const alternatives = [2, 0, 1]

test('Original-deal Runner observations, menus and outcomes agree with the ordinary development arena', () => {
  const start = setup({ seed, pool: 'dev', version: 2, profiles: { net: 'manual-compact-9-pass' },
    manual: true, headless: true, games: jobs.length, parallel: jobs.length, workers: 1, shard: 0, maxSteps: 3000 })
  const refs = jobs.map(job => alternatives.map(candidate => {
    const game = play(start, { ...job, runner: 'net' }, 3000)
    return { candidate, game, event: game.next() }
  }))
  const session = rollout({ seed, jobs, worlds: 1 })
  const roots: number[] = [], scored = new Set<string>(), horizons = new Set<string>()
  let message = session.initial
  for (;;) {
    for (const r of message.results) {
      const key = r.i + '/' + r.candidate
      if (r.branch === 'sample') {
        assert.equal(r.kind, 'horizon')
        assert.ok(horizons.delete(key))
      } else {
        assert.equal(r.branch, 'actual')
        const event = refs[r.i].find(t => t.candidate === r.candidate)!.event
        assert.ok(r.kind === 'terminal' && event.done)
        assert.deepEqual([r.winner, r.steps], [event.value.winner, event.value.steps])
        assert.ok(!scored.has(key))
        scored.add(key)
      }
    }
    if (message.done) break
    const answers = message.batch.map(f => {
      if (f.branch === 'sample') {
        if (f.ownTurn !== 2) return 0
        assert.equal(f.turn, jobs[f.i].turn + 2)
        horizons.add(f.i + '/' + f.candidate)
        return null
      }
      assert.equal(f.side, 'runner')
      if (f.root) {
        assert.equal(f.branch, 'live')
        assert.equal(f.turn, jobs[f.i].turn)
        assert.equal(f.kinds?.length, f.count)
        assert.deepEqual(f.kinds!.slice(0, 3), ['credit', 'draw', 'play'])
        assert.ok(f.main)
        roots.push(f.i)
      }
      for (const ref of refs[f.i]) {
        if (f.branch === 'actual' && ref.candidate !== f.candidate) continue
        const { event } = ref
        assert.ok(!event.done && 'row' in event.value)
        assert.equal(f.row, event.value.row.toString('base64'))
        ref.event = ref.game.next(f.root ? ref.candidate : 0)
      }
      return f.root ? alternatives : 0
    })
    message = session.step(answers)
  }
  assert.deepEqual(roots.sort(), [0, 1, 2])
  assert.equal(scored.size, jobs.length * alternatives.length)
  assert.equal(horizons.size, 0)
  assert.throws(() => session.step([]), /reply count/)
})

test('The sampled policy paths are independent of root order and the actual continuation', () => {
  function trace(candidates: number[], different: boolean) {
    const session = rollout({ seed, worlds: 2, jobs: jobs.slice(0, 1) })
    let message = session.initial, changed = false
    const samples: Record<string, string[]> = {}
    while (!message.done) {
      const answers = message.batch.map(f => {
        if (f.root) return candidates
        if (f.branch === 'actual' && different && f.count > 1) {
          changed = true
          return 1
        }
        if (f.branch !== 'sample') return 0
        const key = f.candidate + '/' + f.world
        ;(samples[key] ??= []).push(f.row)
        return f.ownTurn === 2 ? null : 0
      })
      message = session.step(answers)
    }
    assert.equal(changed, different)
    assert.equal(Object.keys(samples).length, 4)
    return samples
  }
  assert.deepEqual(trace([0, 1], false), trace([1, 0], true))
})

test('Reject malformed root choices and retain games that never reach the designated turn', () => {
  const session = rollout({ seed, worlds: 1, jobs: jobs.slice(0, 1) })
  let message = session.initial
  while (!message.done && !message.batch[0].root) message = session.step([0])
  assert.ok(message.batch[0].root)
  assert.throws(() => session.step([[0, 0]]), /distinct/)
  assert.throws(() => session.step([[0, message.batch[0].count]]), /Illegal/)
  const capped = rollout({ seed, worlds: 1, limit: 1, jobs: jobs.slice(0, 1) })
  assert.deepEqual(capped.initial, { done: true, batch: [], results: [
    { i: 0, branch: 'live', world: -1, candidate: -1, kind: 'invalid', reason: 'step-limit', steps: 1 },
  ] })
})
