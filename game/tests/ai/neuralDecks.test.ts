import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import test from 'node:test'
import { matchups, variedPasses } from '../../bench/neural/decks.ts'
import registrations from '../../bench/worlds2026/swiss.json' with { type: 'json' }
import { cards, fixedList, validate, type Deck } from '../../catalog.ts'
import { library } from '../../lists.ts'

const key = (deck: Deck) => JSON.stringify([deck.identity, Object.entries(deck.cards).sort()])
const swiss = Object.values(registrations) as Deck[]
const heldOut = new Set(swiss.map(key))

test('Every training round covers its whole legal pool and excludes Swiss registrations', () => {
  for (const pool of ['standard', 'open', 'all', 'varied'] as const) {
    const full = pool === 'all' || pool === 'varied'
    const expected = Object.values(cards).filter(c => full ? (!c.formats.length && c.set !== 'terminal_directive_campaign') || c.formats.includes('open') : c.formats.includes(pool))
    for (let round = 0; round < (pool === 'varied' ? variedPasses : 2); round++) {
      const seen = new Set<string>()
      for (const [corp, runner] of matchups(pool, round)) {
        assert.equal(corp.side, 'corp')
        assert.equal(runner.side, 'runner')
        assert.equal(corp.format, runner.format)
        if (fixedList(corp.format)) assert.ok(full)
        else assert.equal(corp.format, full ? 'open' : pool)
        for (const deck of [corp, runner]) {
          assert.deepEqual(validate(deck), [], deck.name)
          assert.ok(!heldOut.has(key(deck)), deck.name)
          seen.add(deck.identity)
          for (const id of Object.keys(deck.cards)) seen.add(id)
        }
      }
      assert.deepEqual(seen, new Set(expected.map(c => c.id)))
    }
  }
})

const varied = Array.from({ length: variedPasses }, (_, i) => matchups('varied', i))

test('Every constructed design gets at least three distinct legal contexts across the varied passes', t => {
  const decks = new Map<string, Deck>()
  for (const pairs of varied) {
    assert.equal(pairs.length, varied[0].length)
    for (const d of pairs.flat()) if (!fixedList(d.format)) decks.set(key(d), d)
  }
  const appearances = new Map<string, number>()
  for (const d of decks.values()) for (const id of [d.identity, ...Object.keys(d.cards)])
    appearances.set(id, (appearances.get(id) ?? 0) + 1)
  for (const c of Object.values(cards)) if (c.formats.includes('open'))
    assert.ok((appearances.get(c.id) ?? 0) >= 3, c.id)
  const next = matchups('varied', variedPasses)
  const pairKey = (pair: Deck[]) => pair.map(key).join('/')
  const original = new Set(varied[0].map(pairKey))
  for (const pair of next) if (!fixedList(pair[0].format)) assert.ok(!original.has(pairKey(pair)))
  t.diagnostic(`${varied.length} passes of ${varied[0].length} games, ${decks.size} distinct constructed lists`)
})

test('Both teaching identities play only their matching fixed lists', () => {
  const lessons = ['starter', 'boosted'].map(f => [library[f + '-corp'], library[f + '-runner']])
  assert.deepEqual(matchups('starter'), lessons)
  assert.deepEqual(matchups('all').filter(pair => fixedList(pair[0].format)), lessons)
})

test('Swiss rotation visits every held-out pairing once before repeating', () => {
  for (const deck of matchups('swiss').flat()) {
    assert.equal(deck.format, swiss.every(d => !validate({ ...d, format: 'standard' }).length) ? 'standard' : 'open')
    assert.deepEqual(validate(deck), [], deck.name)
  }
  const count = (side: Deck['side']) => swiss.filter(d => d.side === side).length
  const rounds = Math.min(count('corp'), count('runner'))
  const pairs = new Set<string>()
  for (let round = 0; round < rounds; round++) {
    const schedule = matchups('swiss', round)
    assert.equal(schedule.length, Math.max(count('corp'), count('runner')))
    assert.deepEqual(new Set(schedule.flat().map(key)), heldOut)
    for (const [corp, runner] of schedule) pairs.add(key(corp) + key(runner))
  }
  assert.equal(pairs.size, count('corp') * count('runner'))
  assert.deepEqual(matchups('swiss', rounds), matchups('swiss'))
})

// A family is a complete set of agenda or icebreaker titles. Neither
// changing quantities nor changing identity can evade this check.
function family(d: Deck) {
  return Object.keys(d.cards).filter(id => d.side === 'corp'
    ? cards[id].type === 'agenda' : cards[id].subtypes.includes('icebreaker')).sort().join('/')
}

test('Unseen Standard packages stay separate from previous schedules, Swiss and other families', t => {
  const history = [...matchups('all'), ...matchups('standard'), ...varied.flat(), ...matchups('swiss')].flat()
  const known = new Set(history.map(family))
  const packages = new Map<string, string>()
  const roles = new Map<string, string>()
  const previous = [...new Set(history)].map(d => ({ d, size: Object.values(d.cards).reduce((a, b) => a + b) }))
  for (const pool of ['dev', 'confirm'] as const) {
    const decks = matchups(pool).flat()
    const hash = createHash('sha256')
    let closest = 0
    assert.equal(new Set(decks.map(key)).size, 48)
    assert.equal(new Set(decks.map(d => cards[d.identity].faction)).size, 7)
    for (const d of decks) {
      hash.update(key(d))
      assert.equal(d.format, 'standard')
      assert.deepEqual(validate(d), [], d.name)
      assert.equal(roles.get(d.identity) ?? pool, pool, 'Identity crosses splits: ' + d.identity)
      roles.set(d.identity, pool)
      const group = family(d)
      assert.ok(group && !known.has(group), d.name + ' uses a known package')
      const label = d.name.slice(0, -2)
      assert.equal(packages.get(group) ?? label, label, 'Shared package: ' + group)
      packages.set(group, label)
      const size = Object.values(d.cards).reduce((a, b) => a + b)
      const entries = Object.entries(d.cards)
      for (const other of previous) {
        if (other.d.side !== d.side || other.d.name.slice(0, -2) === label) continue
        let common = 0
        for (const [id, n] of entries) common += Math.min(n, other.d.cards[id] ?? 0)
        const overlap = common / Math.min(size, other.size)
        assert.ok(overlap <= 0.75, d.name + ' overlaps ' + other.d.name)
        closest = Math.max(closest, overlap)
      }
      previous.push({ d, size })
    }
    t.diagnostic(`${pool} max copy overlap ${(100 * closest).toFixed(2)}%, ordered lists SHA-256 ${hash.digest('hex')}`)
  }
  assert.equal(packages.size, 48)
  assert.equal(new Set(packages.values()).size, packages.size)
})

test('The first 144 deals cross every family and 576 cross every full list per split', () => {
  for (const pool of ['dev', 'confirm'] as const) {
    const schedule = Array.from({ length: 24 }, (_, round) => matchups(pool, round)).flat()
    assert.equal(schedule.length, 576)
    assert.equal(new Set(schedule.slice(0, 144).map(pair => pair.map(family).join('|'))).size, 144)
    assert.equal(new Set(schedule.map(pair => pair.map(key).join('|'))).size, 576)
    assert.deepEqual(matchups(pool, 24), matchups(pool))
  }
})
