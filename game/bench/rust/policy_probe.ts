/** Exercise whole, preselected games under the TS manual policy driver.
 * No policy selection depends on the Rust implementation or its coverage.
 * Use native.py --reference without --forced-passes for this comparison. */
import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { parseArgs } from 'node:util'
import { cards, validate, type Deck } from '../../catalog.ts'
import { matchups } from '../neural/decks.ts'
import { trace } from './oracle.ts'

type Schedule = { seed: string; games: number; parallel: number; pairs: [Deck, Deck][]; forced_passes?: boolean; live_ice?: boolean; subroutines?: boolean; captions?: boolean }

export function schedule(seed: string, perPool: number): Schedule {
  if (!seed || !Number.isSafeInteger(perPool) || perPool < 1) throw Error('Invalid policy schedule')
  const pairs: Schedule['pairs'] = []
  for (const pool of ['standard', 'varied'] as const) {
    for (let round = 0, need = perPool; need > 0; round++) {
      const group = matchups(pool, round).slice(0, need)
      if (!group.length) throw Error('Empty policy pool')
      pairs.push(...group)
      need -= group.length
    }
  }
  return { seed, games: pairs.length, parallel: Math.min(128, pairs.length), pairs }
}

/** Interleave the two registration pools across memory-bounded batches.
 * An explicit round rotates opponents and gets its own chance stream.
 * Omit the round to reproduce the original deals, including their seeds. */
export function fullSchedule(seed: string, shards: number, shard: number, round?: number): Schedule {
  const all = [...matchups('standard', round), ...matchups('varied', round)]
  if (!seed || !Number.isSafeInteger(shards) || shards < 1 || shards > all.length ||
      !Number.isSafeInteger(shard) || shard < 0 || shard >= shards) throw Error('Invalid registration shard')
  if (round !== undefined) {
    const seen = new Set<string>()
    for (const deck of new Set(all.flat())) {
      const errors = validate(deck)
      if (errors.length) throw Error(deck.name + ': ' + errors.join(', '))
      seen.add(deck.identity)
      for (const id of Object.keys(deck.cards)) seen.add(id)
    }
    for (const id of Object.keys(cards)) if (!seen.has(id)) throw Error('Missing registration for ' + id)
    seed += '/' + round
  }
  const pairs = all.filter((_, i) => i % shards === shard)
  return { seed: seed + '/' + shard, games: pairs.length, parallel: Math.min(128, pairs.length), pairs }
}

export function* replay(work: Schedule, choices: number[][]) {
  const { seed, games, pairs } = work
  if (work.forced_passes || !seed || !Number.isSafeInteger(games) || games <= 0 || pairs.length !== games ||
      !Array.isArray(choices) || choices.length !== games) throw Error('Expected one complete manual trace per registration pair')
  for (let index = 0; index < games; index++) {
    const actions = choices[index]
    if (!Array.isArray(actions) || !actions.length || actions.length > 6000) throw Error('Invalid length for game ' + index)
    let i = 0
    const options = { seed, index, mode: 'policy' as const, limit: 6000, tensors: true, liveIce: work.live_ice, subroutines: work.subroutines, captions: work.captions }
    for (const row of trace(pairs[index], options, view => {
      const a = actions[i++]
      if (!Number.isSafeInteger(a) || !view.actions[a]) throw Error('Missing or invalid action in game ' + index + ' at step ' + (i - 1))
      return a
    })) {
      if (row.type === 'end' && (row.truncated || i !== actions.length)) throw Error('Incomplete or extra choices for game ' + index)
      yield row
    }
  }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: {
    seed: { type: 'string', default: 'policy-a' }, 'per-pool': { type: 'string' },
    shards: { type: 'string' }, shard: { type: 'string' },
    round: { type: 'string' }, rounds: { type: 'string' },
    workload: { type: 'string' }, choices: { type: 'string' },
  } })
  if (values.shards !== undefined || values.shard !== undefined || values.round !== undefined || values.rounds !== undefined) {
    if (values.workload || values.choices || values['per-pool'] !== undefined)
      throw Error('Use shards only for a full registration schedule')
    if (values.rounds !== undefined) {
      const rounds = Number(values.rounds)
      if (values.round !== undefined || values.shards !== '1' || values.shard !== '0' ||
          !Number.isSafeInteger(rounds) || rounds < 1 || !values.seed)
        throw Error('Use --rounds with a positive count, --shards 1 --shard 0 and no --round')
      // Stream the manifest so long training series need only one round in memory.
      for (let i = 0; i < rounds; i++) {
        const text = (i ? ',' : '{"rounds":[') + JSON.stringify(fullSchedule(values.seed, 1, 0, i))
        if (!process.stdout.write(text)) await once(process.stdout, 'drain')
      }
      process.stdout.write(']}\n')
    } else {
      const whole = values.shards === undefined && values.shard === undefined
      const round = values.round === undefined ? undefined : Number(values.round)
      if (values.round?.trim() === '') throw Error('Expected a nonnegative round')
      console.log(JSON.stringify(fullSchedule(values.seed, whole ? 1 : Number(values.shards), whole ? 0 : Number(values.shard), round)))
    }
  } else if (values.workload && values.choices) {
    const work = JSON.parse(readFileSync(values.workload, 'utf8'))
    const choices = JSON.parse(readFileSync(values.choices, 'utf8'))
    for (const row of replay(work, choices)) {
      if (!process.stdout.write(JSON.stringify(row) + '\n')) await once(process.stdout, 'drain')
    }
  } else if (values.workload || values.choices) {
    throw Error('Supply both --workload and --choices')
  } else console.log(JSON.stringify(schedule(values.seed, Number(values['per-pool'] ?? '48'))))
}
