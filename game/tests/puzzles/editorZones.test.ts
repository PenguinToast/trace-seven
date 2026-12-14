import assert from 'node:assert/strict'
import { test } from 'node:test'
import { arrangeZone, canMove, locate, moveSlot, slots } from '../../puzzles/editorZones.ts'
import { abilityKind } from '../../engine/abilityIdentity.ts'
import { blank } from '../../puzzles/starters.ts'
import { validateDraft } from '../../server/puzzleValidation.ts'
import { reopen } from '../engine/restore.ts'
import { move, start } from './play.ts'

test('A facedown Archives copy stays hidden through edits and restore until the Runner breaches', () => {
  const p = blank('runner', s => s)
  p.corp.discard = ['hedge_fund', { id: 'hedge_fund', faceup: false }]
  const edited = arrangeZone(p, 'archives', [1, 0, 'palisade'])
  const g = start(validateDraft(JSON.parse(JSON.stringify(edited))), true)
  for (const match of [g, reopen(g)]) {
    const [hidden, visible] = match.project('corp').corp.discard
    assert.equal(hidden.id, visible.id)
    assert.ok(hidden.facedown)
    assert.deepEqual(match.project('runner').corp.discard.map(c => c.id), [undefined, 'hedge_fund', 'palisade'])
  }
  move(g, 'run', undefined, 'archives')
  assert.equal(g.project('runner').corp.discard[0].id, undefined)
  move(g, 'continue')
  assert.equal(g.flags.archivesFlipped, 1)
  assert.equal(g.project('runner').corp.discard[0].id, 'hedge_fund')
})

test('Earlier actions follow identical copies and their hosts through edits', () => {
  const p = blank('runner', s => s)
  p.rig = ['stargate', 'stargate', 'muse']
  p.abilitiesUsed = [{ copy: 'rig.2', count: 1 }]
  p.flags = { acted: 1, actions: 2, distinct: 2, 'action:credit': 1 }
  const moved = moveSlot(p, 'rig', 1, 'rig/3').puzzle
  const sorted = arrangeZone(moved, 'rig', [1, 0])
  const game = start({ ...p, ...sorted })
  for (const card of game.rig.filter(c => c.id === 'stargate')) {
    assert.equal(game.flags['action:' + abilityKind(card.uid)], card.host ? 1 : undefined)
  }
  const removed = arrangeZone(sorted, 'rig', [1])
  assert.equal(removed.abilitiesUsed, undefined)
  assert.deepEqual(removed.flags, { acted: 1, actions: 1, distinct: 1, 'action:credit': 1 })
})

test('Moving an installed card onto a later sibling preserves the chosen copy and its children', () => {
  const puzzle = blank('runner', s => s)
  const matryoshka = { id: 'matryoshka', hosted: ['matryoshka', { id: 'matryoshka', faceup: false }] }
  puzzle.rig = [matryoshka, 'muse', 'muse']
  assert.ok(canMove(puzzle, 'rig', 0, 'rig/3'))
  const next = moveSlot(puzzle, 'rig', 0, 'rig/3')
  assert.equal(next.zone, 'rig/2')
  assert.deepEqual(slots(next.puzzle, 'rig/1'), [])
  assert.deepEqual(slots(next.puzzle, next.zone), [matryoshka])
  assert.equal(canMove(next.puzzle, next.zone, 0, 'grip'), false)
  assert.equal(canMove(next.puzzle, next.zone, 0, 'rig/2/1'), false)

  const view = start({ ...puzzle, rig: next.puzzle.rig }, true).project('omni')
  const spent = view.rig[1].hosted![0].hosted![1]
  assert.ok(spent.facedown)
  assert.deepEqual(locate(next.puzzle, view, spent.uid), { zone: 'rig/2/1', index: 1 })
})
