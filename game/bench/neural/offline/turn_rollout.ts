/** Offline development only. One JSON line in, one batch and its completed
 * results out. Supply an integer per pending decision, distinct legal indices
 * at a root and null after reading the final horizon. Preserve batch order.
 * Never use actual continuations or their terminal results to rank moves. */
import { createHash } from 'node:crypto'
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

type Job = { index: number; corp: 'medium' | 'guarded' | 'hard'; turn: number; close?: true }
type Config = { seed: string; worlds: number; jobs: Job[]; limit?: number }
type Key = { i: number; branch: 'live' | 'actual' | 'sample'; candidate: number; world: number }
type Decision = Extract<TurnFrame, { kind: 'decision' }>
type Result = Exclude<TurnFrame, Decision> | { kind: 'horizon'; steps: number }
type Root = { x: Context; history: RunHistory; stack: StackMemory; prefix: number[]; digest: string }
type Prompt = { frame: Decision; at?: Root }
type Run = Generator<Prompt, Result, number | null>
type Slot = { key: Key; run: Run; event: ReturnType<Run['next']> }

function action(answer: unknown, count: number) {
  if (typeof answer !== 'number' || !Number.isSafeInteger(answer) || answer < 0 || answer >= count)
    throw Error('Illegal policy action')
  return answer
}

// Use the same dev registration, manual timing, compact input and scripted
// opponent calls as sim.play. Each replay has a fresh game and seat memories.
function* actual(start: ReturnType<typeof setup>, job: Job, limit: number, replica = 0): Run {
  const { game, deal, lists } = start(job.index)
  const corp: Memory = {}, runner: Memory = {}, history = new RunHistory()
  const transcript = createHash('sha256')
  const prefix: number[] = []
  let steps = 0, branched = false, sawNext = false, lastOwn = 0, lastMain = -1, anchor = job.turn
  let previous: number[] | undefined, stack: StackMemory | undefined
  while (!game.winner && steps < limit) {
    const side = game.actingSeat
    if (side === 'corp') {
      const v = game.project('corp')
      const key = job.corp === 'guarded' ? guarded(v, 'hard', corp) :
        choose(v, job.corp, corp, job.corp === 'hard' ? lists.corp : undefined, true,
          policyRoll(deal, v, game.decisionNumber, branched && replica ? `turn-repeat-e1206/${replica}` : ''))
      if (!branched) transcript.update('c' + key + '\n')
      game.apply(side, key)
      steps++
      continue
    }
    const v = seatEvidence(game, game.project(side))
    if (v.actions.length === 1 && v.actions[0].kind === 'continue') {
      if (!branched) transcript.update('p\n')
      game.apply(side, v.actions[0].key)
      steps++
      continue
    }
    const { base, row } = inspectLinks(v, lists.runner, previous, history)
    const packed = words(row)
    const bytes = Buffer.from(packed.buffer, packed.byteOffset, packed.byteLength)
    if (endianness() === 'BE') bytes.swap16()
    const main = v.phase === 'action' && !v.window && !v.run && v.active === side && v.runner.clicks > 0
    const count = v.actions.length, offset = v.turn - anchor
    const firstMain = main && lastMain !== v.turn
    if (main) lastMain = v.turn
    const next = branched && count > 1 && !sawNext
    if (next) sawNext = true
    const ownTurn = branched && main && offset > lastOwn && (offset === 1 || offset === 2) ? offset : 0
    if (ownTurn) lastOwn = ownTurn
    const frame: Decision = { kind: 'decision', side, row: bytes.toString('base64'), count, turn: v.turn,
      active: v.active, phase: v.phase, main, next, ownTurn, steps }
    let at: Root | undefined, x: Context | undefined
    if (!branched && (job.close || v.turn <= job.turn)) {
      // This observer supplies registered-list evidence only. Python makes
      // every Runner choice. The scripted Corp has no access to this memory.
      x = observeDecision(v, 'hard', runner, lists.runner)
      stack = observeStack(v, stack)
      transcript.update('r' + bytes.length + ':').update(bytes)
      // E1249. Use the public standings at the first main menu of a later round.
      const eligible = job.close ? firstMain && offset > 0 &&
        Math.min(v.runner.goal - v.runner.points, v.corp.goal - v.corp.points) <= 3 : offset === 0
      if (main && eligible && count > 1 && v.runner.clicks >= 2)
        at = { x, history, stack, prefix, digest: transcript.digest('hex') }
    }
    const index = action(yield { frame, at }, count)
    if (at) {
      branched = true
      anchor = v.turn
      // Preserve the existing deal, handles and deck order. Both candidates
      // start at the same cursor within their replica's engine sample range.
      if (replica) game['randomIndex'] += replica * 2 ** 32
    }
    if (x && !branched) {
      prefix.push(index)
      transcript.update('/' + index + '\n')
      rememberAction(x, v.actions[index], runner)
    }
    previous = base.actions[index]
    game.apply(side, v.actions[index].key)
    steps++
  }
  if (replica && game['randomIndex'] >= (replica + 1) * 2 ** 32) throw Error('Chance range exhausted')
  return game.winner ? { kind: 'terminal', winner: game.winner, steps } :
    { kind: 'invalid', reason: 'step-limit', steps }
}

function* continuation(b: TurnBranch | undefined, limit: number): Run {
  if (!b) return { kind: 'invalid', reason: 'reconstruction', steps: 0 }
  let frame = b.frame
  while (frame.kind === 'decision') {
    if (frame.steps >= limit) return { kind: 'invalid', reason: 'step-limit', steps: frame.steps }
    const index = yield { frame }
    if (frame.ownTurn === 2) {
      if (index !== null) throw Error('The final horizon requires a null reply')
      return { kind: 'horizon', steps: frame.steps }
    }
    frame = b.step(action(index, frame.count))
  }
  return frame
}

// One sample is shared across every candidate. Attempt slots stay stable
// when reconstruction fails. No actual deck order, game seed or Corp
// history enters the sampler. A missing candidate rejects the whole world.
function sampled(root: Root, moves: number[], draw: number) {
  const { x, history, stack } = root
  const [world] = worlds(x, x.opponent!.list!, 1, draw, stack)
  const copies = moves.map(n => world && turnBranch(x, world, x.v.actions[n], history))
  return copies.every(Boolean) ? copies : moves.map(() => undefined)
}

function replay(run: Run, root: Root) {
  let e = run.next()
  for (const index of root.prefix) {
    if (e.done || e.value.at) throw Error('Premature end of Runner prefix')
    e = run.next(index)
  }
  if (e.done || e.value.at?.digest !== root.digest) throw Error('Runner prefix mismatch')
  return run
}

function first(key: Key, run: Run): Slot {
  return { key, run, event: run.next() }
}

export function rollout(config: Config, samplesOnly = false, actualReplica?: number) {
  const { seed, jobs, limit = 3000, worlds: count } = config
  if (actualReplica !== undefined && (samplesOnly || !Number.isSafeInteger(actualReplica) ||
      actualReplica < 0 || actualReplica > 3)) throw Error('Invalid actual replica')
  if (typeof seed !== 'string' || !seed || !Array.isArray(jobs) || !jobs.length ||
      !Number.isSafeInteger(count) || count < 1 || !Number.isSafeInteger(limit) || limit < 1 || limit > POLICY_LIMIT ||
      jobs.some(j => (j.close !== undefined && j.close !== true) || !Number.isSafeInteger(j.index) || j.index < 0 || (j.index + 1) * count > 0xffffffff ||
        !['medium', 'guarded', 'hard'].includes(j.corp) || !Number.isSafeInteger(j.turn) || j.turn < 1))
    throw Error('Invalid turn rollout schedule')
  const start = setup({ seed, pool: 'dev', version: 2, profiles: { net: 'manual-compact-9-pass' },
    manual: true, headless: true, games: jobs.length, parallel: jobs.length, workers: 1, shard: 0, maxSteps: limit })
  let slots = jobs.map((job, i) =>
    first({ i, branch: 'live', candidate: -1, world: -1 }, actual(start, job, limit, actualReplica)))

  function fork({ key: { i }, run }: Slot, root: Root, reply: unknown): Slot[] {
    if (!Array.isArray(reply) || ![2, 3].includes(reply.length) || new Set(reply).size !== reply.length)
      throw Error('Expected two or three distinct root actions')
    const moves = reply.map(n => action(n, root.x.v.actions.length))
    const copies: Slot[] = []
    for (let world = 0; actualReplica === undefined && world < count; world++) {
      const branches = sampled(root, moves, jobs[i].index * count + world)
      for (const [k, candidate] of moves.entries())
        copies.push(first({ i, branch: 'sample', world, candidate }, continuation(branches[k], limit)))
    }
    if (samplesOnly) return copies
    // Verify every alternative against the original Runner observations
    // before applying any root action, including the ordinary draw.
    const games = moves.map((_, k) => k === 0 ? run : replay(actual(start, jobs[i], limit, actualReplica), root))
    for (const [k, candidate] of moves.entries()) {
      const game = games[k]
      copies.push({ key: { i, branch: 'actual', candidate, world: -1 }, run: game, event: game.next(candidate) })
    }
    return copies
  }

  function collect() {
    const batch: (Key & Decision & { root: boolean; kinds?: string[]; needed?: number[] })[] = []
    const results: (Key & Result)[] = []
    slots = slots.filter(({ key, event }) => {
      if (event.done) {
        results.push({ ...key, ...event.value })
        return false
      }
      const { frame, at } = event.value
      const view = at?.x.v
      const needed = view && jobs[key.i].close ?
        [view.corp.goal - view.corp.points, view.runner.goal - view.runner.points] : undefined
      batch.push({ ...key, ...frame, root: !!at, ...(at && { kinds: at.x.v.actions.map(a => a.kind) }),
        ...(needed && { needed }) })
      return true
    })
    return { batch, results, done: !slots.length }
  }
  const initial = collect()
  return { initial, step(answers: unknown) {
    if (!slots.length || !Array.isArray(answers) || answers.length !== slots.length)
      throw Error('Wrong turn rollout reply count')
    slots = slots.flatMap((slot, i) => {
      if (slot.event.done) throw Error('Reply after result')
      if (slot.event.value.at) return fork(slot, slot.event.value.at, answers[i])
      return [{ ...slot, event: slot.run.next(answers[i]) }]
    })
    return collect()
  } }
}

if (import.meta.main) {
  let active: ReturnType<typeof rollout> | undefined
  const lines = createInterface({ input: process.stdin })
  try {
    for await (const line of lines) {
      const value = JSON.parse(line)
      const response = active ? active.step(value) : (active = rollout(value)).initial
      if (response.done) active = undefined
      if (!process.stdout.write(JSON.stringify(response) + '\n')) await once(process.stdout, 'drain')
    }
    if (active) throw Error('Turn rollout interrupted before the final response')
  } finally { lines.close() }
}
