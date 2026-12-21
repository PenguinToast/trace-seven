/** Replay the observed prefix, then only the two sampled worlds.
 * Python crosses future policy draws with those worlds and scores against
 * previously recorded outcomes. Actual continuations are never run here. */
import { once } from 'node:events'
import { createInterface } from 'node:readline'
import { rollout } from './turn_rollout.ts'

export function factor(config: Parameters<typeof rollout>[0]) {
  if (config?.worlds !== 2) throw Error('Expected the original two sampled worlds')
  const session = rollout(config, true)
  return { initial: session.initial, step(answers: unknown) {
    if (Array.isArray(answers) && answers.some(a => Array.isArray(a) && a.length !== 2))
      throw Error('Expected two root actions')
    return session.step(answers)
  } }
}

if (import.meta.main) {
  let active: ReturnType<typeof factor> | undefined
  const lines = createInterface({ input: process.stdin })
  try {
    for await (const line of lines) {
      const value = JSON.parse(line)
      const response = active ? active.step(value) : (active = factor(value)).initial
      if (response.done) active = undefined
      if (!process.stdout.write(JSON.stringify(response) + '\n')) await once(process.stdout, 'drain')
    }
    if (active) throw Error('Turn factor replay interrupted before the final response')
  } finally { lines.close() }
}
