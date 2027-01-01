import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { hosting, supported } from '../../registry.ts'
import { authorCardCounts } from '../../puzzles/author.ts'
import { eligible, hasRoom, moveSlot, replaceZone, setupSelection, setupZones } from '../../puzzles/editorZones.ts'
import { hostRule } from '../../puzzles/hosting.ts'
import { puzzleIntelFacts } from '../../puzzles/intel.ts'
import { puzzleDecks, tableInventory } from '../../puzzles/setup.ts'
import { blank } from '../../puzzles/starters.ts'
import { setupPile } from '../../puzzles/zones.ts'
import type { Puzzle } from '../../puzzles/types.ts'

test('all published setup hosts reach the picker, deck inventory and nested clue after reopening', () => {
  const start = blank('runner', key => key)
  const ice = [...supported].filter(id => cards[id].type === 'ice')
  const groups = [...hosting.groups, [ice, hosting.ice] as const]
  for (const [ids, rule] of groups) {
    const candidates = rule.cards ?? [...supported].filter(id =>
      cards[id].side === rule.side && cards[id].type !== 'identity')
    for (const id of ids) {
      const host = cards[id]
      // Identity and score-area slots cannot have children in a setup.
      if (host.type === 'identity') continue
      const zone = host.side === 'runner' ? 'rig' : host.type === 'ice' ? 'ice.remote1' : 'root.remote1'
      const child = candidates[0]
      const placed = replaceZone(start, zone, [host.type === 'ice' ? { id, rezzed: false } : id])
      const path = zone + '/1'
      assert.ok(setupZones(placed).includes(path), id)
      for (const candidate of candidates) assert.ok(eligible(placed, path, cards[candidate]), id + ' / ' + candidate)
      assert.ok(!eligible(placed, path, cards[rule.side === 'corp' ? 'sure_gamble' : 'hedge_fund']))
      const filled = replaceZone(placed, path, [child])
      const restored = JSON.parse(JSON.stringify(filled)) as Puzzle
      assert.deepEqual(setupPile(restored, setupSelection(restored, path)), [child], id)
      assert.equal(puzzleDecks(restored)[rule.side].cards[child], child === id ? 2 : 1, id)
      assert.deepEqual(authorCardCounts(restored), { total: 4, installed: rule.installed ? 2 : 1 }, id)
      if (rule.limit === 1) assert.ok(!hasRoom(restored, path), id)
    }
  }
})

test('NetChip accepts a program in either rig order and Awakening Center keeps the Runner’s nested trojan', () => {
  const p: Puzzle = {
    ...blank('corp', key => key),
    rig: ['netchip', 'netchip', 'garrote'],
    servers: [{ id: 'rd', root: [{ id: 'awakening_center', rezzed: true }] }],
  }
  for (const path of ['rig/1', 'rig/2']) {
    assert.ok(eligible(p, path, cards.garrote))
    assert.ok(!eligible(p, path, cards.sure_gamble))
    const { puzzle } = moveSlot(p, 'rig', 2, path)
    assert.deepEqual(authorCardCounts(puzzle), { installed: 4, total: 6 })
    assert.deepEqual(puzzleDecks(puzzle).runner.cards, { netchip: 2, garrote: 1 })
    assert.ok(!hasRoom(puzzle, path))
  }

  assert.ok(eligible(p, 'root.rd/1', cards.eli_1_0))
  assert.ok(!eligible(p, 'root.rd/1', cards.ice_wall))
  const withIce = replaceZone(p, 'root.rd/1', [{ id: 'eli_1_0', rezzed: true }])
  assert.ok(eligible(withIce, 'root.rd/1/1', cards.botulus))
  const nested = replaceZone(withIce, 'root.rd/1/1', [{ id: 'botulus', counters: { virus: 3 } }])
  assert.deepEqual(tableInventory(nested), {
    corp: ['awakening_center', 'eli_1_0'], runner: ['netchip', 'netchip', 'garrote', 'botulus'], installed: 6,
  })
  nested.intel = [{ zone: 'root', server: 'rd', hosts: [{ position: 1 }, { position: 1 }], counter: 'virus' }]
  const [fact] = puzzleIntelFacts(nested)
  assert.ok(fact.kind === 'counter' && fact.value === 3)
  assert.doesNotMatch(JSON.stringify(fact), /awakening_center|eli_1_0/)
})

test('face, capacity and child restrictions distinguish an attachment from storage', () => {
  assert.equal(hostRule('street_peddler')?.face, 'down')
  assert.equal(hostRule('matryoshka')?.face, 'either')
  assert.equal(hostRule('tithonium'), undefined)
  assert.ok(hostRule({ id: 'tithonium', rezzed: false })?.installed)
  const p: Puzzle = {
    ...blank('runner', key => key),
    rig: [{ id: 'madani', hosted: ['cleaver'] }, 'dhegdheer', 'cleaver'],
  }
  assert.ok(eligible(p, 'rig/2', cards.unity))
  assert.ok(eligible(p, 'rig/3', cards.gebrselassie))
  assert.deepEqual(setupPile(p, { zone: 'rig', hosts: [{ position: 1 }] }), ['cleaver'])
  assert.equal(setupPile(p, { zone: 'rig', hosts: [{ position: 1 }], counter: 'power' }), undefined)
  assert.ok(!setupZones(p).includes('rig/1/1'))
})

test('the host has a separate limit from a top-level pile and the installed inventory', () => {
  const p: Puzzle = {
    ...blank('runner', key => key),
    rig: [{ id: 'madani', hosted: Array(30).fill('cleaver') }],
  }
  assert.ok(hasRoom(p, 'rig/1'))
  assert.deepEqual(authorCardCounts(p), { installed: 1, total: 33 })
  assert.ok(!hasRoom(replaceZone(p, 'rig/1', Array(50).fill('cleaver')), 'rig/1'))
  const full = replaceZone(p, 'rig', [{ id: 'scheherazade', hosted: Array(49).fill('cleaver') }])
  assert.ok(!hasRoom(full, 'rig/1'))
})
