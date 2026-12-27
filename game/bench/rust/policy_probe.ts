/** Build reproducible paired registration schedules for offline runs. */
import { once } from 'node:events'
import { parseArgs } from 'node:util'
import { cards, catalogOnly, validate, type Deck } from '../../catalog.ts'
import { matchups } from '../neural/decks.ts'

type Schedule = { seed: string; games: number; parallel: number; pairs: [Deck, Deck][]; forced_passes?: boolean;
  live_ice?: boolean; subroutines?: boolean; captions?: boolean; run_history?: boolean; corp_text?: boolean }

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
    // The training pool includes fixed starter cards and Open NSG.
    // Historical and Reboot prints outside that pool cannot be registered.
    for (const c of Object.values(cards)) {
      if (!c.formats.includes('open') && (c.formats.length || catalogOnly(c))) continue
      if (!seen.has(c.id)) throw Error('Missing registration for ' + c.id)
    }
    seed += '/' + round
  }
  const pairs = all.filter((_, i) => i % shards === shard)
  return { seed: seed + '/' + shard, games: pairs.length, parallel: Math.min(128, pairs.length), pairs }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: {
    seed: { type: 'string', default: 'policy-a' }, 'per-pool': { type: 'string' },
    shards: { type: 'string' }, shard: { type: 'string' },
    round: { type: 'string' }, rounds: { type: 'string' },
  } })
  if (values.shards !== undefined || values.shard !== undefined || values.round !== undefined || values.rounds !== undefined) {
    if (values['per-pool'] !== undefined)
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
  } else console.log(JSON.stringify(schedule(values.seed, Number(values['per-pool'] ?? '48'))))
}
