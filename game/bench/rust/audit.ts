/** Replay a transcript with the TypeScript referee. The caller must check the
 * digest, deal, step/pass counts and terminal result before accepting a game.
 * A request with complete=false is diagnostic only, even at a terminal. */
import { createHash } from 'node:crypto'
import { readFileSync, readSync, writeFileSync } from 'node:fs'
import { endianness } from 'node:os'
import { StringDecoder } from 'node:string_decoder'
import { type Deck, validate } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { canPair } from '../../lists.ts'
import type { Side, View } from '../../types.ts'
import { observation, forcedPasses, words } from './tensor.ts'

export type Workload = {
  seed: string
  games: number
  pairs: [Deck, Deck][]
  forced_passes?: boolean
  live_ice?: boolean
  subroutines?: boolean
  captions?: boolean
}

export type Request = { deal: number; choices: number[]; complete: boolean }

const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
const bigEndian = endianness() === 'BE'
const limit = 6000

/** Check the registrations once per worker, then replay each global deal
 * independently. No batches, seeds or referee state enter the policy bytes. */
export function auditor(spec: Workload) {
  if (!spec || typeof spec.seed !== 'string' || !spec.seed ||
      !Number.isSafeInteger(spec.games) || spec.games < 1 || spec.games > 0xffffffff ||
      !Array.isArray(spec.pairs) || !spec.pairs.length ||
      (spec.live_ice !== undefined && typeof spec.live_ice !== 'boolean') ||
      (spec.captions !== undefined && typeof spec.captions !== 'boolean') || (spec.captions && !spec.subroutines) ||
      (spec.subroutines !== undefined && typeof spec.subroutines !== 'boolean') || (spec.subroutines && !spec.live_ice) ||
      (spec.forced_passes !== undefined && typeof spec.forced_passes !== 'boolean'))
    throw Error('Invalid audit workload')
  for (const pair of spec.pairs) {
    if (!Array.isArray(pair) || pair.length !== 2 ||
        pair[0]?.side !== 'corp' || pair[1]?.side !== 'runner' ||
        !canPair(pair[0], pair[1]) || validate(pair[0]).length || validate(pair[1]).length)
      throw Error('Invalid audit registration pair')
  }

  return ({ deal, choices, complete }: Request) => {
    if (!Number.isSafeInteger(deal) || deal < 0 || deal >= spec.games) throw Error('Invalid audit deal')
    if (typeof complete !== 'boolean' || !Array.isArray(choices) || choices.length > limit)
      throw Error('Invalid audit transcript for deal ' + deal)
    const [corp, runner] = spec.pairs[deal % spec.pairs.length]
    const game = new Match(spec.seed + '/' + deal, corp, runner, undefined, undefined, false,
      corp.format === runner.format ? corp.format : undefined, timing, 'headless')
    const previous: Partial<Record<Side, number[]>> = {}
    const hash = createHash('sha256')
    const word = Buffer.allocUnsafe(4)
    let steps = 0, passes = 0, view: View | undefined
    for (const choice of choices) {
      if (game.winner) throw Error('Extra choice after terminal for deal ' + deal)
      if (steps >= limit) throw Error('Audit step limit for deal ' + deal)
      const side = game.actingSeat, v = view ?? game.project(side)
      if (!Number.isSafeInteger(choice) || choice < 0 || choice >= v.actions.length)
        throw Error('Invalid audit choice for deal ' + deal + ' at step ' + steps)
      const row = observation(v, side === 'corp' ? runner.cards : corp.cards, previous[side], spec.live_ice, spec.subroutines, spec.captions)
      const packed = words(row)
      const bytes = Buffer.from(packed.buffer, packed.byteOffset, packed.byteLength)
      word.writeUInt32LE(bytes.length)
      hash.update(word)
      hash.update(bigEndian ? bytes.swap16() : bytes)
      word.writeUInt32LE(choice)
      hash.update(word)
      previous[side] = row.actions[choice]
      game.apply(side, v.actions[choice].key)
      steps++
      if (spec.forced_passes) {
        const next = forcedPasses(game, steps)
        steps += next.passes
        passes += next.passes
        view = next.view
      }
    }
    if (complete && !game.winner) throw Error('Incomplete audit game ' + deal)
    return { deal, digest: hash.digest('hex'), steps, passes, winner: game.winner ?? null }
  }
}

if (import.meta.main) {
  if (process.argv.length !== 3) throw Error('Expected audit.ts WORKLOAD.json')
  const check = auditor(JSON.parse(readFileSync(process.argv[2], 'utf8').replace(/^\uFEFF/, '')))
  const answer = (line: string) => writeFileSync(1, JSON.stringify(check(JSON.parse(line))) + '\n')
  const decoder = new StringDecoder('utf8')
  const chunk = Buffer.allocUnsafe(65536)
  let rest = ''
  for (;;) {
    const n = readSync(0, chunk, 0, chunk.length, null)
    if (!n) break
    const lines = (rest + decoder.write(chunk.subarray(0, n))).split('\n')
    rest = lines.pop()!
    for (const line of lines) answer(line)
  }
  rest += decoder.end()
  if (rest) answer(rest)
}
