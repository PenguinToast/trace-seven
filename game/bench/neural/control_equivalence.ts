/** Cross-revision trace check for scripted development controls.
 * Run under both source trees with identical Bun versions and compare JSON.
 * Never reads or populates a panel cache. Key and plan changes merit review
 * even when both traces finish with the same number of decisions.
 */
import { createHash } from 'node:crypto'
import { preflight } from './preflight_controls.ts'
import { play, setup } from './sim.ts'

const games: { index: number; corp: string; runner: string; steps: number; sha256: string }[] = []
const report = preflight(process.argv.slice(2), {
  setup,
  *play(start, job, limit) {
    const context = start(job.index)
    const hash = createHash('sha256')
    const apply = context.game.apply.bind(context.game)
    let steps = 0
    context.game.apply = (...args) => {
      hash.update(JSON.stringify(args) + '\n')
      steps++
      return apply(...args)
    }
    const result = yield* play(() => context, job, limit)
    hash.update(JSON.stringify([result.lists, result.steps, result.winner, result.reason]))
    games.push({ index: job.index, corp: job.corp, runner: job.runner, steps, sha256: hash.digest('hex') })
    return result
  },
})
console.log(JSON.stringify({ ...report, games }))
if (report.issues.length || games.length !== report.checked) process.exitCode = 1
