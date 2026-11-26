import test from 'node:test'
import assert from 'node:assert/strict'
import { choiceLabels } from '../../ui/table/choiceLabels.ts'
import { fixture, install, live } from '../rulings/corpRulingsHelpers.ts'

test('Two hosted actions identify their hosts without naming unrezzed ice', () => {
  const g = fixture()
  const hidden = install(g, 'palisade', 'hq')
  const known = live(g, 'whitespace', 'rd')
  const actions = [hidden, known].map((host, i) => {
    const hush = install(g, 'hush')
    hush.host = host
    return { card: hush.uid, label: 'Move Hush to different ice', kind: 'ability', key: String(i) }
  })
  const v = g.project('runner')
  const labels = choiceLabels(v, actions)
  assert.equal(labels.get(actions[0]), 'HQ · ice 1 · hosted')
  assert.equal(labels.get(actions[1]), 'R&D · ice 1 · on Whitespace')
  assert.equal(choiceLabels(v, [actions[0]]).size, 0)
})

test('Duplicate break options keep their original positions when some copies cannot be broken', () => {
  const v = fixture().project('runner')
  const actions = [2, 0].map(subIndex => ({ kind: 'choice', label: 'End the run', key: String(subIndex), subIndex }))
  assert.deepEqual([...choiceLabels(v, actions).values()], ['Subroutine 3', 'Subroutine 1'])
})
