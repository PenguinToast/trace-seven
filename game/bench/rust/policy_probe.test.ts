import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { cards, catalogOnly, validate } from '../../catalog.ts'
import { fullSchedule } from './policy_probe.ts'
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

test('each manifest round covers the Open and starter design pool', () => {
  const seed = 'train/matched'
  const n = variedPasses + 1 // include a new opponent rotation for the first varied pass
  const result = probe('--seed', seed, '--shards', '1', '--shard', '0', '--rounds', String(n))
  assert.equal(result.status, 0, result.stderr)
  const { rounds }: { rounds: ReturnType<typeof fullSchedule>[] } = JSON.parse(result.stdout)
  assert.equal(rounds.length, n)
  const designs = new Set(Object.keys(cards).filter(id => {
    const c = cards[id]
    return c.formats.length ? c.formats.includes('open') : !catalogOnly(c)
  }))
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
