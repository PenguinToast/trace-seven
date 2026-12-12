import assert from 'node:assert/strict'
import { test } from 'node:test'
import { canMove, locate, moveSlot, slots } from '../../puzzles/editorZones.ts'
import { blank } from '../../puzzles/starters.ts'
import { start } from './play.ts'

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
