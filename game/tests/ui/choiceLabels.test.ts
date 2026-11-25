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

test('Break options preserve the original subroutine positions and skip broken copies', () => {
  const g = fixture()
  const p = live(g, 'kessleroid', 'rd')
  const v = g.project('runner')
  v.run = { server: 'rd', position: 1, phase: 'encounter-ice', ice: p.uid }
  v.prompt = 'Break a subroutine · Kessleroid'
  const ice = v.servers.flatMap(s => s.ice).find(f => f.uid === p.uid)!
  const end = { label: 'End the run.', broken: false, fired: false }
  ice.subs = [end, { ...end, broken: true }, end]
  const actions = ['a', 'b'].map(key => ({ kind: 'choice', label: '↳ End the run.', key }))
  assert.deepEqual([...choiceLabels(v, actions).values()], ['Subroutine 1', 'Subroutine 3'])
  // If a printed-break limit removes an option, the projection may not identify which one.
  ice.subs[1].broken = false
  assert.deepEqual([...choiceLabels(v, actions).values()], ['Option 1', 'Option 2'])
})
