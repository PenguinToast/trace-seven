import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { cards, validate } from '../../catalog.ts'
import { trace } from './oracle.ts'
import { fullSchedule, replay, schedule } from './policy_probe.ts'
import { matchups, variedPasses } from '../neural/decks.ts'

test('registration shards cover both whole pools once and separate their chance streams', () => {
  const all = [...matchups('standard'), ...matchups('varied')]
  const shards = Array.from({ length: 4 }, (_, i) => fullSchedule('shadow-full', 4, i))
  assert.equal(shards[2].seed, 'shadow-full/2')
  assert.equal(new Set(shards.map(s => s.seed)).size, shards.length)
  assert.equal(shards.reduce((n, s) => n + s.games, 0), all.length)
  assert.deepEqual(all.map((_, i) => shards[i % 4].pairs[Math.floor(i / 4)]), all)
  assert.throws(() => fullSchedule('bad', 4, 4), /shard/)
  assert.throws(() => fullSchedule('bad', all.length + 1, 0), /shard/)
})

function probe(...args: string[]) {
  const flags = 'bun' in process.versions ? [] : ['--experimental-strip-types']
  const script = fileURLToPath(new URL('./policy_probe.ts', import.meta.url))
  const result = spawnSync(process.execPath, [...flags, script, ...args],
    { encoding: 'utf8', windowsHide: true, maxBuffer: 4 * 1024 * 1024 })
  if (result.error) throw result.error
  return result
}

test('each manifest round matches the individual schedule and covers every design', () => {
  const seed = 'train/matched'
  const n = variedPasses + 1 // include a new opponent rotation for the first varied pass
  const result = probe('--seed', seed, '--shards', '1', '--shard', '0', '--rounds', String(n))
  assert.equal(result.status, 0, result.stderr)
  const { rounds }: { rounds: ReturnType<typeof fullSchedule>[] } = JSON.parse(result.stdout)
  assert.equal(rounds.length, n)
  const designs = new Set(Object.keys(cards))
  for (const [i, work] of rounds.entries()) {
    assert.equal(work.seed, seed + '/' + i + '/0')
    assert.equal(work.parallel, 128)
    assert.equal(work.games, 432)
    assert.deepEqual(work.pairs, [...matchups('standard', i), ...matchups('varied', i)])
    const decks = work.pairs.flat()
    for (const deck of decks) assert.deepEqual(validate(deck), [])
    assert.deepEqual(new Set(decks.flatMap(d => [d.identity, ...Object.keys(d.cards)])), designs)
  }
  assert.deepEqual(rounds[0].pairs, fullSchedule(seed, 1, 0).pairs)
  const single = probe('--seed', seed, '--round', String(variedPasses))
  assert.equal(single.status, 0, single.stderr)
  assert.deepEqual(JSON.parse(single.stdout), rounds[variedPasses])
  const part = fullSchedule(seed, 4, 2, variedPasses)
  assert.equal(part.seed, seed + '/' + variedPasses + '/2')
  assert.deepEqual(part.pairs, rounds[variedPasses].pairs.filter((_, i) => i % 4 === 2))
})

test('invalid rounds and partial or ambiguous manifests fail before emitting work', () => {
  for (const round of [-1, 0.5, NaN, 2 ** 53]) assert.throws(() => fullSchedule('bad', 1, 0, round), /round/)
  for (const args of [
    ['--rounds', '2', '--shards', '2', '--shard', '0'],
    ['--rounds', '0', '--shards', '1', '--shard', '0'],
    ['--rounds', '2', '--shards', '1', '--shard', '0', '--round', '1'],
  ]) {
    const result = probe(...args)
    assert.notEqual(result.status, 0)
    assert.match(result.stderr, /Use --rounds/)
    assert.equal(result.stdout, '')
  }
})

test('diagnostic prefixes are incomplete by default and never invent a missing answer', () => {
  const work = schedule('prefix', 1)
  const choices = [[0, 0], []]
  const records = [...replay(work, choices, 0, 1)]
  const end = records.at(-1)!
  assert.ok(end.type === 'end' && end.step === 1 && end.truncated && !end.winner)
  assert.throws(() => [...replay(work, choices, 0)], /Missing or invalid action/)
  assert.throws(() => [...replay(work, choices, 0, 4)], /Missing or invalid action/)
  assert.throws(() => [...replay(work, choices, undefined, 1)], /single deal/)
  assert.throws(() => [...replay(work, choices, 0, 0)], /rule step count/)
})

test('replay requires one complete manual policy trace per scheduled game', () => {
  const work = schedule('replay-a', 1)
  assert.equal(work.games, 2)
  const outcomes: unknown[] = []
  const bypassed: number[][] = []
  const choices = work.pairs.map((pair, index) => {
    const a: number[] = []
    const sent: number[] = []
    bypassed.push(sent)
    for (const row of trace(pair, { seed: work.seed, index, mode: 'economy', limit: 6000 })) {
      if (row.type === 'step') {
        a.push(row.choice)
        if (!row.step || row.actions.length !== 1 || row.actions[0].kind !== 'continue') sent.push(row.choice)
      }
      if (row.type === 'end') outcomes.push(row)
    }
    return a
  })
  function play(picks: number[][], passes = false) {
    const results: unknown[] = []
    for (const row of replay({ ...work, forced_passes: passes }, picks)) {
      if (row.type === 'step') assert.ok(row.tensor?.length)
      if (row.type === 'end') results.push(row)
    }
    return results
  }
  assert.deepEqual(play(choices), outcomes)
  assert.throws(() => play(choices.slice(1)), /registration pair/)
  assert.deepEqual(play(bypassed, true), outcomes)
  assert.ok(bypassed[1].length < choices[1].length)
  const manual = { ...work, forced_passes: true }
  const single = [...replay(manual, bypassed, 1)]
  assert.deepEqual(single.at(-1), outcomes[1])
  assert.equal(single.length, choices[1].length + 2)
  const enriched = { ...manual, live_ice: true, subroutines: true, captions: true, run_history: true }
  // Verification expands every bypassed menu. Its history must agree with
  // an explicitly answered transcript, independent of the live bypass.
  const expanded = [...replay(enriched, bypassed, 1)]
  assert.ok(expanded[0].type === 'game' && expanded[0].tensorProfile === 'manual-compact-6')
  assert.equal(expanded.length, single.length)
  for (const row of replay({ ...enriched, forced_passes: false }, choices, 1)) {
    if (row.type !== 'step') continue
    const prior = expanded[row.step + 1]
    assert.ok(prior.type === 'step')
    assert.deepEqual(row.tensor, prior.tensor)
  }
  assert.throws(() => [...replay({ ...manual, run_history: true }, bypassed, 1)], /requires the full caption profile/)
  assert.throws(() => replay({ ...manual, corp_text: true }, bypassed, 1).next(), /requires run history/)
  const corp = replay({ ...enriched, corp_text: true }, bypassed, 1).next().value
  assert.ok(corp && corp.type === 'game' && corp.tensorProfile === 'manual-compact-7')
  const access = replay({ ...enriched, access_links: true }, bypassed, 1).next().value
  assert.ok(access && access.type === 'game' && access.tensorProfile === 'manual-compact-8')
  const current = { ...enriched, access_links: true, current_links: true }
  const linked = [...replay(current, bypassed, 1)]
  assert.ok(linked[0].type === 'game' && linked[0].tensorProfile === 'manual-compact-9')
  assert.deepEqual(linked, [...replay({ ...current, forced_passes: false }, choices, 1)])
  assert.throws(() => replay({ ...current, structured_runs: true }, bypassed, 1).next(), /requires pass bypass/)
  assert.throws(() => replay({ ...current, linked_choices: true }, bypassed, 1).next(), /requires pass bypass/)
  assert.throws(() => replay({ ...enriched, current_links: true }, bypassed, 1).next(), /require compact 8/)
  assert.throws(() => replay({ ...current, current_links: 1 as never }, bypassed, 1).next(), /require compact 8/)
  assert.throws(() => replay({ ...enriched, access_links: true, corp_text: true }, bypassed, 1).next(), /without Corp text/)
  assert.throws(() => [...replay(manual, bypassed, 2)], /Invalid replay deal/)
  assert.throws(() => play(choices, true), /extra choices|invalid action/)
  assert.throws(() => play([bypassed[0], bypassed[1].slice(0, -1)], true), /Missing or invalid/)
  assert.throws(() => play([choices[0].slice(0, -1), choices[1]]), /Missing or invalid/)
  assert.throws(() => play([[...choices[0], 0], choices[1]]), /extra choices/)
  assert.throws(() => play([[-1], choices[1]]), /invalid action/)
})
