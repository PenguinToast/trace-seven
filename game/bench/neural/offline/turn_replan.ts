/** E1212. Re-evaluate a Runner plan throughout one real turn.
 * The real batch pauses while simulations run. Only an explicit pick
 * advances a searched position, regardless of how the samples ended. */
import { once } from 'node:events'
import { endianness } from 'node:os'
import { createInterface } from 'node:readline'
import { choose, type Context, type Memory } from '../../../ai.ts'
import { observeDecision, rememberAction } from '../../../ai/memory.ts'
import { policyRoll } from '../../../policyRoll.ts'
import { choose as guarded } from '../../guarded.ts'
import { inspectLinks, POLICY_LIMIT, RunHistory, words } from '../../rust/tensor.ts'
import { setup } from '../sim.ts'
import { observeStack, type StackMemory } from '../stackMemory.ts'
import { seatEvidence, worlds } from '../worlds.ts'
import { turnBranch, type TurnBranch, type TurnFrame } from './turn_branch.ts'

const rounds = 8
type Job = { index: number; corp: 'medium' | 'guarded' | 'hard'; turn: number }
type Config = { seed: string; worlds: number; jobs: Job[]; limit?: number }
type Key = { i: number; branch: 'live' | 'sample'; candidate: number; world: number; round?: number }
type Decision = Extract<TurnFrame, { kind: 'decision' }>
type End = Exclude<TurnFrame, Decision> | { kind: 'horizon'; steps: number }
type Pick = { kind: 'pick'; i: number; round: number }
type Input = Pick | (Key & Decision & { root: boolean; kinds?: string[]; clicks?: number })
type Packet = { batch: Input[]; results: (Key & End)[]; done: boolean }
type Root = { x: Context; history: RunHistory; stack: StackMemory; round: number }
type Live = Generator<{ frame: Decision; at?: Root }, End, number>
type Sample = { key: Key; path?: TurnBranch }

function index(n: unknown, count: number) {
  if (typeof n !== 'number' || !Number.isSafeInteger(n) || n < 0 || n >= count)
    throw Error('Illegal policy action')
  return n
}

function* live(start: ReturnType<typeof setup>, job: Job, limit: number): Live {
  const { game, deal, lists } = start(job.index)
  const corp: Memory = {}, runner: Memory = {}, history = new RunHistory()
  let steps = 0, offered = 0
  let previous: number[] | undefined, stack: StackMemory | undefined
  while (!game.winner && steps < limit) {
    const side = game.actingSeat
    if (side === 'corp') {
      const v = game.project(side)
      const key = job.corp === 'guarded' ? guarded(v, 'hard', corp) :
        choose(v, job.corp, corp, job.corp === 'hard' ? lists.corp : undefined, true,
          policyRoll(deal, v, game.decisionNumber))
      game.apply(side, key)
      steps++
      continue
    }
    const v = seatEvidence(game, game.project(side))
    if (v.actions.length === 1 && v.actions[0].kind === 'continue') {
      game.apply(side, v.actions[0].key)
      steps++
      continue
    }
    const { base, row } = inspectLinks(v, lists.runner, previous, history)
    const packed = words(row)
    const bytes = Buffer.from(packed.buffer, packed.byteOffset, packed.byteLength)
    if (endianness() === 'BE') bytes.swap16()
    const clicks = v.runner.clicks, count = v.actions.length
    const main = v.phase === 'action' && !v.window && !v.run && v.active === side && clicks > 0
    const frame: Decision = { kind: 'decision', side, row: bytes.toString('base64'), count, turn: v.turn,
      active: v.active, phase: v.phase, main, next: false, ownTurn: 0, steps }
    let at: Root | undefined, x: Context | undefined
    if (v.turn <= job.turn) {
      // Track new observations through runs, responses and reveals. The
      // observer supplies known cards, never an action recommendation.
      x = observeDecision(v, 'hard', runner, lists.runner)
      stack = observeStack(v, stack)
      if (v.turn === job.turn && main && count > 1 && offered < rounds && (offered || clicks >= 2))
        at = { x, history, stack, round: offered++ }
    }
    const move = yield { frame, at }
    if (x) rememberAction(x, v.actions[move], runner)
    previous = base.actions[move]
    game.apply(side, v.actions[move].key)
    steps++
  }
  return game.winner ? { kind: 'terminal', winner: game.winner, steps } :
    { kind: 'invalid', reason: 'step-limit', steps }
}

// Only seat evidence and the draw index are needed to build both moves.
// Reconstruct afresh at each root and never replace one failed draw.
function samples(i: number, job: Job, at: Root, moves: number[], count: number) {
  const { x, history, stack, round } = at
  const paths: Sample[] = []
  for (let world = 0; world < count; world++) {
    const draw = (job.index * rounds + round) * count + world
    const [hypothesis] = worlds(x, x.opponent!.list!, 1, draw, stack)
    const copies = moves.map(n => hypothesis && turnBranch(x, hypothesis, x.v.actions[n], history))
    const usable = copies.every(Boolean)
    for (const [j, candidate] of moves.entries())
      paths.push({ key: { i, round, candidate, world, branch: 'sample' }, path: usable ? copies[j] : undefined })
  }
  return paths
}

export function replan({ seed, jobs, worlds: count, limit = 3000 }: Config) {
  if (typeof seed !== 'string' || !seed || !Array.isArray(jobs) || !jobs.length ||
      !Number.isSafeInteger(count) || count < 1 || count > 16 ||
      !Number.isSafeInteger(limit) || limit < 1 || limit > POLICY_LIMIT ||
      jobs.some(j => !Number.isSafeInteger(j.index) || j.index < 0 || (j.index + 1) * rounds * count > 0xffffffff ||
        !['medium', 'guarded', 'hard'].includes(j.corp) || !Number.isSafeInteger(j.turn) || j.turn < 1))
    throw Error('Invalid turn schedule')
  const start = setup({ seed, pool: 'dev', version: 2, profiles: { net: 'manual-compact-9-pass' },
    manual: true, headless: true, games: jobs.length, parallel: jobs.length, workers: 1, shard: 0, maxSteps: limit })
  const games = jobs.map(job => live(start, job, limit))
  let prompts: { i: number; at?: Root; count: number }[] = []
  let pending: { pick: Pick; moves: number[] }[] = []
  let paths: Sample[] = []
  const actions: number[] = []

  function advance(first = false): Packet {
    const results: Packet['results'] = [], batch: Input[] = []
    const ids = first ? games.map((_, i) => i) : prompts.map(p => p.i)
    prompts = []
    for (const i of ids) {
      const event = first ? games[i].next() : games[i].next(actions[i])
      const key = { i, branch: 'live' as const, candidate: -1, world: -1 }
      if (event.done) {
        results.push({ ...key, ...event.value })
        continue
      }
      const { frame, at } = event.value
      prompts.push({ i, at, count: frame.count })
      batch.push({ ...key, ...frame, root: !!at, ...(at && { round: at.round, clicks: at.x.v.runner.clicks,
        kinds: at.x.v.actions.map(a => a.kind) }) })
    }
    return { batch, results, done: !batch.length }
  }

  function simulate(answers?: unknown[]): Packet {
    const results: Packet['results'] = [], batch: Input[] = []
    paths = paths.filter(({ key, path }, j) => {
      let frame = path?.frame
      if (answers) {
        if (!path || frame?.kind !== 'decision') throw Error('Sample already closed')
        if (frame.ownTurn === 1) {
          if (answers[j] !== null) throw Error('Expected null at next Runner turn')
          results.push({ ...key, kind: 'horizon', steps: frame.steps })
          return false
        }
        frame = path.step(index(answers[j], frame.count))
      }
      if (!frame) results.push({ ...key, kind: 'invalid', reason: 'reconstruction', steps: 0 })
      else if (frame.kind !== 'decision') results.push({ ...key, ...frame })
      else if (frame.steps >= limit) results.push({ ...key, kind: 'invalid', reason: 'step-limit', steps: frame.steps })
      else if (frame.turn > jobs[key.i].turn + 1)
        results.push({ ...key, kind: 'invalid', reason: 'missing-landmark', steps: frame.steps })
      else {
        batch.push({ ...key, ...frame, root: false })
        return true
      }
      return false
    })
    // Even an immediate win or failed reconstruction requires a pick.
    if (!paths.length) batch.push(...pending.map(p => p.pick))
    return { batch, results, done: false }
  }

  const initial = advance(true)
  return { initial, step(answers: unknown): Packet {
    const expected = paths.length || pending.length || prompts.length
    if (!expected || !Array.isArray(answers) || answers.length !== expected) throw Error('Wrong reply count')
    if (paths.length) return simulate(answers)
    if (pending.length) {
      for (const [j, { pick, moves }] of pending.entries()) {
        if (!moves.includes(answers[j])) throw Error('Pick must be a compared action')
        actions[pick.i] = answers[j]
      }
      pending = []
      return advance()
    }
    for (const [j, { i, at, count: n }] of prompts.entries()) {
      const answer = answers[j]
      if (!Array.isArray(answer)) {
        actions[i] = index(answer, n)
        continue
      }
      if (!at || answer.length !== 2 || answer[0] === answer[1]) throw Error('Expected two distinct root actions')
      const moves = answer.map(a => index(a, n))
      pending.push({ pick: { kind: 'pick', i, round: at.round }, moves })
      paths.push(...samples(i, jobs[i], at, moves, count))
    }
    return pending.length ? simulate() : advance()
  } }
}

if (import.meta.main) {
  let active: ReturnType<typeof replan> | undefined
  const lines = createInterface({ input: process.stdin })
  try {
    for await (const line of lines) {
      const value = JSON.parse(line)
      const response = active ? active.step(value) : (active = replan(value)).initial
      if (response.done) active = undefined
      if (!process.stdout.write(JSON.stringify(response) + '\n')) await once(process.stdout, 'drain')
    }
    if (active) throw Error('Interrupted turn')
  } finally { lines.close() }
}
