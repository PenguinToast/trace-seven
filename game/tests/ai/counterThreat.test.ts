import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

test('Trash a spent ambush when its counters would enable a winning score', () => {
  for (const bank of ['needed', 'duplicate', 'none', 'sale']) {
    const g = fixture()
    g.corp.extraPoints = g.goal - 3
    const sale = bank === 'sale'
    g.corp.credits = sale ? 0 : 4
    g.corp.deck.splice(1)
    g.runner.credits = 2
    g.runner.clicks = 0
    const duplicate = bank === 'duplicate'
    const op = sale ? 'back_channels' : bank === 'none' ? 'shipment_from_sansan' : 'trick_of_light'
    const list = { government_takeover: 1, hedge_fund: 1, urtica_cipher: 1, [op]: 3, ice_wall: Number(duplicate) }
    for (let i = 0; i < 3; i++) add(g, op)
    for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
    const target = put(g, 'government_takeover', 'new')
    target.faceup = true
    target.counters.advancement = sale ? 7 : 5
    if (duplicate) rez(g, 'ice_wall', 'hq').counters.advancement = 2
    const trap = put(g, 'urtica_cipher', 'new')
    trap.counters.advancement = 2
    g.check()
    play(g.access(trap), hardPilot(g, 'runner', list))
    assert.equal(trap.zone === 'discard', sale || bank === 'needed', bank)
  }
})
