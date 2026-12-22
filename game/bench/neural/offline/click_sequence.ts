/** E1517. Only the four Runner-view samples can follow the opening here.
 * The real game is played separately after the plans are sealed. */
import { once } from 'node:events'
import { createInterface } from 'node:readline'
import { rollout } from './turn_rollout.ts'

export function preview(config: Parameters<typeof rollout>[0]) {
  if (config?.worlds !== 4) throw Error('Expected four sampled worlds')
  const session = rollout(config, true)
  return { initial: session.initial, step(answers: unknown) {
    if (Array.isArray(answers) && answers.some(a => Array.isArray(a) && a.length !== 2))
      throw Error('Expected two root actions')
    return session.step(answers)
  } }
}

if (import.meta.main) {
  let active: ReturnType<typeof preview> | undefined
  const lines = createInterface({ input: process.stdin })
  try {
    for await (const line of lines) {
      const value = JSON.parse(line)
      const response = active ? active.step(value) : (active = preview(value)).initial
      if (response.done) active = undefined
      if (!process.stdout.write(JSON.stringify(response) + '\n')) await once(process.stdout, 'drain')
    }
    if (active) throw Error('Sequence preview interrupted before the final response')
  } finally { lines.close() }
}
