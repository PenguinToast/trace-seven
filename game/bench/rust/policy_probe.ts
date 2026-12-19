/** Exercise whole, preselected games under the TS manual policy driver.
 * No policy selection depends on the Rust implementation or its coverage.
 * Expand bypassed Continue steps for rule-level comparison. This diagnostic
 * encodes every menu, including the forced ones, updating previous actions
 * on each step. Use audit.ts for the precise policy digest with bypass. */
import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { parseArgs } from 'node:util'
import { cards, validate, type Deck } from '../../catalog.ts'
import { matchups } from '../neural/decks.ts'
import { trace } from './oracle.ts'
import { POLICY_LIMIT, type PolicyProfile } from './tensor.ts'

type Schedule = PolicyProfile & { seed: string; games: number; parallel: number; pairs: [Deck, Deck][] }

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

export function* replay(work: Schedule, choices: number[][], deal?: number, prefixSteps?: number, listeners = false) {
  if (prefixSteps !== undefined &&
      (deal === undefined || !Number.isSafeInteger(prefixSteps) || prefixSteps < 1 || prefixSteps > POLICY_LIMIT))
    throw Error('A diagnostic prefix requires a single deal and a valid rule step count')
  const { seed, games, pairs } = work
  if (work.linked_choices !== undefined && work.linked_choices !== false)
    throw Error('Compact 11 requires pass bypass. Use tensor_probe.ts or audit.ts instead of expanded replay')
  if (work.structured_runs !== undefined && work.structured_runs !== false)
    throw Error('Compact 10 requires pass bypass. Use tensor_probe.ts or audit.ts instead of expanded replay')
  if ((work.current_links !== undefined && typeof work.current_links !== 'boolean') ||
      (work.current_links && !work.access_links)) throw Error('Current links require compact 8')
  if ((work.access_links !== undefined && typeof work.access_links !== 'boolean') ||
      (work.access_links && (!work.run_history || work.corp_text)))
    throw Error('Access links require run history without Corp text')
  if ((work.corp_text !== undefined && typeof work.corp_text !== 'boolean') || (work.corp_text && !work.run_history))
    throw Error('Corp text requires run history')
  if ((work.run_history !== undefined && typeof work.run_history !== 'boolean') ||
      (work.run_history && (work.captions !== true || work.subroutines !== true || work.live_ice !== true)))
    throw Error('Run history requires the full caption profile')
  if ((work.forced_passes !== undefined && typeof work.forced_passes !== 'boolean') ||
      !seed || !Number.isSafeInteger(games) || games <= 0 || pairs.length !== games ||
      !Array.isArray(choices) || choices.length !== games) throw Error('Expected one complete manual trace per registration pair')
  if ('ordinals' in work) throw Error('Use the original workload and complete choice array for replay')
  if (deal !== undefined && (!Number.isSafeInteger(deal) || deal < 0 || deal >= games))
    throw Error('Invalid replay deal')
  for (let index = deal ?? 0; index < (deal === undefined ? games : deal + 1); index++) {
    const actions = choices[index]
    if (!Array.isArray(actions) || !actions.length || actions.length > POLICY_LIMIT) throw Error('Invalid length for game ' + index)
    let i = 0, step = 0
    const options = { seed, index, mode: 'policy' as const, limit: prefixSteps ?? POLICY_LIMIT, tensors: true,
      liveIce: work.live_ice, subroutines: work.subroutines, captions: work.captions,
      runHistory: work.run_history, corpText: work.corp_text, accessLinks: work.access_links,
      currentLinks: work.current_links, listeners }
    for (const row of trace(pairs[index], options, view => {
      const current = step++
      if (work.forced_passes && current > 0 && view.actions.length === 1 && view.actions[0].kind === 'continue') return 0
      const a = actions[i++]
      if (!Number.isSafeInteger(a) || !view.actions[a]) throw Error('Missing or invalid action in game ' + index + ' at step ' + current)
      return a
    })) {
      if (row.type === 'end') {
        if (prefixSteps === undefined) {
          if (row.truncated || i !== actions.length) throw Error('Incomplete or extra choices for game ' + index)
        } else if (row.step !== prefixSteps) throw Error('The game ended before the requested diagnostic prefix')
      }
      yield row
    }
  }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: {
    seed: { type: 'string', default: 'policy-a' }, 'per-pool': { type: 'string' },
    shards: { type: 'string' }, shard: { type: 'string' },
    round: { type: 'string' }, rounds: { type: 'string' },
    workload: { type: 'string' }, choices: { type: 'string' }, deal: { type: 'string' },
    'prefix-steps': { type: 'string' }, listeners: { type: 'boolean' },
  } })
  if (values.listeners && (!values.workload || !values.choices))
    throw Error('Use --listeners only for offline --workload and --choices replay')
  if (values['prefix-steps'] !== undefined && values.deal === undefined) throw Error('Use --prefix-steps only with --deal')
  if (values.deal !== undefined && (!values.workload || !values.choices || !/^\d+$/.test(values.deal)))
    throw Error('Use --deal INDEX with --workload and --choices')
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
    for (const row of replay(work, choices, values.deal === undefined ? undefined : Number(values.deal),
      values['prefix-steps'] === undefined ? undefined : Number(values['prefix-steps']), values.listeners)) {
      if (!process.stdout.write(JSON.stringify(row) + '\n')) await once(process.stdout, 'drain')
    }
  } else if (values.workload || values.choices) {
    throw Error('Supply both --workload and --choices')
  } else console.log(JSON.stringify(schedule(values.seed, Number(values['per-pool'] ?? '48'))))
}
