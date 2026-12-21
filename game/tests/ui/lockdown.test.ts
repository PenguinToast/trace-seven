import assert from 'node:assert/strict'
import test from 'node:test'
import { english } from '../../engine/messages.ts'
import { cards } from '../../catalog.ts'
import { currentRule } from '../../ui/table/currentRules.ts'
import { activeCurrent, activeLockdown } from '../../ui/table/lockdown.ts'
import { add, exercise, fixture, install, start, step } from '../rulings/corpRulingsHelpers.ts'

test('SYNC covers new servers, lasts through the Runner turn and clears when the operation leaves play', () => {
  const g = fixture()
  const p = add(g, 'sync_rerouting')
  start(g)
  assert.equal(activeLockdown(g.project('corp')), undefined)
  step(g, 'play', p)
  const site = install(g, 'nico_campaign', 'new').server!
  for (const kind of ['credit', 'credit', 'end-turn', 'select']) step(g, kind)
  const v = g.project('runner')
  const lockdown = activeLockdown(v)!
  assert.equal(lockdown.face.uid, p.uid)
  assert.deepEqual(lockdown.servers, new Set(['hq', 'rd', 'archives', site]))
  for (let i = 0; i < 4; i++) step(g, 'credit')
  step(g, 'end-turn')
  assert.equal(activeLockdown(g.project('runner')), undefined)
  assert.deepEqual(activeLockdown(v), lockdown)
})

test('Argus and NEXT follow ice protection even when the Runner cannot see the ice', () => {
  for (const id of ['argus_crackdown', 'next_activation_command']) {
    const g = fixture()
    const ice = install(g, 'whitespace', 'hq')
    exercise(g.operation(add(g, id), 0))
    assert.deepEqual(activeLockdown(g.project('runner'))!.servers, new Set(['hq']))
    exercise(g.trashMany([ice], 'game'))
    install(g, 'palisade', 'rd')
    assert.deepEqual(activeLockdown(g.project('runner'))!.servers, new Set(['rd']))
  }
})

test('Hyoubu follows only the public server choice of this copy, never a disappeared remote', () => {
  const g = fixture()
  const ice = install(g, 'whitespace', 'new')
  const p = add(g, 'hyoubu_precog_manifold')
  start(g)
  step(g, 'play', p)
  assert.equal(activeLockdown(g.project('runner'))!.servers.size, 0)
  g.apply('corp', g.project('corp').actions.find(a => a.mode === ice.server)!.key)
  const v = g.project('runner')
  const other = { ...v.choices![0], source: 'old-copy', server: 'hq' }
  const lockdown = activeLockdown({ ...v, choices: [other, ...v.choices!] })!
  assert.deepEqual(lockdown.servers, new Set([ice.server]))
  assert.match(english(lockdown.trigger), /Server 1/)
  exercise(g.trashMany([ice], 'game'))
  assert.equal(activeLockdown(g.project('runner'))!.servers.size, 0)
})

test('NAPD warns about the steal cost without marking the location of agendas in either seat', () => {
  const g = fixture()
  install(g, 'offworld_office', 'new').counters.advancement = 2
  install(g, 'nico_campaign', 'new')
  exercise(g.operation(add(g, 'napd_cordon'), 0))
  const lockdown = activeLockdown(g.project('runner'))!
  assert.equal(lockdown.servers.size, 0)
  assert.deepEqual(activeLockdown(g.project('corp')), lockdown)
})

test('Each Current has a reminder and both seats see the steal tax for the active printing', () => {
  for (const card of Object.values(cards)) {
    if (card.subtypes.includes('current')) assert.ok(currentRule(card.id), card.id)
  }
  const g = fixture()
  for (const id of ['predictive_algorithm', 'reboot_predictive_algorithm']) {
    const current = add(g, id)
    exercise(g.operation(current, 0))
    for (const seat of ['corp', 'runner'] as const) {
      const shown = activeCurrent(g.project(seat))!
      assert.equal(shown.uid, current.uid)
      assert.equal(currentRule(shown.id!)[1].args?.[0], g.mod('stealCost'))
    }
  }
})
