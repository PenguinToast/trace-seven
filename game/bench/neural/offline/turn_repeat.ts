/** E1206. Keep the original deals and real prefixes. Only the post-root
 * engine and policy streams vary across replicas. Forecasts are already
 * sealed elsewhere and must never see these actual outcomes. */
import { once } from 'node:events'
import { createInterface } from 'node:readline'
import { rollout } from './turn_rollout.ts'

export function repeat(config: Parameters<typeof rollout>[0] & { replica: number }) {
  if (config?.worlds !== 2 || !Number.isSafeInteger(config.replica) || config.replica < 0 || config.replica > 3)
    throw Error('Expected the original two-world schedule and a replica from 0 to 3')
  const session = rollout(config, false, config.replica)
  return { initial: session.initial, step(answers: unknown) {
    if (Array.isArray(answers) && answers.some(a => Array.isArray(a) && a.length !== 2))
      throw Error('Expected two root actions')
    return session.step(answers)
  } }
}

if (import.meta.main) {
  let active: ReturnType<typeof repeat> | undefined
  const lines = createInterface({ input: process.stdin })
  try {
    for await (const line of lines) {
      const value = JSON.parse(line)
      const response = active ? active.step(value) : (active = repeat(value)).initial
      if (response.done) active = undefined
      if (!process.stdout.write(JSON.stringify(response) + '\n')) await once(process.stdout, 'drain')
    }
    if (active) throw Error('Turn repeat interrupted before the final response')
  } finally { lines.close() }
}
