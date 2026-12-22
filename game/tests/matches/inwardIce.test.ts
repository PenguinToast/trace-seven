import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'
import { attack as encounter, choose, resolve, site } from './iceFixture.ts'
import { answer, attack, branch, finish, target } from './roots.ts'

test('Brân hosted on Awakening Center skips the inward install and still ends the run', () => {
  const g = fixture(true), center = live(g, 'awakening_center')
  const bran = install(g, 'bran_1_0', 'host/' + center.uid)
  const wall = add(g, 'ice_wall'), barrier = add(g, 'wall_of_static', 'discard')
  attack(g, center)
  answer(g, center, target(bran))
  finish(g)
  assert.equal(bran.zone, 'discard')
  assert.ok(!g.flags.success)
  assert.equal(wall.zone, 'hand')
  assert.equal(barrier.zone, 'discard')
  assert.equal(site(g, center.server).ice.length, 0)
})

test('Nanisivik Grid can install at Archives but cannot install inward from ice in Archives', () => {
  for (const id of ['bran_1_0', 'bloom', 'howler', 'minelayer']) {
    const g = fixture(true), grid = live(g, 'nanisivik_grid')
    const ice = add(g, id, 'discard'), eli = add(g, 'eli_1_0')
    ice.faceup = false
    attack(g, grid)
    answer(g, grid, target(ice))
    branch(g, grid, id === 'bloom' ? '#positive' : '#zero')
    if (id === 'minelayer') answer(g, ice, target(eli))
    finish(g)
    assert.equal(ice.zone, 'discard')
    assert.equal(ice.faceup, true)
    if (id === 'minelayer') assert.equal(site(g, 'archives').ice[0], eli)
    else assert.equal(eli.zone, 'hand')
  }
})

test('Wormhole fires Brân on R&D while Loki installs inward from its own copy of the subroutine', () => {
  for (const ice of ['wormhole', 'loki']) {
    const g = encounter(ice, { neighbors: [{ id: 'rd', ice: ['pup', 'bran_1_0'] }] })
    choose(g, 'bran_1_0')
    if (ice === 'wormhole') choose(g, '#1')
    resolve(g, { 'install-inward-ice-for-free': 'wall_of_static', 'install-replacement': 'decline' })
    const elsewhere = ice === 'wormhole'
    assert.deepEqual(site(g).ice.map(p => p.id), elsewhere ? [ice] : ['wall_of_static', ice])
    assert.deepEqual(site(g, 'rd').ice.map(p => p.id),
      elsewhere ? ['pup', 'wall_of_static', 'bran_1_0'] : ['pup', 'bran_1_0'])
    assert.equal(g.corp.credits, 16)
  }
})

test('Wormhole can fire either of Brân’s end-the-run subroutines without installing ice', () => {
  for (const row of ['#2', '#3']) {
    const g = encounter('wormhole', { neighbors: [{ id: 'rd', ice: ['bran_1_0'] }] })
    choose(g, row)
    resolve(g, { 'install-replacement': 'decline' })
    assert.equal(g.run, undefined)
    assert.deepEqual(site(g, 'rd').ice.map(p => p.id), ['bran_1_0'])
  }
})
