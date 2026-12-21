/** E1224. Freeze the sampled first click. Simulate only that move, or
 * play it in an isolated real game. A synthetic job never continues the
 * hidden real board past the root. All player input uses seatEvidence. */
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

type Job = { index: number; corp: 'medium' | 'guarded' | 'hard'; turn: number }
type Config = { seed: string; jobs: Job[]; worlds: number; limit: number }
type Decision = Extract<TurnFrame, { kind: 'decision' }>
type End = Exclude<TurnFrame, Decision> | { kind: 'horizon'; steps: number }
type Root = { x: Context; history: RunHistory; stack: StackMemory }
type Run = Generator<{ frame: Decision; at?: Root }, End, number | null>
type Slot = { i: number; branch: 'live' | 'actual' | 'sample'; candidate: number; world: number
  run: Run; event: ReturnType<Run['next']> }

function action(a: unknown, count: number) {
  if (typeof a !== 'number' || !Number.isSafeInteger(a) || a < 0 || a >= count)
    throw Error('Illegal Runner or simulated action')
  return a
}

function* live(start: ReturnType<typeof setup>, job: Job, limit: number): Run {
  const { game, deal, lists } = start(job.index)
  const corp: Memory = {}, runner: Memory = {}, history = new RunHistory()
  let previous: number[] | undefined, stack: StackMemory | undefined
  let steps = 0, opened = false
  while (!game.winner && steps < limit) {
    const side = game.actingSeat
    if (side === 'corp') {
      const v = game.project(side)
      const move = job.corp === 'guarded' ? guarded(v, 'hard', corp) :
        choose(v, job.corp, corp, job.corp === 'hard' ? lists.corp : undefined, true,
          policyRoll(deal, v, game.decisionNumber))
      game.apply(side, move)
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
    const count = v.actions.length
    const main = v.phase === 'action' && !v.window && !v.run && v.active === side && v.runner.clicks > 0
    const frame: Decision = { kind: 'decision', side, row: bytes.toString('base64'), count, turn: v.turn,
      active: v.active, phase: v.phase, main, next: false, ownTurn: 0, steps }
    let at: Root | undefined, x: Context | undefined
    if (!opened && v.turn <= job.turn) {
      x = observeDecision(v, 'hard', runner, lists.runner)
      stack = observeStack(v, stack)
      if (main && v.turn === job.turn && v.runner.clicks >= 2 && count > 1)
        at = { x, history, stack }
    }
    const index = action(yield { frame, at }, count)
    if (at) opened = true
    if (x && !opened) rememberAction(x, v.actions[index], runner)
    previous = base.actions[index]
    game.apply(side, v.actions[index].key)
    steps++
  }
  return game.winner ? { kind: 'terminal', winner: game.winner, steps } :
    { kind: 'invalid', reason: 'step-limit', steps }
}

function* simulation(path: TurnBranch | undefined, limit: number): Run {
  if (!path) return { kind: 'invalid', reason: 'reconstruction', steps: 0 }
  let frame = path.frame
  while (frame.kind === 'decision') {
    if (frame.steps >= limit) return { kind: 'invalid', reason: 'step-limit', steps: frame.steps }
    const reply = yield { frame }
    if (frame.ownTurn === 2) {
      if (reply !== null) throw Error('Expected horizon stop')
      return { kind: 'horizon', steps: frame.steps }
    }
    frame = path.step(action(reply, frame.count))
  }
  return frame
}

export function follow({ jobs, seed, worlds: count, limit }: Config) {
  if (![0, 2, 4].includes(count) || typeof seed !== 'string' || !Number.isInteger(limit) ||
      limit < 1 || limit > POLICY_LIMIT || !Array.isArray(jobs) || !jobs.length ||
      jobs.some(j => !Number.isInteger(j.index) || j.index < 0 || j.index >= 144 ||
        ![3, 6].includes(j.turn) || !['medium', 'guarded', 'hard'].includes(j.corp)))
    throw Error('Invalid follow-up schedule')
  const start = setup({ seed, pool: 'dev', version: 2, profiles: { net: 'manual-compact-9-pass' },
    manual: true, headless: true, games: jobs.length, parallel: jobs.length, workers: 1, shard: 0, maxSteps: limit })
  let slots: Slot[] = jobs.map((job, i) => {
    const run = live(start, job, limit)
    return { i, branch: 'live', candidate: -1, world: -1, run, event: run.next() }
  })
  function collect() {
    const batch: unknown[] = [], results: unknown[] = []
    slots = slots.filter(({ run, event, ...key }) => {
      if (event.done) {
        results.push({ ...key, ...event.value })
        return false
      }
      const { at, frame } = event.value
      batch.push({ ...key, ...frame, root: !!at, ...(at && { kinds: at.x.v.actions.map(a => a.kind) }) })
      return true
    })
    return { batch, results, done: !slots.length }
  }
  return { initial: collect(), step(answers: unknown) {
    if (!slots.length || !Array.isArray(answers) || answers.length !== slots.length)
      throw Error('Wrong reply count')
    slots = slots.flatMap<Slot>((slot, j) => {
      const { i, event, run } = slot
      if (event.done) throw Error('Unexpected terminal')
      const { at, frame } = event.value
      if (!at) return [{ ...slot, event: run.next(answers[j]) }]
      const candidate = action(answers[j], frame.count)
      if (!count) return [{ ...slot, branch: 'actual', candidate, event: run.next(candidate) }]
      // Use the same first two worlds in both budgets. An invalid draw
      // never changes the address of a later world.
      const { x, history, stack } = at
      return Array.from({ length: count }, (_, world): Slot => {
        const [sample] = worlds(x, x.opponent!.list!, 1, 4 * jobs[i].index + world, stack)
        const child = simulation(sample && turnBranch(x, sample, x.v.actions[candidate], history), limit)
        return { i, branch: 'sample', world, candidate, run: child, event: child.next() }
      })
    })
    return collect()
  } }
}

if (import.meta.main) {
  let active: ReturnType<typeof follow> | undefined
  const lines = createInterface({ input: process.stdin })
  try {
    for await (const line of lines) {
      const value = JSON.parse(line)
      const response = active ? active.step(value) : (active = follow(value)).initial
      if (response.done) active = undefined
      if (!process.stdout.write(JSON.stringify(response) + '\n')) await once(process.stdout, 'drain')
    }
    if (active) throw Error('Incomplete batch')
  } finally { lines.close() }
}
