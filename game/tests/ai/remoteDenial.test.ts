import assert from 'node:assert/strict'
import test from 'node:test'
import { library } from '../../lists.ts'
import { add, fixture, play, put } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

const corp = library.nrdb99046

test('Probe the occupied remote unless a possible Drafter can return Fully Operational', () => {
  function target(spent: boolean, credits = 3, killer = false, ice = 'drafter') {
    const g = fixture(corp.identity, library.nrdb99237.identity)
    const asset = put(g, 'wage_workers', 'new')
    put(g, ice, asset.server)
    if (spent) add(g, 'fully_operational', 'discard').faceup = true
    if (killer) put(g, 'revolver')
    g.corp.credits = credits
    g.runner.credits = 8
    for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
    add(g, 'clean_getaway')
    const event = g['basics']('runner').find(a => a.id === 'clean_getaway')!
    const menu = event.exec!().next()
    assert.ok(!menu.done)
    return menu.value.options[hardPilot(g, 'runner', corp.cards)(menu.value)].mode
  }
  assert.equal(target(false), 'remote1')
  assert.equal(target(true), 'rd')
  assert.equal(target(true, 3, false, 'scatter_field'), 'rd')
  assert.equal(target(true, 2), 'remote1')
  assert.equal(target(true, 3, true), 'remote1')
})

test('A marginal paid trash is worthwhile when it empties an iced server for Flood', () => {
  function trash(iced: boolean, spent = false) {
    const g = fixture(corp.identity, library.nrdb99237.identity)
    const asset = put(g, 'refuge_campaign', 'new')
    if (iced) put(g, 'scatter_field', asset.server)
    if (spent) add(g, 'flood_the_market', 'discard').faceup = true
    g.runner.credits = 6
    const list = { refuge_campaign: 1, scatter_field: 1, flood_the_market: 1 }
    play(g.breach(asset.server!), hardPilot(g, 'runner', list))
    return asset.zone === 'discard'
  }
  assert.equal(trash(true), true)
  assert.equal(trash(false), false)
  assert.equal(trash(true, true), false)
})
