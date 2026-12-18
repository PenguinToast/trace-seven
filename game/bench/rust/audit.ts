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
import { RunHistory, observation, forcedPasses, words, POLICY_LIMIT } from './tensor.ts'

export type Workload = {
  seed: string
  games: number
  pairs: [Deck, Deck][]
  forced_passes?: boolean
  live_ice?: boolean
  subroutines?: boolean
  captions?: boolean
  run_history?: boolean
  corp_text?: boolean
  access_links?: boolean
}

export type Request = { deal: number; choices: number[]; complete: boolean }

const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
const bigEndian = endianness() === 'BE'
const limit = POLICY_LIMIT

// Only disagreements between an otherwise valid transcript and the referee
// are recoverable. Bad input and engine exceptions must still stop the worker.
class TranscriptMismatch extends Error {
  step: number
  constructor(message: string, step: number) {
    super(message)
    this.step = step
  }
}

/** Check the registrations once per worker, then replay each global deal
 * independently. No batches, seeds or referee state enter the policy bytes. */
export function auditor(spec: Workload) {
  if (!spec || typeof spec.seed !== 'string' || !spec.seed ||
      !Number.isSafeInteger(spec.games) || spec.games < 1 || spec.games > 0xffffffff ||
      !Array.isArray(spec.pairs) || !spec.pairs.length ||
      (spec.live_ice !== undefined && typeof spec.live_ice !== 'boolean') ||
      (spec.access_links !== undefined && typeof spec.access_links !== 'boolean') ||
      (spec.access_links && (!spec.run_history || spec.corp_text)) ||
      (spec.corp_text !== undefined && typeof spec.corp_text !== 'boolean') || (spec.corp_text && !spec.run_history) ||
      (spec.run_history !== undefined && typeof spec.run_history !== 'boolean') || (spec.run_history && !spec.captions) ||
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
    const history = spec.run_history ? new RunHistory() : undefined
    const hash = createHash('sha256')
    const word = Buffer.allocUnsafe(4)
    let steps = 0, passes = 0, view: View | undefined
    for (const choice of choices) {
      if (game.winner) throw new TranscriptMismatch('Extra choice after terminal for deal ' + deal, steps)
      if (steps >= limit) throw Error('Audit step limit for deal ' + deal)
      const side = game.actingSeat, v = view ?? game.project(side)
      if (!Number.isSafeInteger(choice) || choice < 0) throw Error('Invalid audit choice for deal ' + deal)
      if (choice >= v.actions.length)
        throw new TranscriptMismatch('Invalid audit choice for deal ' + deal + ' at step ' + steps, steps)
      const row = observation(v, side === 'corp' ? runner.cards : corp.cards, previous[side],
        spec.live_ice, spec.subroutines, spec.captions, history, spec.corp_text, spec.access_links)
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
    if (complete && !game.winner) throw new TranscriptMismatch('Incomplete audit game ' + deal, steps)
    return { deal, digest: hash.digest('hex'), steps, passes, winner: game.winner ?? null }
  }
}

if (import.meta.main) {
  const report = process.argv.length === 4 && process.argv[3] === '--report-mismatch'
  if (!report && process.argv.length !== 3) throw Error('Expected audit.ts WORKLOAD.json|--persistent [--report-mismatch]')
  const persistent = process.argv[2] === '--persistent'
  const load = (raw: Buffer) => auditor(JSON.parse(raw.toString('utf8').replace(/^\uFEFF/, '')))
  const reply = (value: unknown) => writeFileSync(1, JSON.stringify(value) + '\n')
  let check = persistent ? undefined : load(readFileSync(process.argv[2]))
  let generation = 0, checked = 0
  const answer = (line: string) => {
    const request = JSON.parse(line)
    // Keep JIT-compiled code across rounds. No Match, history or schedule
    // may cross the boundary. Revalidate all lists on every load.
    if (persistent && 'workload' in request) {
      if (check || typeof request.workload !== 'string' || request.open !== generation + 1 ||
          Object.keys(request).length !== 2) throw Error('Invalid audit opening')
      const raw = readFileSync(request.workload)
      check = load(raw)
      checked = 0
      generation++
      return reply({ opened: generation, schedule: createHash('sha256').update(raw).digest('hex') })
    }
    if (!check) throw Error('Missing audit workload')
    if (persistent && 'seal' in request) {
      if (request.seal !== generation || Object.keys(request).length !== 1) throw Error('Invalid audit closing')
      check = undefined
      return reply({ sealed: generation, checked })
    }
    if (persistent && request.complete !== true) throw Error('Expected complete game')
    try {
      reply(check(request))
    } catch (error) {
      if (!(report && error instanceof TranscriptMismatch && request.complete === true)) throw error
      reply({ deal: request.deal, mismatch: error.step })
    }
    checked++
  }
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
  if (persistent && check) throw Error('Unsealed audit')
}
