import assert from 'node:assert/strict'
import test from 'node:test'
import { decide } from '../../ai.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'

function choose(g: ReturnType<typeof fixture>, list: Record<string, number>) {
  g.active = 'corp'
  g.turn = 8
  g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
  return decide(g.project('corp'), 'hard', {}, list).action
}

test('Force a marked Boomerang before a funded second score, but respect a reusable breaker', () => {
  const g = fixture()
  g.corp.clicks = 1
  const site = rez(g, 'palisade', 'new').server
  put(g, 'boomerang')
  add(g, 'superconducting_hub')
  add(g, 'send_a_message')
  const move = () => choose(g, { boomerang: 1, sure_gamble: 8, marjanah: 1 })
  g.corp.credits = 4
  assert.notEqual(move().server, site)
  g.corp.credits = 5
  assert.equal(move().id, 'superconducting_hub')
  assert.equal(move().server, site)
  // Taking the Hub and then Send a Message from HQ would win immediately.
  g.runner.extraPoints = g.goal - 4
  g.check()
  assert.notEqual(move().server, site)
  g.runner.extraPoints = 0
  g.check()
  // The same defense is unreliable against a list rich in fracters.
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  assert.notEqual(choose(g, { boomerang: 1, sure_gamble: 8, marjanah: 3 }).server, site)
  put(g, 'marjanah')
  assert.notEqual(move().server, site)
})

test('Offer the smaller winning agenda first when the bank covers only one breach', () => {
  const g = fixture()
  const site = rez(g, 'n_pot', 'new').server!
  rez(g, 'n_pot', site)
  g.corp.clicks = 3
  g.corp.extraPoints = g.goal - 1
  g.check()
  add(g, 'send_a_message')
  add(g, 'orbital_superiority')
  const move = () => choose(g, { sure_gamble: 8 })
  g.runner.credits = 17
  assert.equal(move().id, 'orbital_superiority')
  g.runner.credits = 36
  assert.equal(move().id, 'send_a_message')
})

test('A spent break cannot secure a second score if the ice expires or the break comes back', () => {
  for (const expendable of [true, false]) {
    const g = fixture()
    g.corp.clicks = 1
    const layer = rez(g, expendable ? 'envelopment' : 'palisade', 'new')
    if (expendable) {
      layer.counters.power = 1
      put(g, 'boomerang')
    } else put(g, 'botulus').counters.virus = 1
    add(g, 'superconducting_hub')
    add(g, 'send_a_message')
    assert.notEqual(choose(g, { boomerang: 1, botulus: 1, sure_gamble: 8 }).server, layer.server)
  }
})

test('Audrey can draw strength for a winning steal if the stack and remaining clicks cover every layer', () => {
  const g = fixture()
  g.corp.clicks = 3
  g.runner.extraPoints = g.goal - 1
  g.check()
  const site = rez(g, 'kessleroid', 'new').server!
  const tool = put(g, 'audrey_v2')
  add(g, 'melies_city_luxury_line')
  const offer = () => choose(g, { audrey_v2: 1, sure_gamble: 8, verbal_plasticity: 1 }).server === site
  assert.ok(offer())
  tool.counters.virus = 1
  assert.ok(!offer())
  // Palisade needs two more grip cards. After running and paying
  // Méliès's steal click, only two basic draws fit in the turn.
  rez(g, 'palisade', site)
  tool.counters.virus = 2
  assert.ok(offer())
  put(g, 'verbal_plasticity')
  assert.ok(!offer())
  while (g.runner.deck.length > 2) g.move(g.runner.deck[0], 'discard')
  assert.ok(offer())
})
