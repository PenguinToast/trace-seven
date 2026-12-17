import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import printed from '../../data/cards.json' with { type: 'json' }
import { registry } from '../../registry.ts'
import { reactionRegistry } from './reactions_registry.ts'

test('native reaction metadata matches the generated snapshot and every printed definition', () => {
  const data = reactionRegistry()
  const snapshot = readFileSync(new URL('./reactions_registry.json', import.meta.url), 'utf8')
  assert.equal(snapshot.replace(/\r\n/g, '\n'), JSON.stringify(data) + '\n')
  // The native catalog loads cards.json directly and never filters by legality.
  const ids = printed.map(p => p.id).sort()
  assert.equal(data.count, ids.length)
  for (const key of ['install', 'encounter', 'rez', 'score', 'steal', 'trash', 'stolenActive'] as const)
    assert.deepEqual(data[key], ids.filter(id => !!registry[id][key]))
  for (const key of ['on', 'when'] as const) {
    const events = new Set(ids.flatMap(id => Object.keys(registry[id][key] ?? {})))
    assert.deepEqual(Object.keys(data[key]), [...events].sort())
    for (const event of events)
      assert.deepEqual(data[key][event], ids.filter(id => !!registry[id][key]?.[event]), key + '.' + event)
  }
})

test('intrinsic effects, stolen text, listeners and conditions stay independent', () => {
  const { install, score, steal, trash, stolenActive, on, when } = reactionRegistry()
  assert.ok(install.includes('living_mural') && !on.install.includes('living_mural'))
  assert.ok(on.install.includes('lilypad') && !install.includes('lilypad'))
  assert.ok(!install.includes('azimat'))
  assert.ok(score.includes('send_a_message') && steal.includes('send_a_message'))
  assert.ok(!on.steal.includes('send_a_message') && !stolenActive.includes('send_a_message'))
  assert.ok(stolenActive.includes('project_vacheron') && !steal.includes('project_vacheron'))
  assert.ok(on.steal.includes('hermes') && !when.steal.includes('hermes'))
  assert.ok(when.steal.includes('cacophony') && on.steal.includes('cacophony'))
  assert.ok(trash.includes('vaporframe_fabricator') && !on.trash.includes('vaporframe_fabricator'))
  assert.ok(trash.includes('steelskin_scarring'))
  assert.ok(when.selfTrash.includes('steelskin_scarring') && !on.selfTrash?.includes('steelskin_scarring'))
  // Banned cards remain playable in the Open and mixed-deck experiments.
  assert.ok(on.fullBreak.includes('bukhgalter') && !on.break.includes('bukhgalter'))
})
