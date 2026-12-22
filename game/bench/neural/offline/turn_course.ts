/** E1282. Compare two actions once per eligible Runner turn from current evidence.
 * Preserve the E1212 wire protocol so the same seat-specific recurrent policy
 * can choose the horizon without receiving any real hidden cards. */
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

const rounds = 128
type Job = { index: number; corp: 'medium' | 'guarded' | 'hard'; turn: number }
type Config = { seed: string; worlds: number; jobs: Job[]; limit?: number; together?: boolean }
type Key = { i: number; branch: 'live' | 'sample'; candidate: number; world: number; round?: number }
type Decision = Extract<TurnFrame, { kind: 'decision' }>
type End = Exclude<TurnFrame, Decision> | { kind: 'horizon'; steps: number }
type Pick = { kind: 'pick'; i: number; round: number }
type Input = Pick | (Key & Decision & { root: boolean; kinds?: string[]; clicks?: number })
type Packet = { batch: Input[]; results: (Key & End)[]; done: boolean }
type Root = { x: Context; history: RunHistory; stack: StackMemory; round: number }
type Live = Generator<{ frame: Decision; at?: Root }, End, number>
type Sample = { key: Key; turn: number; path?: TurnBranch }

function index(n: unknown, count: number) {
  if (typeof n !== 'number' || !Number.isSafeInteger(n) || n < 0 || n >= count)
    throw Error('Illegal policy action')
  return n
}

function* live(start: ReturnType<typeof setup>, job: Job, limit: number): Live {
  const { game, deal, lists } = start(job.index)
  const corp: Memory = {}, runner: Memory = {}, history = new RunHistory()
  let steps = 0, offered = 0, lastTurn = 0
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
    // Keep the observer current even when the policy passes on a search.
    // Only live choices update its memory and knowledge of the deck.
    const x = observeDecision(v, 'hard', runner, lists.runner)
    stack = observeStack(v, stack)
    let at: Root | undefined
    if (v.turn >= job.turn && v.turn > lastTurn && main && clicks >= 2 && count > 1) {
      if (offered >= rounds) throw Error('Exceeded search opportunity limit')
      lastTurn = v.turn
      at = { x, history, stack, round: offered++ }
    }
    const move = yield { frame, at }
    rememberAction(x, v.actions[move], runner)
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
      paths.push({ key: { i, round, candidate, world, branch: 'sample' },
        turn: x.v.turn, path: usable ? copies[j] : undefined })
  }
  return paths
}

export function course({ seed, jobs, worlds: count, limit = 3000 }: Config) {
  if (typeof seed !== 'string' || !seed || !Array.isArray(jobs) || !jobs.length ||
      !Number.isSafeInteger(count) || count < 1 || count > 16 ||
      !Number.isSafeInteger(limit) || limit < 1 || limit > POLICY_LIMIT ||
      jobs.some(j => !Number.isSafeInteger(j.index) || j.index < 0 || (j.index + 1) * rounds * count > 0xffffffff ||
        !['medium', 'guarded', 'hard'].includes(j.corp) || j.turn !== 1))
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
    paths = paths.filter(({ key, turn, path }, j) => {
      let frame = path?.frame
      if (answers) {
        if (!path || frame?.kind !== 'decision') throw Error('Sample already closed')
        if (answers[j] === null) {
          if (frame.side !== 'runner' || !(frame.next || frame.ownTurn))
            throw Error('Expected a Runner landmark')
          results.push({ ...key, kind: 'horizon', steps: frame.steps })
          return false
        }
        if (frame.ownTurn === 2) throw Error('Expected null at final Runner landmark')
        frame = path.step(index(answers[j], frame.count))
      }
      if (!frame) results.push({ ...key, kind: 'invalid', reason: 'reconstruction', steps: 0 })
      else if (frame.kind !== 'decision') results.push({ ...key, ...frame })
      else if (frame.steps >= limit) results.push({ ...key, kind: 'invalid', reason: 'step-limit', steps: frame.steps })
      else if (frame.turn > turn + 2)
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

// Keep the six paired policies in lockstep while unrelated games can
// advance past their own synthetic replies without waiting for other jobs.
export function together(config: Config) {
  const size = 6
  if (!Array.isArray(config.jobs) || !config.jobs.length || config.jobs.length % size)
    throw Error('Expected complete groups of six')
  const groups = Array.from({ length: config.jobs.length / size }, (_, k) => {
    const offset = k * size
    const jobs = config.jobs.slice(offset, offset + size)
    const first = jobs[0]
    if (jobs.some(j => j.index !== first.index || j.turn !== first.turn || j.corp !== first.corp))
      throw Error('Mixed jobs in a paired group')
    return { offset, session: course({ ...config, jobs }), width: 0 }
  })

  let expected = 0
  function advance(answers?: unknown[]): Packet {
    const batch: Packet['batch'] = [], results: Packet['results'] = []
    let cursor = 0
    for (const group of groups) {
      if (answers && !group.width) continue
      const { offset, session, width } = group
      const part = answers ? session.step(answers.slice(cursor, cursor + width)) : session.initial
      cursor += width
      group.width = part.batch.length
      for (const f of part.batch) batch.push({ ...f, i: f.i + offset })
      for (const e of part.results) results.push({ ...e, i: e.i + offset })
    }
    expected = batch.length
    return { batch, results, done: !expected }
  }

  return { initial: advance(), step(answers: unknown): Packet {
    if (!expected || !Array.isArray(answers) || answers.length !== expected) throw Error('Wrong reply count')
    return advance(answers)
  } }
}

if (import.meta.main) {
  let active: ReturnType<typeof course> | undefined
  const lines = createInterface({ input: process.stdin })
  try {
    for await (const line of lines) {
      const value = JSON.parse(line)
      const response = active ? active.step(value) : (active = value.together === true ? together(value) : course(value)).initial
      if (response.done) active = undefined
      if (!process.stdout.write(JSON.stringify(response) + '\n')) await once(process.stdout, 'drain')
    }
    if (active) throw Error('Interrupted turn')
  } finally { lines.close() }
}
