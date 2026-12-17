/** CPU diagnostic only. The point ledger travels in the terminal result.
 * The standard simulator constructs each deal and encodes both private views.
 */
import { createInterface } from 'node:readline'
import { play, setup } from './sim.ts'
import { writeReply } from './wire.ts'

type Job = Parameters<typeof play>[1]
type Config = Parameters<typeof setup>[0] & { jobs: Job[]; frozen?: 'corp' | 'runner' }

function track(start: ReturnType<typeof setup>, job: Job, limit: number) {
  const context = start(job.index)
  const { game, deal } = context
  const points: [number, number, number][] = []
  const snapshot = () => {
    const before = points.at(-1), c = game.corp.points, r = game.runner.points
    if (c !== (before?.[1] ?? 0) || r !== (before?.[2] ?? 0)) points.push([game.turn, c, r])
  }
  snapshot()
  // A single reply may score, win, or cross a turn boundary. Observe the
  // rules engine's actual recomputations, including its terminal exception.
  const check = game.check.bind(game)
  game.check = scored => {
    try { check(scored) } finally { snapshot() }
  }
  const moves = play(() => context, job, limit)
  return { moves, game, deal, points }
}

async function serve(config: Config, lines: AsyncIterator<string>) {
  const { jobs, seed, maxSteps, frozen = 'corp' } = config
  if (!seed || config.pool !== 'varied' || !config.binary || config.version !== 2 ||
    !config.registrationPrefix || !jobs.length || jobs.length % 2 || config.parallel !== jobs.length ||
    maxSteps !== 6000 || (frozen !== 'corp' && frozen !== 'runner') ||
    jobs.some(({ index, corp, runner, practice }, i) =>
      !Number.isSafeInteger(index) || index < 0 || index !== jobs[i ^ 1].index || practice ||
      corp !== (frozen === 'corp' ? 'past' : 'net') || runner !== (frozen === 'runner' ? 'past' : 'net')))
    throw Error('Expected matched training deals')
  const start = setup({ seed, pool: 'varied', games: jobs.length, maxSteps, shard: 0, workers: 1,
    parallel: jobs.length, version: 2, selective: true, headless: true, binary: true, registrationPrefix: true })
  const running = new Map(jobs.map((job, i) => [i, track(start, job, maxSteps)] as const))
  let answers: number[] = []
  while (running.size) {
    const batch = [], results = []
    let at = 0
    for (const [i, { moves, game, deal, points }] of running) {
      const result = moves.next(answers[at++])
      if (result.done) {
        results.push({ ...result.value, i, deal, ledger: points, turn: game.turn,
          final: [game.corp.points, game.runner.points] })
        running.delete(i)
      } else batch.push({ i, ...result.value })
    }
    writeReply(true, batch, results, true)
    if (batch.length) {
      const reply = await lines.next()
      if (reply.done) throw Error('Missing choices')
      answers = JSON.parse(reply.value)
      if (answers.length !== batch.length) throw Error('Incomplete choices')
    }
  }
}

if (import.meta.main) {
  const input = createInterface({ input: process.stdin })
  try {
    const lines = input[Symbol.asyncIterator]()
    for (;;) {
      const command = await lines.next()
      if (command.done) break
      const config = JSON.parse(command.value)
      await serve(config, lines)
      if (!config.persistent) break
    }
  } finally { input.close() }
}
