/** E1209. Read Runner decisions up to and including the target. A null
 * reply closes that job at the root. No root action or continuation runs. */
import { once } from 'node:events'
import { createInterface } from 'node:readline'
import { rollout } from './turn_rollout.ts'

type Packet = ReturnType<typeof rollout>['initial']

export function prefix(config: Parameters<typeof rollout>[0]) {
  if (config?.worlds !== 2 || !Array.isArray(config.jobs) || !config.jobs.length)
    throw Error('Expected a nonempty two-world prefix schedule')
  // The deal depends on job.index. Singleton sessions allow one live
  // slot to stop without replying to the original worker with a move pair.
  let slots = config.jobs.map((job, i) => {
    const run = rollout({ ...config, jobs: [job] })
    return { i, run, packet: run.initial }
  })

  function collect(): Packet {
    const batch: Packet['batch'] = [], results: Packet['results'] = []
    slots = slots.filter(({ i, packet: p }) => {
      const event = p.batch[0] ?? p.results[0]
      if (p.batch.length + p.results.length !== 1 || p.done !== !!p.results.length ||
          event.i !== 0 || event.branch !== 'live' || event.candidate !== -1 || event.world !== -1 ||
          (!p.done && p.batch[0].side !== 'runner')) throw Error('Unexpected prefix event')
      if (p.done) results.push({ ...p.results[0], i })
      else batch.push({ ...p.batch[0], i })
      return !p.done
    })
    return { batch, results, done: !slots.length }
  }

  const initial = collect()
  return { initial, step(answers: unknown) {
    if (!slots.length || !Array.isArray(answers) || answers.length !== slots.length)
      throw Error('Wrong prefix reply count')
    // Validate the complete batch before advancing any independent session.
    for (const [j, { packet }] of slots.entries()) {
      const f = packet.batch[0], a = answers[j]
      if (f.root ? a !== null : !Number.isSafeInteger(a) || a < 0 || a >= f.count)
        throw Error(f.root ? 'A root requires a null reply' : 'Illegal prefix action')
    }
    slots = slots.flatMap(({ i, run, packet }, j) =>
      packet.batch[0].root ? [] : [{ i, run, packet: run.step([answers[j]]) }])
    return collect()
  } }
}

if (import.meta.main) {
  let active: ReturnType<typeof prefix> | undefined
  const lines = createInterface({ input: process.stdin })
  try {
    for await (const line of lines) {
      const value = JSON.parse(line)
      const response = active ? active.step(value) : (active = prefix(value)).initial
      if (response.done) active = undefined
      if (!process.stdout.write(JSON.stringify(response) + '\n')) await once(process.stdout, 'drain')
    }
    if (active) throw Error('Prefix replay interrupted before the final response')
  } finally { lines.close() }
}
