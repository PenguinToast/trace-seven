import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { brotliDecompressSync } from 'node:zlib'
import { catalog } from '../../engine/effects.ts'
import { selectionKey } from '../../engine/decisionIdentity.ts'
import { english } from '../../engine/messages.ts'
import { moveMessage, playedMove } from '../../engine/playbackMove.ts'
import { visibleMove } from '../../engine/playback.ts'
import { decision, inventory, observe, position, rejectInvalidChildren } from '../recovery/continuation.mjs'

// Only successor deltas use today's writer. Each starting position comes
// from reviewed release bytes, independently of any earlier answer here.
const bytes = readFileSync(new URL('../recovery/positions.br', import.meta.url))
const samples: { match?: { cardPoolVersion?: number } }[] = JSON.parse(brotliDecompressSync(bytes).toString())
// Three pre-release fixture batches (454b6bca3, 8cf0cfd5f, 6993964d4)
// predate position pins. Supply their original pool via match metadata.
// Keep deployed samples unpinned and every encoded frame unchanged.
for (let i = 580; i < 1718; i++) {
  const { match } = samples[i]
  if (match) match.cardPoolVersion ??= i < 769 ? 2 : i < 1117 ? 3 : 4
}
type Case = { ids: string[]; source: string; expected: { line?: string; covered?: string[]; settled?: unknown } }
const cases: Case[] = JSON.parse(readFileSync(new URL('../recovery/cases.json', import.meta.url), 'utf8'))
const baseline = JSON.parse(readFileSync(new URL('../recovery/coverage.json', import.meta.url), 'utf8'))

test('every registered decision, ability and mechanic has reviewed recovery coverage at its recorded level', () => {
  assert.equal(samples.length, cases.length)
  const { cards, choices, mechanics } = catalog()
  const actual = inventory(cases)
  assert.deepEqual(actual, baseline, 'Review changes in recovery coverage separately from outcome changes')
  assert.deepEqual(Object.keys(actual.decisions), [...new Set(choices.map(selectionKey))].sort())
  assert.deepEqual(Object.keys(actual.abilities), [...cards].sort())
  // Isolated AI simulations never enter a saved game.
  assert.deepEqual(Object.keys(actual.mechanics), mechanics.filter(m => m !== 'phase-analysis').sort())
  assert.deepEqual(cases.flatMap(c => c.expected.line ?? []).sort(), ['installs', 'psi', 'smc', 'trace', 'tributary', 'tyr', 'warehouse'])
  for (const id of ['tyr', 'tributary', 'self_modifying_code', 'humanoid_resources']) assert.equal(actual.abilities[id], 'history')
  for (const id of ['psi', 'trace', 'encounter', 'subroutine']) assert.equal(actual.mechanics[id], 'history')
  for (const [id, level] of Object.entries(actual.decisions)) {
    if (id.startsWith('@ice/trash-runner-card/')) assert.ok(level === 'history' || level === 'match', id)
  }
  // Any printed progress observed at a nested decision must be exercised
  // through the enclosing match, even when another sample settles it inline.
  for (const [id, level] of Object.entries(actual.abilities)) assert.notEqual(level, 'isolated', id)
  for (const [id, level] of Object.entries(actual.mechanics)) {
    // Historical Evidence offered a second chance to exit at turn end.
    if (id !== 'extraction') assert.notEqual(level, 'isolated', id)
  }
})

// Each batch must exercise the complete set of its registered owners,
// including progress which only appears after answering a nested choice.
for (let start = 0; start < cases.length; start += 24) {
  const end = Math.min(cases.length, start + 24)
  test('reject impossible, duplicated or missing owners in frozen samples ' + (start + 1) + '–' + end, { timeout: 30000 }, () => {
    const ids = cases.slice(start, end).flatMap(c => c.expected.covered ?? c.ids)
    const owners = ids.filter(id => !id.includes('/')).map(id => id.replace(/^settle:/, ''))
    assert.deepEqual(rejectInvalidChildren(samples.slice(start, end)), [...new Set(owners)].sort())
  })
}

// This archived menu was fingerprinted in display order. Renaming or
// regrouping its buttons cannot change the recovered rule position.
test('an older decision retains its frozen observation after menu changes', () => {
  const i = cases.findIndex(c => c.ids[0] === 'targeted_marketing/runner-card')
  assert.ok(i >= 0)
  const game = decision(samples[i])
  const before = position(game)
  const menu = game['current'].options
  assert.ok(menu.length > 50)
  menu.reverse()
  for (const option of menu) option.label = 'Choose'
  assert.equal(position(game), before)
})

function verify(index: number) {
  const { ids, source, expected } = cases[index]
  const label = 'sample ' + (index + 1) + ' from ' + source + ' (' + ids.join(', ') + ')'
  try {
    assert.deepEqual(observe(samples[index], ids), expected)
  } catch (error) {
    if (error instanceof Error) error.message = label + '\n' + error.message
    throw error
  }
}

// These groups deliberately measure different guarantees. A direct prompt
// answer or synchronous return value cannot replace a playable match fork.
const cold: number[] = [], isolated: number[] = [], settlements: number[] = []
for (const [index, { expected }] of cases.entries()) {
  if (expected.line) test('full frozen opening and delta history for ' + expected.line, { timeout: 30000 }, () => verify(index))
  else if (expected.covered) cold.push(index)
  else if ('settled' in expected) settlements.push(index)
  else isolated.push(index)
}

// Limit batch size for the per-test time limit on Bun workers.
for (const [title, indices] of Object.entries({
  'cold match forks through the next action or victory': cold,
  'isolated decisions': isolated,
  'synchronous settlement probes': settlements,
})) {
  for (let offset = 0; offset < indices.length; offset += 12) {
    const chunk = indices.slice(offset, offset + 12)
    test(title + ' ' + (offset + 1) + '–' + (offset + chunk.length), () => chunk.forEach(verify))
  }
}

test('replay choices use the private reveal without tracking a facedown copy', () => {
  for (const [id, option, mode, caption] of [
    ['nightmare_archive/negative-point-or-core-damage', 'score', 'score', 'Nightmare Archive · Add to score area · −1 point'],
    ['nightmare_archive/negative-point-or-core-damage', 'damage', 'damage', 'Nightmare Archive · Suffer 1 core damage'],
    ['business_as_usual/advance-or-clear-virus-counters', 'remove-virus', 'remove-virus-none',
      'Business As Usual · Remove virus counters (none on the board)'],
  ]) {
    const game = decision(samples[cases.findIndex(row => row.ids[0] === id)])
    const frame = game.frame(false), actor = game.actingSeat
    const view = frame[actor], index = view.actions.findIndex(a => a.mode === option)
    const action = view.actions[index], key = action.key
    action.label = 'An obsolete translation'
    delete action.labelMessage
    const move = playedMove(view, key, {}, actor, game.playbackMode(actor, key))
    assert.ok(move.kind === 'choice' && move.mode === mode)
    assert.equal(english(moveMessage(move)), caption)
    assert.deepEqual(visibleMove(move, actor === 'corp' ? 'runner' : 'corp'), { kind: 'private', actor })
    if (option === 'remove-virus') {
      const host = view.servers.flatMap(site => site.root)[0] ?? view.rig[0]
      host.hosted = [{ uid: 'installed', hostedState: 'installed', counters: { virus: 1 } }]
      assert.equal(english(moveMessage(playedMove(view, key))), 'Business As Usual · Remove all virus counters from 1 card')
    } else {
      assert.deepEqual(move.source, { id: 'nightmare_archive' })
      const focus = view.focus!
      assert.ok(focus.facedown)
      delete focus.id
      const hidden = playedMove(view, key)
      assert.ok(hidden.kind === 'choice')
      assert.deepEqual(hidden.source, { server: 'remote2', zone: 'root', position: 1 })
    }
  }
})
