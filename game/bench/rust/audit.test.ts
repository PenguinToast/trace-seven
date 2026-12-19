import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdtempSync, rmdirSync, unlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import type { Side } from '../../types.ts'
import { auditor, chunkRound, type Workload } from './audit.ts'
import { trace } from './oracle.ts'
import { inspectLinks, POLICY_MAGIC, RunHistory, words } from './tensor.ts'

const work: Workload = {
  seed: 'audit',
  games: 4,
  pairs: [
    [decks['starter-corp'], decks['starter-runner']],
    [decks['boosted-corp'], decks['boosted-runner']],
  ],
}

function u32(n: number) {
  const bytes = Buffer.alloc(4)
  bytes.writeUInt32LE(n)
  return bytes
}

function run(script: string, workload: Workload, input: Buffer | string, args: string[] = []) {
  const dir = mkdtempSync(join(tmpdir(), 'trace7-audit-'))
  const path = join(dir, 'work.json')
  writeFileSync(path, JSON.stringify({ parallel: 1, ...workload }))
  try {
    const flags = 'bun' in process.versions ? [] : ['--experimental-strip-types']
    const cmd = fileURLToPath(new URL(script, import.meta.url))
    const result = spawnSync(process.execPath, [...flags, cmd, path, ...args],
      { input, windowsHide: true, maxBuffer: 32 * 1024 * 1024 })
    if (result.error) throw result.error
    assert.equal(result.status, 0, result.stderr.toString())
    return result.stdout
  } finally {
    unlinkSync(path)
    rmdirSync(dir)
  }
}

test('Only fully manual headless play can use the acting seat’s sole Continue key', () => {
  const [corp, runner] = work.pairs[0]
  const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
  const match = (presentation: 'full' | 'headless') => new Match(work.seed + '/0', corp, runner,
    undefined, undefined, false, corp.format, timing, presentation)
  const live = match('full'), replay = match('headless')
  const passes = new Set<Side>()
  let optionalPass = false, otherSingleton = false
  for (const step of trace(work.pairs[0], { seed: work.seed, index: 0, mode: 'random', limit: 6000 })) {
    if (step.type !== 'step') continue
    const { side, choice } = step, { actions } = live.project(side)
    const key = replay.soleContinueKey(side)
    const only = actions.length === 1 && actions[0].kind === 'continue'
    assert.equal(key, only ? actions[0].key : undefined)
    assert.equal(replay.soleContinueKey(side === 'corp' ? 'runner' : 'corp'), undefined)
    assert.equal(live.soleContinueKey(side), undefined)
    if (only && !passes.has(side)) {
      passes.add(side)
      for (const seat of ['corp', 'runner'] as const) {
        replay.applyTiming({ side: seat, settings: { manualWindows: false } })
        assert.equal(replay.soleContinueKey(side), undefined)
        replay.applyTiming({ side: seat, settings: { manualWindows: true } })
      }
    }
    optionalPass ||= !only && actions.some(a => a.kind === 'continue')
    otherSingleton ||= !only && actions.length === 1
    replay.apply(side, key ?? actions[choice].key)
    live.apply(side, actions[choice].key)
  }
  assert.equal(passes.size, 2)
  assert.ok(optionalPass && otherSingleton)
  assert.ok(live.winner)
  assert.equal(replay.winner, live.winner)
  assert.equal(replay.soleContinueKey(replay.actingSeat), undefined)
})

for (const version of [2, 6, 7, 8, 9, 10, 11]) for (const forced of [false, true]) {
  if (version >= 10 && !forced) continue
  test('accepted transcript matches policy wire for compact-' + version + ' with forced pass bypass ' + forced, () => {
    const spec = { ...work, games: 1, forced_passes: forced,
      ...(version >= 6 && { live_ice: true, subroutines: true, captions: true, run_history: true }),
      ...(version === 7 && { corp_text: true }), ...(version >= 8 && { access_links: true }),
      ...(version >= 9 && { current_links: true }), ...(version === 10 && { structured_runs: true }),
      ...(version === 11 && { linked_choices: true }) }
    const choices: number[] = []
    // The random deal selects relinked actions, exercising what the next
    // menu remembers even when the referee skipped intermediate Continues.
    const options = { seed: work.seed, index: 0, mode: version >= 9 ? 'random' as const : 'runs' as const, limit: 6000 }
    let steps = 0
    for (const row of trace(work.pairs[0], options)) {
      if (row.type !== 'step') continue
      steps++
      if (forced && row.step && row.actions.length === 1 && row.actions[0].kind === 'continue') continue
      choices.push(row.choice)
    }
    assert.equal(steps > choices.length, forced)
    // Read the real reference transport. The wire counts int16 words, whereas
    // the digest counts bytes. Exclude headers and terminal records.
    const wire = run('policy.ts', spec, Buffer.concat(choices.map(u32)))
    const hash = createHash('sha256')
    let offset = 0
    for (const choice of choices) {
      assert.equal(wire.readUInt32LE(offset), POLICY_MAGIC + 4 * (version - 2) + Number(forced))
      assert.equal(wire.readUInt32LE(offset + 8), 1)
      assert.equal(wire.readUInt32LE(offset + 12), 0)
      assert.equal(wire.readUInt32LE(offset + 16), 0)
      const length = wire.readUInt32LE(offset + 20) * 2
      assert.equal(wire.readUInt32LE(offset + 4), 8 + length)
      hash.update(u32(length)).update(wire.subarray(offset + 24, offset + 24 + length)).update(u32(choice))
      offset += 24 + length
    }
    assert.equal(wire.readUInt32LE(offset + 8), 0)
    assert.equal(wire.readUInt32LE(offset + 12), 1)
    assert.equal(wire.readUInt32LE(offset + 24), steps)
    const passes = forced ? wire.readUInt32LE(offset + 28) : 0
    assert.equal(passes, steps - choices.length)
    assert.equal(wire.length, offset + (forced ? 32 : 28))
    const winner = wire.readUInt32LE(offset + 20) ? 'runner' : 'corp'
    const check = auditor(spec)
    const expected = { deal: 0, digest: hash.digest('hex'), steps, passes, winner }
    assert.deepEqual(check({ deal: 0, choices, complete: true }), expected)
    if (forced) assert.deepEqual(auditor(spec, 'reference')({ deal: 0, choices, complete: true }), expected)
    const round = chunkRound(spec, 1)
    const head = { generation: 1, deal: 0 }
    let at = 0
    while (at + 64 < choices.length) {
      assert.deepEqual(round.accept({ ...head, offset: at, choices: choices.slice(at, at + 64), complete: false }),
        { deal: 0, offset: at + 64 })
      at += 64
    }
    assert.deepEqual(round.accept({ ...head, offset: at, choices: choices.slice(at), complete: true }), expected)
    assert.equal(round.seal(), 1)
    if (version >= 6) {
      const old = auditor({ ...spec, run_history: false, corp_text: false, access_links: false, current_links: false,
        structured_runs: false, linked_choices: false })
      assert.notEqual(old({ deal: 0, choices, complete: true }).digest, expected.digest)
    }
    if (version === 9) {
      const old = auditor({ ...spec, current_links: false })({ deal: 0, choices, complete: true })
      assert.notEqual(old.digest, expected.digest)
      const [corp, runner] = work.pairs[0], history = new RunHistory()
      const previous: Partial<Record<Side, number[]>> = {}
      const reference = createHash('sha256')
      let i = 0, changed = 0
      for (const frame of trace(work.pairs[0], options, v => {
        if (forced && i && v.actions.length === 1 && v.actions[0].kind === 'continue') return 0
        const choice = choices[i++]
        const list = v.side === 'corp' ? runner.cards : corp.cards
        const { base, row } = inspectLinks(v, list, previous[v.side], history)
        const bytes = Buffer.from(words(row).buffer)
        reference.update(u32(bytes.length)).update(bytes).update(u32(choice))
        if ([0, 24, 25].some(k => row.actions[choice][k] !== base.actions[choice][k])) changed++
        previous[v.side] = base.actions[choice]
        return choice
      })) if (frame.type === 'end') assert.equal(frame.winner, winner)
      assert.equal(i, choices.length)
      assert.ok(changed > 0)
      assert.equal(reference.digest('hex'), expected.digest)
    }
    assert.deepEqual(check({ deal: 0, choices, complete: false }), expected)
    const shorter = choices.slice(0, -1)
    assert.equal(check({ deal: 0, choices: shorter, complete: false }).winner, null)
    assert.throws(() => check({ deal: 0, choices: shorter, complete: true }), /Incomplete/)
    assert.throws(() => check({ deal: 0, choices: [...choices, 0], complete: false }), /Extra choice/)
  })
}

test('JSONL requests use the global deal, wrap the registration pair and reset both seats', () => {
  const deal = 3
  const choices: number[] = []
  const hash = createHash('sha256')
  for (const row of trace(work.pairs[1], { seed: work.seed, index: deal, mode: 'runs', limit: 25, tensors: true })) {
    if (row.type !== 'step') continue
    assert.ok(row.tensor)
    const bytes = Buffer.alloc(row.tensor.length * 2)
    row.tensor.forEach((v, i) => bytes.writeInt16LE(v, i * 2))
    hash.update(u32(bytes.length)).update(bytes).update(u32(row.choice))
    choices.push(row.choice)
  }
  const request = { deal, choices, complete: false }
  const blank = { deal: 0, choices: [], complete: false }
  const input = [request, blank, request].map(r => JSON.stringify(r)).join('\r\n')
  const results = run('audit.ts', work, input).toString().trimEnd().split('\n').map(line => JSON.parse(line))
  const expected = { deal, digest: hash.digest('hex'), steps: choices.length, passes: 0, winner: null }
  assert.deepEqual(results, [expected, {
    deal: 0, digest: createHash('sha256').digest('hex'), steps: 0, passes: 0, winner: null,
  }, expected])
})

test('a persistent referee reloads the deal and seals each independent replay count', () => {
  const dir = mkdtempSync(join(tmpdir(), 'trace7-rounds-'))
  const files: string[] = [], lines: unknown[] = [], expected: unknown[] = []
  try {
    for (const generation of [1, 2]) {
      const spec = { ...work, seed: 'round' + generation, pairs: [work.pairs[generation - 1]] }
      const workload = join(dir, generation + '.json')
      const raw = JSON.stringify(spec)
      writeFileSync(workload, raw)
      files.push(workload)
      lines.push({ open: generation, workload })
      expected.push({ opened: generation, schedule: createHash('sha256').update(raw).digest('hex') })
      const choices: number[] = []
      for (const row of trace(spec.pairs[0], { seed: spec.seed, index: 0, mode: 'runs', limit: 6000 })) {
        if (row.type === 'step') choices.push(row.choice)
      }
      const request = { deal: 0, choices, complete: true }
      lines.push(request, { seal: generation })
      expected.push(auditor(spec)(request), { sealed: generation, checked: 1 })
    }
    const flags = 'bun' in process.versions ? [] : ['--experimental-strip-types']
    const cmd = fileURLToPath(new URL('audit.ts', import.meta.url))
    const result = spawnSync(process.execPath, [...flags, cmd, '--persistent'], {
      input: lines.map(r => JSON.stringify(r)).join('\n') + '\n', windowsHide: true,
    })
    assert.equal(result.status, 0, result.stderr.toString())
    assert.deepEqual(result.stdout.toString().trimEnd().split('\n').map(line => JSON.parse(line)), expected)
  } finally {
    for (const file of files) unlinkSync(file)
    rmdirSync(dir)
  }
})

test('report disputed legal prefixes without accepting them as whole games', () => {
  const input = [[0], [2]].map(choices => JSON.stringify({ deal: 1, choices, complete: true })).join('\n')
  const replies = run('audit.ts', work, input, ['--report-mismatch']).toString().trimEnd().split('\n')
  assert.deepEqual(replies.map(line => JSON.parse(line)), [{ deal: 1, mismatch: 1 }, { deal: 1, mismatch: 0 }])
})

function chunks(requests: (workload: string) => unknown[], report = true) {
  const dir = mkdtempSync(join(tmpdir(), 'trace7-chunks-'))
  const workload = join(dir, 'work.json')
  writeFileSync(workload, JSON.stringify(work))
  try {
    const flags = 'bun' in process.versions ? [] : ['--experimental-strip-types']
    const cmd = fileURLToPath(new URL('audit.ts', import.meta.url))
    const input = [{ open: 1, workload }, ...requests(workload)].map(r => JSON.stringify(r)).join('\r\n')
    const args = report ? ['--report-mismatch'] : []
    const result = spawnSync(process.execPath, [...flags, cmd, '--chunks', ...args],
      { input, windowsHide: true, encoding: 'utf8' })
    if (result.error) throw result.error
    return result
  } finally {
    unlinkSync(workload)
    rmdirSync(dir)
  }
}

test('chunk workers isolate deals, acknowledge disputed prefixes and reset at the next generation', () => {
  const choices: number[] = []
  for (const row of trace(work.pairs[0], { seed: work.seed, index: 0, mode: 'runs', limit: 6000 }))
    if (row.type === 'step') choices.push(row.choice)
  const schedule = createHash('sha256').update(JSON.stringify(work)).digest('hex')
  const expected = auditor(work)({ deal: 0, choices, complete: true })
  const first = { generation: 1, offset: 0, complete: false }
  const result = chunks(workload => [
    { ...first, deal: 0, choices: choices.slice(0, 1) },
    { ...first, deal: 1, choices: [2] }, // mismatch at the first decision
    { ...first, deal: 2, choices: [0] },
    { ...first, deal: 3, choices: [2] },
    { ...first, deal: 1, offset: 1, choices: [1, 0] },
    { ...first, deal: 0, offset: 1, choices: choices.slice(1) },
    { generation: 1, deal: 2, offset: 1, retire: true },
    { generation: 1, deal: 3, offset: 1, retire: true },
    { generation: 1, deal: 1, offset: 3, choices: [], complete: true },
    { generation: 1, deal: 0, offset: choices.length, choices: [], complete: true },
    { seal: 1 }, { open: 2, workload },
    { generation: 2, deal: 0, offset: 0, choices, complete: true },
    { seal: 2 },
  ])
  assert.equal(result.status, 0, result.stderr)
  assert.deepEqual(result.stdout.trim().split('\n').map(line => JSON.parse(line)), [
    { opened: 1, schedule }, ...[0, 1, 2, 3].map(deal => ({ deal, offset: 1 })),
    { deal: 1, offset: 3 }, { deal: 0, offset: choices.length },
    { retired: 2, offset: 1 }, { retired: 3, offset: 1 },
    { deal: 1, mismatch: 0 }, expected, { sealed: 1, checked: 2 },
    { opened: 2, schedule }, expected, { sealed: 2, checked: 1 },
  ])
})

test('chunk workers reject outstanding prefixes at seal and EOF, and require opt-in for disputes', () => {
  const head = { generation: 1, deal: 0, offset: 0, choices: [0], complete: false }
  for (const [result, message] of [
    [chunks(() => [head, { seal: 1 }]), /Invalid audit closing/],
    [chunks(() => [head]), /Unsealed audit/],
    [chunks(() => [{ ...head, choices: [2] }], false), /Invalid audit choice/],
  ] as const) {
    assert.notEqual(result.status, 0)
    assert.match(result.stderr, message)
  }
})

test('chunk offsets, envelope and choice bounds stay strict after a discrepancy', () => {
  const bad = { generation: 1, deal: 0, offset: 0, choices: [2], complete: false }
  const retire = { generation: 1, deal: 0, offset: 1, retire: true }
  const attempt = chunkRound(work, 1, true)
  assert.throws(() => attempt.accept({ ...retire, offset: 0 }), /retirement/)
  assert.throws(() => attempt.accept({ ...bad, choices: [2, -1] }), /transcript/)
  assert.throws(() => attempt.accept({ ...bad, choices: [], complete: true }), /transcript/)
  for (const invalid of [
    { generation: 2 }, { generation: true }, { deal: work.games }, { deal: false }, { offset: 0 }, { offset: 2 },
    { digest: 'untrusted' }, { winner: 'corp' }, { retire: true }, { complete: 1 }, { choices: [] },
    { choices: [false] }, { choices: [-1] }, { choices: [0.5] }, { choices: Array(24_000).fill(0) },
  ]) {
    const round = chunkRound(work, 1, true)
    assert.deepEqual(round.accept(bad), { deal: 0, offset: 1 })
    assert.throws(() => round.accept({ ...bad, offset: 1, ...invalid }))
  }
  for (const last of [retire, { ...bad, offset: 1, complete: true }]) {
    const round = chunkRound(work, 1, true)
    round.accept(bad)
    round.accept(last)
    assert.throws(() => round.accept(last), /Closed audit deal/)
    assert.throws(() => round.accept(bad), /Closed audit deal/)
    assert.equal(round.seal(), last === retire ? 0 : 1)
    assert.throws(() => round.accept({ ...bad, deal: 1 }), /Invalid audit chunk/)
  }
})

test('reject malformed or illegal transcripts and bind the chosen index even on the last action', () => {
  const check = auditor(work)
  const req = { deal: 0, choices: [0], complete: false }
  assert.notEqual(check(req).digest, check({ ...req, choices: [1] }).digest)
  for (const deal of [-1, 1.5, work.games])
    assert.throws(() => check({ ...req, deal }), /Invalid audit deal/)
  for (const choice of [-1, 0.5, 2, NaN])
    assert.throws(() => check({ ...req, choices: [choice] }), /Invalid audit choice/)
  assert.throws(() => check({ ...req, choices: Array(24_001).fill(0) }), /Invalid audit transcript/)
  assert.throws(() => check({ ...req, complete: 1 as unknown as boolean }), /Invalid audit transcript/)
  assert.throws(() => auditor({ ...work, pairs: [[work.pairs[0][0], work.pairs[1][1]]] }), /registration/)
  assert.throws(() => auditor({ ...work, run_history: true }), /Invalid audit workload/)
  assert.throws(() => auditor({ ...work, corp_text: true }), /Invalid audit workload/)
  assert.throws(() => auditor({ ...work, access_links: true }), /Invalid audit workload/)
  const history = { ...work, run_history: true, captions: true, live_ice: true, subroutines: true }
  assert.throws(() => auditor({ ...history, access_links: true, corp_text: true }), /Invalid audit workload/)
  assert.throws(() => auditor({ ...history, access_links: 1 as never }), /Invalid audit workload/)
  assert.throws(() => auditor({ ...history, current_links: true }), /Invalid audit workload/)
  assert.throws(() => auditor({ ...history, access_links: true, current_links: 1 as never }), /Invalid audit workload/)
  assert.throws(() => auditor({ ...history, access_links: true, current_links: true, corp_text: true }), /Invalid audit workload/)
  const linked = { ...history, access_links: true, current_links: true, structured_runs: true }
  const choice = { ...linked, structured_runs: false, forced_passes: true, linked_choices: true }
  for (const bad of [{ current_links: false }, { forced_passes: false }, { structured_runs: true },
    { linked_choices: 1 as never }]) assert.throws(() => auditor({ ...choice, ...bad }), /Invalid audit workload/)
  assert.throws(() => auditor(linked), /Invalid audit workload/)
  assert.throws(() => auditor({ ...linked, current_links: false, forced_passes: true }), /Invalid audit workload/)
  assert.throws(() => auditor({ ...linked, forced_passes: true, structured_runs: 1 as never }), /Invalid audit workload/)
})
