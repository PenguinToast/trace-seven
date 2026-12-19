/** Replay a transcript with the TypeScript referee. The caller must check the
 * digest, deal, step/pass counts and terminal result before accepting a game.
 * A request with complete=false is diagnostic only, even at a terminal. */
import { createHash } from 'node:crypto'
import { readFileSync, readSync, writeFileSync } from 'node:fs'
import { endianness } from 'node:os'
import { isAbsolute } from 'node:path'
import { StringDecoder } from 'node:string_decoder'
import { type Deck, validate } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { canPair } from '../../lists.ts'
import type { Side, View } from '../../types.ts'
import { RunHistory, auditPacker, policyObservation, forcedPasses, words, POLICY_LIMIT, validProfile,
  type PolicyProfile } from './tensor.ts'

export type Workload = PolicyProfile & {
  seed: string
  games: number
  pairs: [Deck, Deck][]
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

// In-process benchmark controls only. A workload cannot request either:
// 'reference' uses the original policy observation, 'registrations' keeps
// the cached audit packer. Both project every sole Continue.
type AuditMode = 'audit' | 'reference' | 'registrations'

/** Check the registrations once per worker, then replay each global deal
 * independently. No batches, seeds or referee state enter the policy bytes. */
function prepare(spec: Workload, mode: AuditMode) {
  if (!spec || typeof spec.seed !== 'string' || !spec.seed ||
      !Number.isSafeInteger(spec.games) || spec.games < 1 || spec.games > 0xffffffff ||
      !Array.isArray(spec.pairs) || !spec.pairs.length ||
      !validProfile(spec) || (spec.forced_passes !== undefined && typeof spec.forced_passes !== 'boolean'))
    throw Error('Invalid audit workload')
  for (const pair of spec.pairs) {
    if (!Array.isArray(pair) || pair.length !== 2 ||
        pair[0]?.side !== 'corp' || pair[1]?.side !== 'runner' ||
        !canPair(pair[0], pair[1]) || validate(pair[0]).length || validate(pair[1]).length)
      throw Error('Invalid audit registration pair')
  }

  return (deal: number) => {
    const [corp, runner] = spec.pairs[deal % spec.pairs.length]
    const game = new Match(spec.seed + '/' + deal, corp, runner, undefined, undefined, false,
      corp.format === runner.format ? corp.format : undefined, timing, 'headless')
    const previous: Partial<Record<Side, number[]>> = {}
    const history = spec.run_history ? new RunHistory(spec.structured_runs) : undefined
    function packer(opponent: Deck['cards']) {
      if (mode !== 'reference') return auditPacker(opponent, spec, history)
      return (v: View, prior: readonly number[] | undefined, choice: number) => {
        const row = policyObservation(v, opponent, prior, spec, history)
        return { packed: words(row), selected: (row.historyActions ?? row.actions)[choice] }
      }
    }
    const project = { corp: packer(runner.cards), runner: packer(corp.cards) }
    const hash = createHash('sha256')
    const word = Buffer.allocUnsafe(4)
    let steps = 0, passes = 0, view: View | undefined
    function apply(choices: readonly number[]) {
      for (const choice of choices) {
        if (game.winner) throw new TranscriptMismatch('Extra choice after terminal for deal ' + deal, steps)
        if (steps >= limit) throw Error('Audit step limit for deal ' + deal)
        const side = game.actingSeat, v = view ?? game.project(side)
        if (!Number.isSafeInteger(choice) || choice < 0) throw Error('Invalid audit choice for deal ' + deal)
        if (choice >= v.actions.length)
          throw new TranscriptMismatch('Invalid audit choice for deal ' + deal + ' at step ' + steps, steps)
        const { packed, selected } = project[side](v, previous[side], choice)
        const bytes = Buffer.from(packed.buffer, packed.byteOffset, packed.byteLength)
        word.writeUInt32LE(bytes.length)
        hash.update(word)
        hash.update(bigEndian ? bytes.swap16() : bytes)
        word.writeUInt32LE(choice)
        hash.update(word)
        previous[side] = selected
        game.apply(side, v.actions[choice].key)
        history?.afterStep(game)
        steps++
        if (spec.forced_passes) {
          const next = forcedPasses(game, steps, mode === 'audit', history)
          steps += next.passes
          passes += next.passes
          view = next.view
        }
      }
    }
    function finish(complete: boolean) {
      if (complete && !game.winner) throw new TranscriptMismatch('Incomplete audit game ' + deal, steps)
      return { deal, digest: hash.digest('hex'), steps, passes, winner: game.winner ?? null }
    }
    return { apply, finish }
  }
}

function checkDeal(spec: Workload, deal: number) {
  if (!Number.isSafeInteger(deal) || deal < 0 || deal >= spec.games) throw Error('Invalid audit deal')
}

function checkTranscript(deal: number, choices: readonly number[], complete: boolean) {
  if (typeof complete !== 'boolean' || !Array.isArray(choices) || choices.length > limit)
    throw Error('Invalid audit transcript for deal ' + deal)
}

/** A whole-game replay, or a one-shot diagnostic digest for complete=false. */
export function auditor(spec: Workload, mode: AuditMode = 'audit') {
  const start = prepare(spec, mode)
  return ({ deal, choices, complete }: Request) => {
    checkDeal(spec, deal)
    checkTranscript(deal, choices, complete)
    const replay = start(deal)
    replay.apply(choices)
    return replay.finish(complete)
  }
}

/** Offline experiments only. Offsets count encoded decisions, excluding
 * automatic passes. A prefix acknowledges only its new offset, even at a
 * terminal. A later empty seal is allowed. Errors invalidate the cursor. */
export function incrementalAuditor(spec: Workload, mode: 'audit' | 'reference' = 'audit') {
  const start = prepare(spec, mode)
  return function open(deal: number) {
    checkDeal(spec, deal)
    const replay = start(deal)
    let expected = 0, closed = false
    return function advance(offset: number, choices: readonly number[], complete: boolean) {
      if (closed) throw Error('Closed replay')
      closed = true
      if (offset !== expected) throw Error('Noncontiguous replay')
      checkTranscript(deal, choices, complete)
      if ((!choices.length && !complete) || offset + choices.length > limit) throw Error('Invalid chunk size')
      replay.apply(choices)
      if (complete) return replay.finish(true)
      expected += choices.length
      closed = false
      return { deal, offset: expected }
    }
  }
}

/** One --chunks worker owns a subset of deals in this generation. Only a
 * completed stream counts at seal. Never expose a disagreement mid-game. */
export function chunkRound(spec: Workload, generation: number, report = false) {
  if (!Number.isSafeInteger(generation) || generation < 1) throw Error('Invalid audit generation')
  const open = incrementalAuditor(spec)
  type State = ReturnType<typeof open> | { mismatch: number }
  const live = new Map<number, { offset: number; state: State }>()
  const closed = new Set<number>()
  let checked = 0, sealed = false
  function accept(request: Record<string, unknown>) {
    const { deal, choices, complete } = request
    if (sealed || request.generation !== generation || typeof deal !== 'number')
      throw Error('Invalid audit chunk')
    checkDeal(spec, deal)
    if (closed.has(deal)) throw Error('Closed audit deal')
    const previous = live.get(deal)
    const offset = previous?.offset ?? 0
    if (request.offset !== offset) throw Error('Noncontiguous replay')
    if ('retire' in request) {
      if (request.retire !== true || !previous || Object.keys(request).length !== 4)
        throw Error('Invalid audit retirement')
      live.delete(deal)
      closed.add(deal)
      return { retired: deal, offset }
    }
    // Validate the entire chunk before applying any move. A legal-menu
    // disagreement must not hide a malformed later move or a framing error.
    if (Object.keys(request).length !== 5 || typeof complete !== 'boolean' || !Array.isArray(choices) ||
        (!choices.length && (!complete || !previous)) || offset + choices.length > limit ||
        choices.some(choice => !Number.isSafeInteger(choice) || choice < 0))
      throw Error('Invalid audit transcript for deal ' + deal)
    let state = previous?.state ?? open(deal)
    let result: ReturnType<ReturnType<typeof open>> | undefined
    if (typeof state === 'function') {
      try {
        result = state(offset, choices, complete)
      } catch (error) {
        if (!report || !(error instanceof TranscriptMismatch)) throw error
        state = { mismatch: error.step }
      }
    }
    if (!complete) {
      const next = offset + choices.length
      live.set(deal, { offset: next, state })
      return { deal, offset: next }
    }
    live.delete(deal)
    closed.add(deal)
    checked++
    if (typeof state !== 'function') return { deal, mismatch: state.mismatch }
    if (!result || !('digest' in result) || !result.winner) throw Error('Missing audit receipt')
    return result
  }
  function seal() {
    if (sealed || live.size) throw Error('Invalid audit closing')
    sealed = true
    return checked
  }
  return { accept, seal }
}

if (import.meta.main) {
  const report = process.argv.length === 4 && process.argv[3] === '--report-mismatch'
  if (!report && process.argv.length !== 3) throw Error('Expected audit.ts WORKLOAD.json|--persistent|--chunks [--report-mismatch]')
  const chunked = process.argv[2] === '--chunks'
  const persistent = chunked || process.argv[2] === '--persistent'
  const load = (raw: Buffer): Workload => JSON.parse(raw.toString('utf8').replace(/^\uFEFF/, ''))
  const reply = (value: unknown) => writeFileSync(1, JSON.stringify(value) + '\n')
  let check = persistent ? undefined : auditor(load(readFileSync(process.argv[2])))
  let chunks: ReturnType<typeof chunkRound> | undefined
  let generation = 0, checked = 0
  const answer = (line: string) => {
    const request = JSON.parse(line)
    if (chunked && (!request || typeof request !== 'object' || Array.isArray(request))) throw Error('Invalid audit message')
    // Keep JIT-compiled code across rounds. No Match, history or schedule
    // may cross the boundary. Revalidate all lists on every load.
    if (persistent && 'workload' in request) {
      if (check || chunks || typeof request.workload !== 'string' || (chunked && !isAbsolute(request.workload)) ||
          request.open !== generation + 1 ||
          Object.keys(request).length !== 2) throw Error('Invalid audit opening')
      const raw = readFileSync(request.workload)
      if (chunked) chunks = chunkRound(load(raw), generation + 1, report)
      else check = auditor(load(raw))
      checked = 0
      generation++
      return reply({ opened: generation, schedule: createHash('sha256').update(raw).digest('hex') })
    }
    if (!check && !chunks) throw Error('Missing audit workload')
    if (persistent && 'seal' in request) {
      if (request.seal !== generation || Object.keys(request).length !== 1) throw Error('Invalid audit closing')
      if (chunks) checked = chunks.seal()
      chunks = undefined
      check = undefined
      return reply({ sealed: generation, checked })
    }
    if (chunks) return reply(chunks.accept(request))
    if (!check) throw Error('Missing audit workload')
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
  if (persistent && (check || chunks)) throw Error('Unsealed audit')
}
