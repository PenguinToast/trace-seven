import test from 'node:test'
import assert from 'node:assert/strict'
import { library } from '../../lists.ts'
import { fresh } from '../../ui/campaign/save.ts'
import type { Library } from '../../ui/deckPicker.tsx'
import { reconcile } from '../../ui/profile.ts'

const corp = library['spar-hb']
const runner = library['spar-anarch']

test('Profile sync combines deck deletions, new decks and campaign progress across devices', () => {
  const campaign = fresh()
  const base = { user: 'player', version: 1, data: { custom: { corp, runner, old: corp }, campaign } }
  const data = { custom: { runner, copy: runner }, campaign }
  const next = { ...campaign, line: 3 }
  const remote = { ...base, version: 2, data: { custom: { corp, new: corp }, campaign: next } }
  const result = reconcile({ base, data }, remote)
  assert.deepEqual(result.conflicts, [])
  assert.deepEqual(result.data, { custom: { copy: runner, new: corp }, campaign: next })
})

test('Deleting a deck while another device edits it requires a choice in either direction', () => {
  const base = { user: 'player', version: 1, data: { custom: { corp } } }
  const edited: Library = { corp: { ...corp, name: 'North Tower' } }
  const deleted: Library = {}
  for (const deletedHere of [true, false]) {
    const data = { custom: deletedHere ? deleted : edited }
    const remote = { ...base, version: 2, data: { custom: { runner, ...(deletedHere ? edited : deleted) } } }
    const keepRemote = reconcile({ base, data }, remote)
    const keepLocal = reconcile({ base, data }, remote, true)
    assert.equal(keepRemote.conflicts.length, 1)
    assert.equal(keepRemote.conflicts[0][deletedHere ? 'local' : 'remote'], 'Deleted · ' + corp.name)
    assert.match(keepRemote.conflicts[0][deletedHere ? 'remote' : 'local'], /North Tower/)
    assert.deepEqual(keepRemote.data.custom, remote.data.custom)
    assert.deepEqual(keepLocal.data.custom, { ...data.custom, runner })
  }
})
