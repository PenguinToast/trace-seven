/** Apply training-only playset exchanges to the varied half of a complete
 * manual schedule. Reject reordered, partial, custom or held-out inputs. */
import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { parseArgs } from 'node:util'
import { fullSchedule } from '../rust/policy_probe.ts'
import { matchups } from './decks.ts'
import { exchange } from './exchange.ts'

type Schedule = ReturnType<typeof fullSchedule>

export function treatment(input: Schedule, round: number, seed: string, name: string): Schedule {
  if (!name || !Number.isSafeInteger(round) || round < 0 ||
      JSON.stringify(input) !== JSON.stringify(fullSchedule(seed, 1, 0, round)))
    throw Error('Expected the original ordered Standard and varied registrations')
  const boundary = matchups('standard', round).length
  const varied = exchange(input.pairs.slice(boundary), name + '/' + round)
  return { ...input, pairs: [...input.pairs.slice(0, boundary), ...varied] }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: {
    workload: { type: 'string' }, seed: { type: 'string' }, name: { type: 'string' },
  } })
  if (!values.workload || !values.seed || !values.name) throw Error('Expected --workload, --seed and --name')
  const { rounds } = JSON.parse(readFileSync(values.workload, 'utf8'))
  if (!Array.isArray(rounds) || !rounds.length) throw Error('Missing training rounds')
  for (const [i, item] of rounds.entries()) {
    const text = (i ? ',' : '{"rounds":[') + JSON.stringify(treatment(item, i, values.seed, values.name))
    if (!process.stdout.write(text)) await once(process.stdout, 'drain')
  }
  process.stdout.write(']}\n')
}
