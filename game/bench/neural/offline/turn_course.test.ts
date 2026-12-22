import assert from 'node:assert/strict'
import test from 'node:test'
import type { Memory } from '../../../ai.ts'
import { observeDecision, rememberAction } from '../../../ai/memory.ts'
import { inspectLinks, RunHistory } from '../../rust/tensor.ts'
import { play, setup } from '../sim.ts'
import { observeStack, type StackMemory } from '../stackMemory.ts'
import { seatEvidence, worlds } from '../worlds.ts'
import { turnBranch, type TurnBranch } from './turn_branch.ts'
import { course, together } from './turn_course.ts'

const seed = 'turn-rollout-diagnostic'
const jobs = (['medium', 'guarded', 'hard'] as const).map((corp, index) => ({ index, corp, turn: 1 }))
const start = setup({ seed, pool: 'dev', version: 2, profiles: { net: 'manual-compact-9-pass' },
  manual: true, headless: true, games: jobs.length, parallel: jobs.length, workers: 1, shard: 0, maxSteps: 3000 })

test('Offer one plan per eligible turn while all three live games match the ordinary arena', () => {
  const refs = jobs.map(job => {
    const state = start(job.index)
    const game = play(() => state, { ...job, runner: 'net' }, 3000)
    return { game, state, event: game.next(), turns: new Set<number>() }
  })
  const session = course({ seed, jobs, worlds: 2 })
  const paths = new Set<string>(), scored = new Set<number>()
  const horizons = [0, 0, 0]
  let message = session.initial
  for (;;) {
    for (const r of message.results) {
      if (r.branch === 'sample') {
        assert.ok(paths.delete([r.i, r.round, r.candidate, r.world].join('/')))
        assert.equal(r.kind, 'horizon')
        horizons[r.round! % 3]++
      } else {
        const { event } = refs[r.i]
        assert.ok(event.done && r.kind === 'terminal')
        assert.deepEqual([r.winner, r.steps], [event.value.winner, event.value.steps])
        scored.add(r.i)
      }
    }
    if (message.done) break
    const first = message.batch[0]
    if (first.kind === 'decision' && first.branch === 'live') assert.equal(paths.size, 0)
    message = session.step(message.batch.map(f => {
      const ref = refs[f.i]
      if (f.kind === 'pick') {
        assert.equal(paths.size, 0)
        assert.equal(f.round, ref.turns.size - 1)
        const move = f.round === 0 ? 1 : 0
        ref.event = ref.game.next(move)
        return move
      }
      if (f.branch === 'sample') {
        assert.ok(!f.root && paths.has([f.i, f.round, f.candidate, f.world].join('/')))
        const offset = f.turn - ref.state.game.turn
        if (f.ownTurn) assert.ok(f.main && f.side === 'runner' && f.ownTurn === offset)
        if (f.next) assert.ok(f.side === 'runner' && f.count > 1)
        const depth = f.round! % 3
        return (depth ? f.ownTurn === depth : f.next) ? null : 0
      }
      assert.ok(!ref.event.done && 'row' in ref.event.value)
      assert.equal(f.row, ref.event.value.row.toString('base64'))
      const v = ref.state.game.project('runner')
      assert.equal(f.turn, v.turn)
      const eligible = v.active === 'runner' && v.phase === 'action' && !v.window && !v.run &&
        v.runner.clicks >= 2 && v.actions.length > 1
      assert.equal(f.root, eligible && !ref.turns.has(v.turn))
      if (f.root) {
        assert.equal(f.round, ref.turns.size)
        assert.equal(f.clicks, v.runner.clicks)
        assert.deepEqual(f.kinds, v.actions.map(a => a.kind))
        ref.turns.add(v.turn)
        if (f.i !== 1 && ref.turns.size <= 3) {
          for (const a of [0, 1]) for (const w of [0, 1]) paths.add([f.i, f.round, a, w].join('/'))
          return [0, 1]
        }
      }
      ref.event = ref.game.next(0)
      return 0
    }))
  }
  assert.ok(refs.every(r => r.turns.size >= 3))
  assert.deepEqual(horizons, [8, 8, 8])
  assert.equal(scored.size, jobs.length)
  assert.throws(() => session.step([]), /reply count/)
})

test('A skipped first search still yields fresh second-turn worlds from Runner evidence only', () => {
  const job = jobs[2], state = start(job.index)
  const { game, lists } = state
  const actual = play(() => state, { ...job, runner: 'net' }, 3000)
  let event = actual.next()
  const memory: Memory = {}, runs = new RunHistory()
  let stack: StackMemory | undefined, previous: number[] | undefined
  const session = course({ seed, jobs: [job], worlds: 2 })
  const expected = new Map<number, TurnBranch>()
  let message = session.initial
  while (message.batch[0]?.kind === 'decision' && message.batch[0].branch === 'live') {
    const f = message.batch[0]
    assert.ok(!event.done && 'row' in event.value)
    const v = seatEvidence(game, game.project('runner'))
    const context = observeDecision(v, 'hard', memory, lists.runner)
    stack = observeStack(v, stack)
    const links = inspectLinks(v, lists.runner, previous, runs)
    if (f.root && f.round === 1) {
      const samples = worlds(context, lists.runner, 2, (job.index * 128 + 1) * 2, stack)
      assert.equal(samples.length, 2)
      assert.notDeepEqual(samples[0].puzzle.corp.hand, samples[1].puzzle.corp.hand)
      for (const [w, world] of samples.entries()) for (const a of [0, 1]) {
        const path = turnBranch(context, world, v.actions[a], runs)
        assert.ok(path)
        expected.set(w*2 + a, path)
      }
      message = session.step([[1, 0]])
      break
    }
    const move = f.root ? 1 : 0
    rememberAction(context, v.actions[move], memory)
    previous = links.base.actions[move]
    event = actual.next(move)
    message = session.step([move])
  }
  assert.equal(expected.size, 4)
  const observed = new Set<number>()
  let sawCorp = false
  while (message.batch[0]?.kind !== 'pick') {
    message = session.step(message.batch.map(f => {
      assert.ok(f.kind === 'decision' && f.branch === 'sample' && f.round === 1)
      const path = expected.get(f.world*2 + f.candidate)!
      const frame = path.frame
      assert.ok(frame.kind === 'decision')
      assert.deepEqual([f.side, f.row], [frame.side, frame.row])
      if (f.side === 'corp') sawCorp = true
      if (frame.ownTurn === 2) {
        observed.add(f.world*2 + f.candidate)
        return null
      }
      path.step(0)
      return 0
    }))
  }
  assert.equal(observed.size, 4)
  assert.ok(sawCorp)
  assert.throws(() => session.step([2]), /compared/)
})

test('Reject invalid roots and stopping outside a synthetic Runner landmark', () => {
  const one = { seed, worlds: 2, jobs: [jobs[0]] }
  assert.throws(() => course({ ...one, jobs: [{ ...jobs[0], turn: 2 }] }), /schedule/)
  assert.equal(course({ ...one, limit: 1 }).initial.done, true)
  const session = course(one)
  let msg = session.initial
  while (msg.batch[0].kind === 'decision' && !msg.batch[0].root) msg = session.step([0])
  assert.throws(() => session.step([[1, 1]]), /distinct/)
  msg = session.step([[0, 1]])
  while (msg.batch.every(f => f.kind === 'decision' && f.next)) msg = session.step(msg.batch.map(() => 0))
  assert.throws(() => session.step(msg.batch.map(() => null)), /landmark/)
})

test('Independent matched groups emit the exact single-session packets through staggered searches', () => {
  const config = { seed, worlds: 2, limit: 110, jobs: (['medium', 'hard'] as const).flatMap((corp, i) =>
    Array.from({ length: 6 }, () => ({ index: i + 3, corp, turn: 1 }))) }
  const session = together(config)
  const single = [0, 6].map(offset => {
    const oracle = course({ ...config, jobs: config.jobs.slice(offset, offset + 6) })
    return { offset, oracle, part: oracle.initial }
  })
  let message = session.initial
  assert.throws(() => session.step([]), /reply count/)
  let mixed = false, ahead = false, scored = 0
  const picks = new Set<number>()
  for (;;) {
    const batch = single.flatMap(({ offset, part }) => part.batch.map(f => ({ ...f, i: offset + f.i })))
    const results = single.flatMap(({ offset, part }) => part.results.map(e => ({ ...e, i: offset + e.i })))
    assert.deepEqual(message, { batch, results, done: !batch.length })
    scored += results.filter(r => r.branch === 'live').length
    if (message.done) break
    const kinds = new Set(batch.map(f => f.kind === 'pick' ? f.kind : f.branch))
    if (kinds.has('live') && kinds.has('sample')) mixed = true
    if (single.some(s => s.part.done)) ahead = true
    const answers = batch.map(f => {
      if (f.kind === 'pick') {
        picks.add(f.i)
        return 0
      }
      if (f.branch === 'live') return f.root && f.i % 6 >= 3 && f.round === 0 ? [0, 1] : 0
      return f.ownTurn === (f.i < 6 ? 1 : 2) ? null : 0
    })
    let cursor = 0
    for (const s of single) {
      const n = s.part.batch.length
      s.part = n ? s.oracle.step(answers.slice(cursor, cursor + n)) : { done: true, batch: [], results: [] }
      cursor += n
    }
    message = session.step(answers)
  }
  assert.deepEqual([...picks].sort((a, b) => a - b), [3, 4, 5, 9, 10, 11])
  assert.ok(mixed && ahead)
  assert.equal(scored, 12)
  assert.throws(() => session.step([]), /reply count/)
})

test('Reject partial, empty or unmatched groups', () => {
  const repeated = Array(6).fill(jobs[0])
  for (const group of [[], jobs, repeated.slice(1)])
    assert.throws(() => together({ seed, worlds: 2, jobs: group }), /six/)
  for (const change of [{ index: 1 }, { corp: 'hard' }, { turn: 2 }])
    assert.throws(() => together({ seed, worlds: 2, jobs: [...repeated.slice(1), { ...jobs[0], ...change }] }),
      /Mixed jobs/)
})
