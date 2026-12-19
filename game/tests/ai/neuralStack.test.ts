import assert from 'node:assert/strict'
import test from 'node:test'
import { observeCards } from '../../ai/revealed.ts'
import type { Memory } from '../../ai.ts'
import { observeStack, rebaseStack } from '../../bench/neural/stackMemory.ts'
import { placeOnDeck } from '../../engine/cards/shared/deck.ts'
import { fixture, identity, install, start, step } from '../rulings/corpRulingsHelpers.ts'
import { add, fixture as rig, play, put, run } from '../rulings/rigCases.ts'

function preview(first = 'swift', second = 'cleaver') {
  const g = rig()
  put(g, 'prognostic_q_loop')
  add(g, second, 'deck')
  add(g, first, 'deck')
  const prior = observeStack(g.project('runner'))
  run(g)
  g.flags.runs = 1
  play(g.emit('runStart'))
  const known = observeStack(g.project('runner'), prior)
  assert.deepEqual(known.top, [first, second])
  return { g, known }
}

test('A Q-Loop look is private. Draws advance its prefix and silent shuffles expire it once', () => {
  const { g, known } = preview()
  assert.deepEqual(observeStack(g.project('corp')).top, [])
  assert.throws(() => observeStack(g.project('omni')), /seat projection/)
  assert.deepEqual(observeStack(g.project('runner'), known), known)
  play(g.draw('runner', 1))
  const after = observeStack(g.project('runner'), known)
  assert.deepEqual(after.top, ['cleaver'])
  assert.deepEqual(known.top, ['swift', 'cleaver'])
  g.shuffle('runner')
  const empty = observeStack(g.project('runner'), after)
  assert.equal(empty.at, after.at)
  assert.ok(empty.offset > after.offset)
  assert.deepEqual(empty.top, [])
  assert.deepEqual(observeStack(g.project('runner'), empty), empty)
  assert.deepEqual(observeStack(g.project('runner'), known).top, [])
})

test('The two private deck observations stay separate and survive missing captions', () => {
  const { g } = preview('cleaver', 'cleaver')
  const memory: Memory = {}
  const seat = () => ({ ...g.project('runner'), log: [], logMessages: undefined })
  let stack = observeStack(seat())
  observeCards(seat(), memory)
  assert.deepEqual(stack.top, ['cleaver', 'cleaver'])
  assert.deepEqual(memory.revealed?.top, [])
  g.lookAtTop('corp', g.corp.deck.slice(0, 2), { side: 'runner' })
  stack = observeStack(seat(), stack)
  observeCards(seat(), memory)
  assert.deepEqual(stack.top, ['cleaver', 'cleaver'])
  assert.deepEqual(memory.revealed?.top, ['hedge_fund', 'hedge_fund'])
  placeOnDeck(g, g.runner.deck[0], 'bottom')
  observeCards(seat(), memory)
  assert.deepEqual(observeStack(seat(), stack).top, [])
  assert.deepEqual(memory.revealed?.top, ['hedge_fund', 'hedge_fund'])
})

test('Hyoubu reveals the top card to both seats. Grip reveals and unordered tutors give no stack order', () => {
  const g = fixture()
  const id = identity(g, 'hyoubu_institute_absolute_clarity')
  const loop = install(g, 'prognostic_q_loop')
  add(g, 'sure_gamble', 'deck')
  start(g)
  for (const pile of ['grip', 'stack']) {
    step(g, 'ability', id)
    const choice = g.project('corp').actions.find(a => g.playbackMode('corp', a.key) === pile)!
    g.apply('corp', choice.key)
    for (const side of ['corp', 'runner'] as const)
      assert.deepEqual(observeStack(g.project(side)).top, pile === 'stack' ? ['sure_gamble'] : [])
  }
  const before = observeStack(g.project('corp'))
  step(g, 'ability', loop)
  const v = g.project('corp')
  const latest = v.events!.findLast(e => e.kind === 'reveal')
  assert.ok(latest?.kind === 'reveal' && latest.source === 'prognostic_q_loop')
  const again = observeStack(v, { ...before, top: [] })
  assert.deepEqual(again.top, ['sure_gamble'])
  const tutor = { ...v, events: [{ ...latest, source: 'mutual_favor' }] }
  assert.deepEqual(observeStack(tutor, { ...before, top: [] }).top, [])
})

test('Same-size reorder, unexplained movement and dropped transcript invalidate the prefix', () => {
  const { g, known } = preview('cleaver', 'cleaver')
  const v = g.project('runner')
  assert.deepEqual(observeStack({ ...v, runner: { ...v.runner, deck: v.runner.deck - 1 } }, known).top, [])
  assert.deepEqual(observeStack({ ...v, logCount: known.at + v.log.length + 1 }, known).top, [])
  placeOnDeck(g, g.runner.deck[0], 'bottom')
  assert.equal(g.runner.deck.length, known.size)
  assert.deepEqual(observeStack(g.project('runner'), known).top, [])
})

test('A hypothetical branch restores the same seat only, against a fresh transcript cursor', () => {
  const { known } = preview()
  const g = rig()
  add(g, 'cleaver', 'deck')
  add(g, 'swift', 'deck')
  const branch = rebaseStack(g.project('runner'), known)
  assert.deepEqual(branch.top, known.top)
  assert.notEqual(branch.at, known.at)
  assert.throws(() => rebaseStack(g.project('corp'), known), /Incompatible/)
  play(g.draw('runner', 1))
  assert.throws(() => rebaseStack(g.project('runner'), known), /Incompatible/)
  assert.deepEqual(observeStack(g.project('runner'), branch).top, ['cleaver'])
})
