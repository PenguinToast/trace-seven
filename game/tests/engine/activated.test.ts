import test from 'node:test'
import assert from 'node:assert/strict'
import { english } from '../../engine/messages.ts'
import { registry } from '../../registry.ts'
import { add, fixture, next, play, put } from '../rulings/rigCases.ts'

test('A blocked mode explains its own requirement while the other mode stays legal', () => {
  const g = fixture()
  const p = put(g, 'no_free_lunch')
  const ability = registry[p.id].abilities!
  const modes = () => ability(g, p, 'runner', 'action').map(a => a.abilityMode)
  const blocked = () => ability.unavailable(g, p, 'runner', 'action')
  assert.deepEqual(modes(), ['gain'])
  const unavailable = blocked()
  assert.equal(unavailable.length, 1)
  assert.equal(english(unavailable[0].reason), 'The Runner must be tagged.')
  assert.equal(english(unavailable[0].terms.effect), 'Remove 1 tag')
  assert.deepEqual(ability.unavailable(g, p, 'corp', 'action'), [])
  g.runner.tags++
  assert.deepEqual(modes(), ['gain', 'remove-tag'])
  assert.deepEqual(ability(g, p, 'runner', 'action')[1].terms, unavailable[0].terms)
  assert.deepEqual(blocked(), [])
})

test('Either player can use Détente with two hosted cards and a click on their own turn', () => {
  const g = fixture()
  const p = put(g, 'detente')
  const ability = registry[p.id].abilities!
  g.host(p, add(g, 'hedge_fund'))
  for (const side of ['corp', 'runner'] as const) {
    assert.equal(ability(g, p, side, 'action').length, 0)
    assert.deepEqual(ability.unavailable(g, p, side, 'action').map(a => english(a.reason)), ['Requires 2 hosted cards.'])
  }
  g.host(p, add(g, 'hedge_fund'))
  g.corp.clicks = 0
  assert.equal(ability(g, p, 'runner', 'action-only').length, 1)
  assert.deepEqual(ability.unavailable(g, p, 'runner', 'action-only'), [])
  assert.equal(ability(g, p, 'corp', 'action').length, 0)
  assert.match(english(ability.unavailable(g, p, 'corp', 'action')[0].reason), /1\[click\].*0\[click\]/)
  assert.deepEqual(ability.unavailable(g, p, 'runner', 'response').map(a => english(a.reason)), ['Only as an action on your turn.'])
})

test('A hidden face has neither a flip action nor a blocked action on the other face', () => {
  const g = fixture('earth_station_sea_headquarters')
  const p = g.corp.identity
  const ability = registry[p.id].abilities!
  assert.equal(ability(g, p, 'corp', 'action').length, 1)
  p.marks.face = 1
  assert.deepEqual(ability(g, p, 'corp', 'action'), [])
  assert.deepEqual(ability.unavailable(g, p, 'corp', 'closed'), [])
})

test('Madani only quotes a hosted target while the installation is legal', () => {
  const g = fixture()
  const p = put(g, 'madani')
  g.host(p, add(g, 'cleaver'))
  const ability = registry[p.id].abilities!
  const offer = ability(g, p, 'runner', 'action').find(a => a.abilityMode === 'install')!
  assert.equal(english(offer.terms!.effect), 'Install Cleaver')
  p.marks.used = g.serial
  const blocked = ability.unavailable(g, p, 'runner', 'action').find(a => a.terms.cue === 'install')!
  assert.equal(english(blocked.terms.effect), 'Install a hosted card')
  assert.equal(english(blocked.reason), 'Already used this turn.')
  assert.deepEqual(ability.unavailable(g, p, 'corp', 'closed'), [])
})

test('A public payout uses the current balance in both states without changing the printed action', () => {
  const g = fixture()
  const p = put(g, 'telework_contract')
  p.counters.credit = 1
  const ability = registry[p.id].abilities!
  const [offer] = ability(g, p, 'runner', 'action')
  p.marks.used = g.serial
  const [blocked] = ability.unavailable(g, p, 'runner', 'action')
  assert.deepEqual(blocked.terms, offer.terms)
  assert.equal(english(blocked.terms.effect), 'Take 1₡')
  assert.equal(english(ability.turnActions![0].label!), 'Take 3₡')
})

test('Empty Cataloguer and Nga cannot spend power or replace a breach', () => {
  const g = fixture()
  const cataloguer = put(g, 'cataloguer')
  const nga = put(g, 'nga')
  cataloguer.counters.power = 0
  delete nga.counters.power
  play(g.makeRun('rd'), d => {
    assert.notEqual(d.focus, cataloguer)
    assert.notEqual(d.focus, nga)
    return next(d)
  })
  assert.equal(g.flags['breach:rd'], 1)
  const ability = registry[cataloguer.id].abilities!
  assert.deepEqual(ability(g, cataloguer, 'runner', 'action'), [])
  const [blocked] = ability.unavailable(g, cataloguer, 'runner', 'action')
  assert.match(english(blocked.reason), /1 power counter/)
  cataloguer.counters.power = 1
  const [offer] = ability(g, cataloguer, 'runner', 'action')
  assert.deepEqual(offer.terms, blocked.terms)
  play(offer.exec!())
  assert.equal(cataloguer.zone, 'discard')
  assert.equal(g.flags['breach:rd'], 2)
})
