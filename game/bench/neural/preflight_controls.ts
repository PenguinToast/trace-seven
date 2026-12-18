/** Outcome-blind development check. Copy alongside the staged sim.ts to use
 * that revision. --deals is the literal panel prefix, including -development
 * when invoked for scale.py. Does not populate or substitute for a cache.
 */
import { parseArgs } from 'node:util'
import { play, setup } from './sim.ts'

// panel.py and train.compare: two seats against each scripted rival, one
// shared Hard mirror. Past controls require inference and stay in the panel.
const pairs = [
  ['hard', 'guarded'], ['guarded', 'hard'],
  ['hard', 'medium'], ['medium', 'hard'],
  ['hard', 'hard'],
] as const

export function preflight(args: string[], sim = { setup, play }) {
  const { values } = parseArgs({ args, options: {
    deals: { type: 'string' }, games: { type: 'string', default: '144' }, manual: { type: 'boolean' },
  } })
  const seed = values.deals, games = Number(values.games), manual = !!values.manual
  if (!seed?.trim() || !Number.isSafeInteger(games) || games < 1 || String(games) !== values.games)
    throw Error('Expected --deals PANEL_PREFIX [--games 144] [--manual]')
  const maxSteps = manual ? 6000 : 3000
  const start = sim.setup({ pool: 'dev', seed, games, version: 2, headless: true, binary: true,
    shard: 0, workers: 1, parallel: 1, selective: !manual, manual, maxSteps })
  const issues: { index: number; corp: string; runner: string; turns: number; steps: number;
    issue: 'timeout' | 'error' }[] = []
  let checked = 0
  for (let index = 0; index < games; index++) for (const [corp, runner] of pairs) {
    const job = { index, corp, runner }
    let game: ReturnType<typeof start>['game'] | undefined, steps = 0
    try {
      const context = start(index)
      game = context.game
      // A thrown rule/AI error has no terminal step count. Count completed
      // inputs on this disposable match without logging choices or outcomes.
      const apply = game.apply.bind(game)
      game.apply = (...args) => {
        const result = apply(...args)
        steps++
        return result
      }
      const result = sim.play(() => context, job, maxSteps).next()
      if (!result.done || result.value.steps !== steps) throw Error('Unexpected simulator response')
      if (!result.value.winner || !result.value.reason) {
        const capped = !result.value.winner && steps === maxSteps
        issues.push({ ...job, turns: game.turn, steps, issue: capped ? 'timeout' : 'error' })
      }
    } catch {
      issues.push({ ...job, turns: game?.turn ?? 0, steps, issue: 'error' })
    }
    checked++
  }
  return { checked, issues }
}

if (import.meta.main) {
  const report = preflight(process.argv.slice(2))
  console.log(JSON.stringify(report))
  if (report.issues.length) process.exitCode = 1
}
