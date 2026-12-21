import assert from 'node:assert/strict'
import test from 'node:test'
import { play, setup } from '../sim.ts'
import { replan } from './turn_replan.ts'

const seed = 'turn-rollout-diagnostic'
const jobs = (['medium', 'guarded', 'hard'] as const).map((corp, index) => ({ index, corp, turn: index + 1 }))

test('Every replan keeps the real batch, observations and outcomes aligned with ordinary arena play', () => {
  const start = setup({ seed, pool: 'dev', version: 2, profiles: { net: 'manual-compact-9-pass' },
    manual: true, headless: true, games: jobs.length, parallel: jobs.length, workers: 1, shard: 0, maxSteps: 3000 })
  const refs = jobs.map(job => {
    const game = play(start, { ...job, runner: 'net' }, 3000)
    return { game, event: game.next() }
  })
  const session = replan({ seed, jobs, worlds: 2 })
  let message = session.initial
  const pending = new Set<number>(), expected = new Set<string>(), scored = new Set<number>()
  const clicks = jobs.map(() => [] as number[])
  let picks = 0, horizons = 0
  for (;;) {
    for (const r of message.results) {
      if (r.branch === 'sample') {
        assert.ok(pending.has(r.i))
        assert.ok(expected.delete([r.i, r.round, r.world, r.candidate].join('/')))
        assert.equal(r.kind, 'horizon')
        horizons++
      } else {
        assert.equal(pending.size, 0)
        const { event } = refs[r.i]
        assert.ok(event.done && r.kind === 'terminal')
        assert.deepEqual([r.winner, r.steps], [event.value.winner, event.value.steps])
        scored.add(r.i)
      }
    }
    if (message.done) break
    const first = message.batch[0]
    if (first.kind === 'decision' && first.branch === 'live') {
      assert.equal(pending.size, 0)
      assert.deepEqual(message.batch.map(f => f.i), jobs.map((_, i) => i).filter(i => !scored.has(i)))
    }
    const answers = message.batch.map(f => {
      const i = f.i, ref = refs[i]
      if (f.kind === 'pick') {
        assert.equal(first.kind, 'pick')
        assert.equal(expected.size, 0)
        assert.equal(f.round, clicks[i].length - 1)
        assert.ok(pending.delete(i))
        picks++
        // Execute a draw between planning positions, then play for credits.
        const move = f.round === 0 ? 1 : 0
        ref.event = ref.game.next(move)
        return move
      }
      assert.ok(first.kind === 'decision' && first.branch === f.branch)
      if (f.branch === 'sample') {
        assert.ok(pending.has(i) && !f.root)
        assert.ok(expected.has([i, f.round, f.world, f.candidate].join('/')))
        if (f.ownTurn !== 1) return 0
        assert.equal(f.turn, jobs[i].turn + 1)
        assert.ok(f.side === 'runner' && f.main)
        return null
      }
      assert.ok(!ref.event.done && 'row' in ref.event.value)
      assert.equal(f.row, ref.event.value.row.toString('base64'))
      if (f.root) {
        assert.equal(f.round, clicks[i].length)
        assert.equal(f.turn, jobs[i].turn)
        assert.deepEqual(f.kinds?.slice(0, 2), ['credit', 'draw'])
        assert.equal(f.kinds?.length, f.count)
        clicks[i].push(f.clicks!)
        if (i !== 1) {
          pending.add(i)
          for (const w of [0, 1]) for (const a of [0, 1]) expected.add([i, f.round, w, a].join('/'))
          return [0, 1]
        }
      }
      ref.event = ref.game.next(0)
      return 0
    })
    message = session.step(answers)
  }
  assert.deepEqual(clicks, jobs.map(() => [4, 3, 2, 1]))
  assert.equal(picks, 8)
  assert.equal(horizons, 4 * picks)
  assert.equal(scored.size, jobs.length)
  assert.throws(() => session.step([]), /reply count/)
})

test('Later hidden rollouts are independent of candidate order and skipped earlier searches', () => {
  function trace(searchFirst: boolean, moves: number[]) {
    const session = replan({ seed, worlds: 2, jobs: jobs.slice(0, 1) })
    let message = session.initial
    const paths: Record<string, string[]> = {}
    while (!message.done) {
      if (message.batch[0].kind === 'pick' && message.batch[0].round === 1) break
      message = session.step(message.batch.map(f => {
        if (f.kind === 'pick') return 1
        if (f.branch === 'live') return f.root ? f.round === 0 && !searchFirst ? 1 : moves : 0
        if (f.round === 1) {
          const key = f.candidate + '/' + f.world
          ;(paths[key] ??= []).push(f.row)
        }
        return f.ownTurn === 1 ? null : 0
      }))
    }
    assert.equal(Object.keys(paths).length, 4)
    return paths
  }
  assert.deepEqual(trace(true, [0, 1]), trace(false, [1, 0]))
})

test('Reject malformed comparisons and picks outside the pair, and preserve live games with no root', () => {
  const session = replan({ seed, worlds: 1, jobs: jobs.slice(0, 1) })
  let message = session.initial
  while (message.batch[0].kind === 'decision' && !message.batch[0].root) message = session.step([0])
  assert.throws(() => session.step([[1, 1]]), /distinct/)
  assert.throws(() => session.step([[1, 65536]]), /Illegal/)
  message = session.step([[0, 1]])
  while (message.batch[0].kind !== 'pick')
    message = session.step(message.batch.map(f => f.kind === 'decision' && f.ownTurn === 1 ? null : 0))
  assert.throws(() => session.step([2]), /compared/)
  const capped = replan({ seed, worlds: 1, limit: 1, jobs: jobs.slice(0, 1) })
  assert.deepEqual(capped.initial, { done: true, batch: [], results: [
    { i: 0, branch: 'live', world: -1, candidate: -1, kind: 'invalid', reason: 'step-limit', steps: 1 },
  ] })
})
