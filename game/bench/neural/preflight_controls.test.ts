import assert from 'node:assert/strict'
import test from 'node:test'
import { preflight } from './preflight_controls.ts'
import { play, setup } from './sim.ts'

const args = ['--deals', 'preflight-example-development', '--games', '1']

test('the development panel has five unique scripted controls and reports no outcomes', () => {
  const jobs: string[] = []
  const result = preflight(args, { setup, play(start, job, cap) {
    assert.equal(cap, 3000)
    const context = start(job.index)
    assert.equal(context.deal, 'preflight-example-development/0')
    assert.equal(context.selective, true)
    jobs.push(job.corp + '/' + job.runner)
    return play(() => context, job, cap)
  } })
  assert.deepEqual(jobs, ['hard/guarded', 'guarded/hard', 'hard/medium', 'medium/hard', 'hard/hard'])
  assert.deepEqual(result, { checked: 5, issues: [] })
})

test('manual caps and interrupted moves are reported separately without skipping later controls', () => {
  const report = preflight([...args, '--manual'], {
    setup(config) {
      assert.equal(config.manual, true)
      assert.equal(config.selective, false)
      assert.equal(config.maxSteps, 6000)
      const start = setup(config)
      return index => {
        const context = start(index)
        context.game.apply = () => undefined
        return context
      }
    },
    *play(start, job, limit) {
      const { game } = start(job.index)
      game.turn = 80
      const failed = job.corp === 'guarded'
      const steps = failed ? 2 : limit
      for (let i = 0; i < steps; i++) game.apply('corp', '')
      if (failed) throw Error('sensitive game state')
      // A natural finish on the final allowed step still passes.
      return { corp: '', runner: '', lists: [], steps, ...(job.runner === 'guarded'
        ? { step_cap: limit, turns: game.turn } : { winner: 'runner' as const, reason: 'points' }) }
    },
  })
  assert.deepEqual(report, { checked: 5, issues: [
    { index: 0, corp: 'hard', runner: 'guarded', turns: 80, steps: 6000, issue: 'timeout' },
    { index: 0, corp: 'guarded', runner: 'hard', turns: 80, steps: 2, issue: 'error' },
  ] })
})

test('requires an explicit prefix and positive count on the development field', () => {
  for (const invalid of [[], ['--deals', ' '], ['--deals', 'x', '--games', '0'], [...args, '--confirm']])
    assert.throws(() => preflight(invalid))
})
