import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, type Memory } from '../../ai.ts'
import { observeDecision, rememberAction } from '../../ai/memory.ts'
import { cards, decks } from '../../catalog.ts'
import { policyRoll } from '../../policyRoll.ts'
import type { Side } from '../../types.ts'
import { economy } from '../rust/oracle.ts'
import { inspectLinks } from '../rust/link_probe.ts'
import { RunHistory, observation, words } from '../rust/tensor.ts'
import { encode } from './encode2.ts'
import { play, setup } from './sim.ts'

const config = { seed: 'profile', pool: 'starter', games: 1, parallel: 1, workers: 1, shard: 0,
  maxSteps: 36, version: 2, headless: true, manual: true } as const

test('Run event audit leaves both pilots and all normal observations unchanged', () => {
  const cfg = { ...config, manual: false, pool: 'dev', selective: true, runAudit: true } as const
  const probe = { ...cfg, eventProbe: true }
  for (const extra of [{ training: true }, { binary: true }, { runAudit: false }, { pool: 'confirm' as const }])
    assert.throws(() => setup({ ...probe, ...extra }))
  const job = { corp: 'past', runner: 'net', index: 0 } as const
  const plain = play(setup(cfg), job, 100), audited = play(setup(probe), job, 100)
  const game = setup({ ...cfg, runAudit: false })(job.index).game
  let a = plain.next(), b = audited.next(), runnerPrompts = 0
  for (let step = 0; !a.done; step++) {
    assert.ok(!b.done && 'row' in a.value && 'row' in b.value)
    const v = game.project(game.actingSeat)
    assert.ok(!a.value.eventMenu && a.value.row.equals(b.value.row))
    const menu = b.value.eventMenu
    if (v.side === 'runner') {
      runnerPrompts++
      assert.ok(menu)
      assert.equal(menu.step, step)
      assert.equal(menu.turn, v.turn)
      assert.equal(menu.actions.length, b.value.row.readInt16LE(2))
      assert.deepEqual(menu.actions.slice(0, v.actions.length).map(o => o.runTargets), v.actions.map(o => o.runTargets))
    } else assert.equal(menu, undefined)
    const pick = economy(v, 0)
    game.apply(v.side, v.actions[pick].key)
    a = plain.next(pick)
    b = audited.next(pick)
  }
  assert.ok(b.done && runnerPrompts > 0)
  assert.deepEqual(b.value, a.value)
})

// Follow the same legal game in a separate referee, remembering only the
// requests each recurrent pilot actually receives. Install and run into ice.
function check(options: Parameters<typeof setup>[0], job: Parameters<typeof play>[1],
  expected: Record<Side, 'hard' | 'full' | '10-pass' | `${2 | 3 | 4 | 5 | 6 | 7 | 8 | 9}${'' | '-pass'}`>, leaveHqOpen = false) {
  const start = setup(options)
  const { game, lists, deal, corp } = start(job.index)
  if (options.pool === 'starter') assert.equal(corp.identity, decks[options.timingProbe ? 'built' : 'starter-corp'].identity)
  const stream = play(start, job, options.maxSteps)
  let reply = stream.next()
  const previous: Partial<Record<Side, number[]>> = {}
  const memory: Record<Side, Memory> = { corp: {}, runner: {} }
  const history = new RunHistory(expected.runner === '10-pass')
  let changedChoice = false, resumed = false
  let prompts = 0, choices = 0, passes = 0, live = 0, visits = 0, redirects = 0
  for (let step = 0; step < options.maxSteps; step++) {
    const side = game.actingSeat, v = game.project(side), list = lists[side], mode = expected[side]
    if (mode === 'hard') {
      game.apply(side, choose(v, 'hard', memory[side], list, true, policyRoll(deal, v, game.decisionNumber)))
      history.afterStep(game)
      continue
    }
    prompts++
    choices += +(v.actions.length > 1)
    if (mode.endsWith('-pass') && v.actions.length === 1 && v.actions[0].kind === 'continue') {
      passes++
      if (options.passFacts && job[side] === 'net') {
        previous[side] = observation(v, list, previous[side], true, true, true, history, false, true).actions[0]
      }
      game.apply(side, v.actions[0].key)
      history.afterStep(game)
      continue
    }
    assert.ok(!reply.done && 'row' in reply.value)
    assert.equal(reply.value.pilot, job[side])
    assert.equal(reply.value.side, side)
    const x = mode === 'full' && observeDecision(v, 'hard', memory[side], list)
    const version = Number(mode.split('-')[0])
    const linked = version >= 9 || (options.currentLinks && job[side] === 'net')
      ? inspectLinks(v, list, previous[side], history) : undefined
    const row = linked ? linked.row : x ? encode(v, list, memory[side], previous[side])
      : observation(v, list, previous[side], version >= 3, version >= 4, version >= 5,
        version >= 6 ? history : undefined, version === 7, version === 8)
    assert.ok(reply.value.row.equals(Buffer.from(words(row).buffer)), 'Wrong input at step ' + step)
    if (version >= 3 && row.board.some(r => r[1] === 15 && r[16])) live++
    if (version >= 6 && row.board.some(r => r[1] === 14 && r[16])) visits++
    if (version === 8 && side === 'runner' && v.phase === 'access' && row.actions.some((r, i) =>
      v.actions[i].access && v.actions[i].accessUid === undefined && v.actions[i].accessSource === undefined &&
      [5, 7, 16].includes(row.board[r[2] - 1]?.[1]))) redirects++
    const pick = v.actions.findIndex(a =>
      (!leaveHqOpen && a.kind === 'play' && a.server === 'hq' && a.id && cards[a.id].type === 'ice' && v.corp.clicks === 3) ||
      (a.kind === 'run' && a.server === 'hq' && v.runner.clicks === 4) || a.kind === 'rez')
    const i = pick < 0 ? economy(v, 0) : pick
    if (linked) {
      // At least one chosen action must differ in a column copied to the
      // next history fact. Compare the entire packed prompt on return.
      if (changedChoice) resumed = true
      changedChoice = [0, 24, 25].some(k => row.actions[i][k] !== linked.base.actions[i][k])
    }
    previous[side] = (linked?.base ?? row).actions[i]
    if (x) rememberAction(x, v.actions[i], memory[side])
    game.apply(side, v.actions[i].key)
    history.afterStep(game)
    reply = stream.next(i)
  }
  assert.ok(reply.done)
  assert.equal(reply.value.steps, options.maxSteps)
  assert.deepEqual(reply.value.timing, options.timingProbe ? { prompts, choices, passes } : undefined)
  return { live, passes, visits, redirects, resumed }
}

test('current links score both challenger seats while preserving compact history and full Past', () => {
  for (const net of ['manual-compact-8', 'manual-compact-8-pass'] as const) {
    const cfg = { ...config, pool: 'dev', profiles: { net }, currentLinks: true, maxSteps: 96 } as const
    const mode = net.endsWith('-pass') ? '8-pass' : '8'
    const corp = check(cfg, { index: 0, corp: 'net', runner: 'past' }, { corp: mode, runner: 'full' })
    const runner = check(cfg, { index: 0, corp: 'past', runner: 'net' }, { corp: 'full', runner: mode })
    assert.ok(corp.resumed && runner.resumed)
    assert.equal(corp.passes + runner.passes > 0, mode === '8-pass')
    for (const extra of [{ pool: 'confirm' as const }, { profiles: undefined }, { passFacts: true },
      { runnerDestinations: true }, { runAudit: true }, { training: true }, { manual: false },
      { profiles: { net: 'manual-compact-7' as const } }, { profiles: { net, past: net } }])
      assert.throws(() => setup({ ...cfg, ...extra }))
    assert.throws(() => play(setup(cfg), { index: 0, corp: 'net', runner: 'net' }, 1).next(), /one unsupervised/)
  }
})

test('compact 9 reads projected actions automatically and retains compact 8 history on both seats', () => {
  for (const net of ['manual-compact-9', 'manual-compact-9-pass'] as const) {
    const cfg = { ...config, pool: 'dev', profiles: { net }, maxSteps: 96 } as const
    const mode = net.endsWith('-pass') ? '9-pass' : '9'
    const corp = check(cfg, { index: 0, corp: 'net', runner: 'past' }, { corp: mode, runner: 'full' })
    const runner = check(cfg, { index: 0, corp: 'past', runner: 'net' }, { corp: 'full', runner: mode })
    assert.ok(corp.resumed && runner.resumed)
    assert.equal(corp.passes + runner.passes > 0, mode === '9-pass')
    assert.throws(() => setup({ ...cfg, currentLinks: true }), /Current links/)
    assert.throws(() => setup({ ...cfg, runnerDestinations: true }), /Runner destinations/)
  }
})

test('Compact 10 consumes Runner events only for the pilot with that profile', () => {
  const cfg = { ...config, pool: 'dev', profiles: { net: 'manual-compact-10-pass', past: 'manual-compact-9-pass' },
    maxSteps: 135 } as const
  for (const [corp, runner] of [['net', 'past'], ['past', 'net']] as const) {
    const result = check(cfg, { index: 0, corp, runner }, {
      corp: corp === 'net' ? '10-pass' : '9-pass', runner: runner === 'net' ? '10-pass' : '9-pass',
    })
    assert.ok(result.passes > 0 && result.visits > 0)
  }
  assert.throws(() => setup({ ...cfg, profiles: { net: 'manual-compact-10' as never } }), /Unknown compact/)
})

for (const net of ['manual-compact-9-pass', 'manual-compact-10-pass'] as const)
test('fast Continues preserve every key, input and rule step for ' + net, () => {
  const cfg = { ...config, pool: 'dev', profiles: { net }, maxSteps: 135 } as const
  for (const opponent of ['past', 'hard'] as const) for (const seat of ['corp', 'runner'] as const) {
    const job = { index: 0, corp: seat === 'corp' ? 'net' : opponent, runner: seat === 'runner' ? 'net' : opponent } as const
    const trace = (fast: boolean) => {
      const start = setup(fast ? { ...cfg, fastContinues: true } : cfg)
      const state = start(job.index)
      const { game } = state
      const projected: Side[] = [], keys: string[] = [], rows: Buffer[] = []
      const project = game.project.bind(game), apply = game.apply.bind(game)
      let passes = 0
      game.project = (...args) => {
        const v = project(...args)
        projected.push(v.side)
        if (v.side === seat && v.actions.length === 1 && v.actions[0].kind === 'continue') passes++
        return v
      }
      game.apply = (...args) => {
        keys.push(args[0] + '/' + args[1])
        return apply(...args)
      }
      const stream = play(() => state, job, cfg.maxSteps)
      let reply = stream.next()
      while (!reply.done) {
        assert.ok('row' in reply.value)
        rows.push(reply.value.row)
        reply = stream.next(rows.length % reply.value.row.readInt16LE(2))
      }
      return { keys, rows, result: reply.value, passes, projected }
    }
    const before = trace(false), after = trace(true)
    assert.ok(before.passes > 0)
    assert.equal(after.passes, 0)
    assert.equal(before.projected.length - after.projected.length, before.passes)
    assert.deepEqual(after.projected.filter(s => s !== seat), before.projected.filter(s => s !== seat))
    assert.deepEqual(after.keys, before.keys)
    assert.deepEqual(after.result, before.result)
    assert.deepEqual(after.rows, before.rows)
  }
})

test('fast Continues reject controls, other treatments, training, audits and non-bypass policies', () => {
  const net = 'manual-compact-8-pass' as const
  const cfg = { ...config, pool: 'dev', profiles: { net }, fastContinues: true } as const
  for (const extra of [{ pool: 'confirm' as const }, { training: true }, { passFacts: true }, { headless: false },
    { manual: false }, { selective: true }, { runAudit: true }, { currentLinks: true }, { runnerDestinations: true },
    { profiles: undefined }, { profiles: { net, past: net } }, { profiles: { net: 'manual-compact-9' as const } }])
    assert.throws(() => setup({ ...cfg, ...extra }))
  const start = setup(cfg)
  for (const corp of ['net', 'hard'] as const)
    assert.throws(() => play(start, { index: 0, corp, runner: corp }, 1).next(), /one unsupervised/)
  const job = { index: 0, corp: 'net', runner: 'past' } as const
  assert.throws(() => play(start, job, 1, 1).next(), /one unsupervised/)
  assert.throws(() => play(start, job, 1, 0, true).next(), /one unsupervised/)
})

test('explicit Continue records change only the compact challenger on manual development deals', () => {
  const cfg = { ...config, pool: 'dev', passFacts: true, maxSteps: 140,
    profiles: { net: 'manual-compact-8-pass' } } as const
  for (const side of ['corp', 'runner'] as const) {
    const corp = side === 'corp'
    const counts = check(cfg, { index: 0, corp: corp ? 'net' : 'past', runner: corp ? 'past' : 'net' },
      { corp: corp ? '8-pass' : 'full', runner: corp ? 'full' : '8-pass' })
    assert.ok(counts.passes > 0)
  }
  assert.throws(() => setup({ ...cfg, pool: 'confirm' }), /Pass facts/)
  assert.throws(() => setup({ ...cfg, profiles: { net: 'manual-compact-8' } }), /Pass facts/)
  assert.throws(() => setup({ ...cfg, profiles: undefined }), /Pass facts/)
})

test('a single-server event changes the Runner challenger menu but leaves the next history row intact', () => {
  for (const net of ['manual-compact-8', 'manual-compact-8-pass'] as const) {
    const cfg = { ...config, pool: 'dev', profiles: { net }, runnerDestinations: true, maxSteps: 80 } as const
    const job = { index: 2, corp: 'past', runner: 'net' } as const
    const start = setup(cfg), { game, lists } = start(job.index)
    const stream = play(start, job, cfg.maxSteps)
    const history = new RunHistory()
    let request = stream.next(), previous: number[] | undefined, played = false, resumed = false
    for (let step = 0; step < cfg.maxSteps; step++) {
      const v = game.project(game.actingSeat)
      if (v.side === 'runner' && net.endsWith('-pass') && v.actions.length === 1 && v.actions[0].kind === 'continue') {
        game.apply(v.side, v.actions[0].key)
        continue
      }
      assert.ok(!request.done && 'row' in request.value)
      let pick = economy(v, 0)
      if (v.side === 'runner') {
        const base = observation(v, lists.runner, previous, true, true, true, history, false, true)
        const actions = structuredClone(base.actions)
        const full = encode(v, lists.runner, {}, previous)
        if (played) resumed = true
        v.actions.forEach((a, i) => {
          if (a.runTargets?.length !== 1 || actions[i][3] || (a.kind !== 'play' && a.kind !== 'ability')) return
          assert.equal(full.board[full.actions[i][3] - 1][1], 14)
          for (const k of [3, 24, 25]) actions[i][k] = full.actions[i][k]
          pick = i
          played = true
        })
        assert.deepEqual(request.value.row, Buffer.from(words({ ...base, actions }).buffer))
        previous = base.actions[pick]
      }
      game.apply(v.side, v.actions[pick].key)
      request = stream.next(pick)
    }
    assert.ok(request.done && resumed)
    check(cfg, { index: 2, corp: 'net', runner: 'past' },
      { corp: net.endsWith('-pass') ? '8-pass' : '8', runner: 'full' })
    for (const extra of [{ pool: 'confirm' as const }, { profiles: undefined }, { passFacts: true },
      { profiles: { net: 'manual-compact-6' as const } }, { profiles: { net, past: net } }])
      assert.throws(() => setup({ ...cfg, ...extra }))
  }
})

test('manual evaluation can mix compact policies with independent ice features and pass histories', () => {
  const counters = check({ ...config, profiles: { net: 'manual-compact-3-pass', past: 'manual-compact-2' } },
    { index: 0, corp: 'net', runner: 'past' }, { corp: '3-pass', runner: '2' })
  assert.ok(counters.passes > 0 && counters.live > 0)
})

test('each pilot can use a different subroutine profile without sharing its previous action', () => {
  const counters = check({ ...config, profiles: { net: 'manual-compact-4', past: 'manual-compact-3-pass' } },
    { index: 0, corp: 'net', runner: 'past' }, { corp: '4', runner: '3-pass' })
  assert.ok(counters.passes > 0 && counters.live > 0)
})

test('portable captions stay in the selected pilot history even when passing is automatic', () => {
  const counters = check({ ...config, profiles: { net: 'manual-compact-5-pass', past: 'manual-compact-4' } },
    { index: 0, corp: 'past', runner: 'net' }, { corp: '4', runner: '5-pass' })
  assert.ok(counters.passes > 0 && counters.live > 0)
})

test('only the compact-6 Runner receives projected run history on encoded prompts', () => {
  const counters = check({ ...config, maxSteps: 96, profiles: { net: 'manual-compact-6-pass', past: 'manual-compact-5' } },
    { index: 0, corp: 'past', runner: 'net' }, { corp: '5', runner: '6-pass' })
  assert.ok(counters.passes > 0 && counters.visits > 0)
})

test('compact-7 keeps the compact-6 Runner history through automatic passes', () => {
  const counters = check({ ...config, maxSteps: 96, profiles: { net: 'manual-compact-7-pass' } },
    { index: 0, corp: 'net', runner: 'net' }, { corp: '7-pass', runner: '7-pass' })
  assert.ok(counters.passes > 0 && counters.visits > 0)
})

test('access links use compact 6 history without compact 7 captions', () => {
  const counters = check({ ...config, maxSteps: 144, profiles: { net: 'manual-compact-8-pass' } },
    { index: 0, corp: 'net', runner: 'net' }, { corp: '8-pass', runner: '8-pass' }, true)
  assert.ok(counters.passes > 0 && counters.visits > 0 && counters.redirects > 0)
})

test('omitted pilots keep full observations and scripted Hard still acts on its own windows', () => {
  const counters = check({ ...config, profiles: { past: 'manual-compact-3' } },
    { index: 0, corp: 'net', runner: 'past' }, { corp: 'full', runner: '3' })
  assert.ok(counters.live > 0 && counters.passes === 0)
  const hard = check({ ...config, profiles: { net: 'manual-compact-2-pass' } },
    { index: 0, corp: 'hard', runner: 'net' }, { corp: 'hard', runner: '2-pass' })
  assert.ok(hard.passes > 0)
})

test('Gateway timing uses the requested student observations and counts skipped passes', () => {
  const timingProbe = { compact: true, forcedPasses: true, liveIce: true }
  const counters = check({ ...config, timingProbe, profiles: { net: 'manual-compact-3-pass' } },
    { index: 0, corp: 'net', runner: 'net' }, { corp: '3-pass', runner: '3-pass' })
  assert.ok(counters.live > 0 && counters.passes > 0)
})

test('invalid pilot names, incompatible profiles and unsupported compact training fail before play', () => {
  const profiles = { net: 'manual-compact-3' } as const
  for (const bad of ['{"hard":"manual-compact-2"}', '{"past":"manual-compact-10"}', '{"net":null}', 'null', '[]'])
    assert.throws(() => setup({ ...config, profiles: JSON.parse(bad) }), /profile/)
  for (const extra of [{ version: 1 }, { manual: false }, { selective: true }, { registrationPrefix: true },
    { search: 1 }, { training: true }, { supervise: true }])
    assert.throws(() => setup({ ...config, profiles, ...extra }), /Compact pilots/)
  assert.throws(() => setup({ ...config, profiles, timingProbe: { compact: true, forcedPasses: false } }), /disagrees/)
  assert.throws(() => setup({ ...config, timingProbe: { compact: true, forcedPasses: false, subroutines: true } }), /timing probe/)
  assert.throws(() => setup({ ...config, timingProbe: { compact: false, forcedPasses: false, liveIce: true } }), /timing probe/)
  assert.throws(() => setup({ ...config, timingProbe: { compact: true, forcedPasses: false, runHistory: true } }), /timing probe/)
  const timingProbe = { compact: true, forcedPasses: false, liveIce: true, subroutines: true, captions: true }
  assert.throws(() => setup({ ...config, profiles: { net: 'manual-compact-6' }, timingProbe }), /disagrees/)
  assert.throws(() => setup({ ...config, timingProbe: { ...timingProbe, corpText: true } }), /timing probe/)
  assert.throws(() => setup({ ...config, timingProbe: { ...timingProbe, runHistory: true },
    profiles: { net: 'manual-compact-7' } }), /disagrees/)
})
