import assert from 'node:assert/strict'
import test from 'node:test'
import { choose } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { serverDefense } from '../../ai/corp/defense.ts'
import type { Match } from '../../engine.ts'
import { fixture, start, step } from '../rulings/corpRulingsHelpers.ts'
import { put, rez } from '../rulings/rigCases.ts'

function remote(...insideOut: string[]) {
  const g = fixture()
  start(g)
  const prize = put(g, 'offworld_office', 'new')
  prize.faceup = true
  const server = prize.server!
  for (const id of insideOut) rez(g, id, server)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  step(g, 'end-turn')
  if (g.actingSeat === 'corp') step(g, 'select') // Discard to hand size.
  return { g, prize, server }
}

function checkDefense(g: Match, server: string, cost: number | 'blocked') {
  for (const side of ['corp', 'runner'] as const) {
    const x = context(g.project(side), 'hard', {})
    const { tax, stop } = serverDefense(x, x.server(server)!, 0)
    assert.equal(stop, cost === 'blocked', side)
    if (cost !== 'blocked') assert.equal(tax, cost, side)
  }
}

// Start the same run even when the policy expects to be stopped. Both
// seats then choose from the engine's actual encounter and access menus.
function attack(g: Match, server: string) {
  const run = g.project('runner').actions.find(a => a.kind === 'run' && a.server === server)!
  g.apply('runner', run.key)
  const memory = { corp: {}, runner: {} }
  for (let i = 0; g.run && i < 40; i++) {
    const side = g.actingSeat
    g.apply(side, choose(g.project(side), 'hard', memory[side]))
  }
  assert.ok(!g.run)
}

test('Save Endurance’s only two-subroutine break for Ivik instead of Maskirovka', () => {
  const { g, prize, server } = remote('ivik', 'maskirovka')
  const ship = put(g, 'endurance')
  put(g, 'cleaver')
  // Cleaver costs one outside and five inside. Three power buys one activation.
  g.runner.credits = 1
  checkDefense(g, server, 1)
  attack(g, server)
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(g.runner.credits, 0)
  assert.equal(ship.counters.power, 2) // One left, then one for the first successful run.
})

test('Poison Vial cannot break the first subroutine of Logjam', () => {
  const { g, prize, server } = remote('logjam')
  const vial = put(g, 'poison_vial')
  checkDefense(g, server, 'blocked')
  attack(g, server)
  assert.ok(!g.runner.scored.includes(prize))
  assert.equal(vial.counters.power, 3)
})

test('Botulus opens Logjam for Poison Vial with no icebreaker or credits', () => {
  const { g, prize, server } = remote('logjam')
  const vial = put(g, 'poison_vial')
  const bot = put(g, 'botulus')
  g.runner.credits = 0
  checkDefense(g, server, 0)
  attack(g, server)
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(bot.counters.virus, 0)
  assert.equal(vial.counters.power, 2)
})

test('Magnet stops Botulus until Hush disables its host text', () => {
  const { g, prize, server } = remote('magnet')
  const bot = put(g, 'botulus')
  bot.counters.virus = 1
  checkDefense(g, server, 'blocked')
  attack(g, server)
  assert.ok(!g.runner.scored.includes(prize))
  assert.equal(bot.counters.virus, 1)

  put(g, 'hush')
  checkDefense(g, server, 0)
  attack(g, server)
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(bot.counters.virus, 0)
})

test('Pay for one Gauss break, then use Poison Vial even when all three paid breaks are affordable', () => {
  const { g, prize, server } = remote('logjam')
  const vial = put(g, 'poison_vial')
  put(g, 'gauss')
  g.runner.credits = 3
  checkDefense(g, server, 1)
  attack(g, server)
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(g.runner.credits, 2)
  assert.equal(vial.counters.power, 2)
})

test('Save Devil Charm for Buzzsaw’s three-credit pump over Carmen’s two-credit pump', () => {
  const { g, prize, server } = remote('sleipnir', 'ballista')
  put(g, 'carmen')
  put(g, 'buzzsaw')
  const charm = put(g, 'devil_charm')
  g.runner.credits = 5
  checkDefense(g, server, 5)
  attack(g, server)
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(g.runner.credits, 0)
  assert.equal(charm.zone, 'other')
})

test('One Botulus counter discounts only its host among two copies of Logjam', () => {
  const { g, prize, server } = remote('logjam', 'logjam')
  const bot = put(g, 'botulus')
  put(g, 'gauss')
  g.runner.credits = 5
  checkDefense(g, server, 5)
  attack(g, server)
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(g.runner.credits, 0)
  assert.equal(bot.counters.virus, 0)
})

test('Both seats can see which Logjam Boomerang marked without remembering the install', () => {
  const { g, prize, server } = remote('logjam')
  put(g, 'gauss')
  // The remote is the only legal target when Boomerang enters play.
  const tool = put(g, 'boomerang')
  rez(g, 'logjam', 'hq')
  g.runner.credits = 1
  checkDefense(g, 'hq', 3)
  checkDefense(g, server, 1)
  attack(g, server)
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(g.runner.credits, 0)
  assert.notEqual(tool.zone, 'installed')
})

test('Use Endurance on the outer stop when even the cheaper paid break is out of reach', () => {
  const { g, server } = remote('ivik', 'maskirovka')
  const ship = put(g, 'endurance')
  put(g, 'cleaver')
  g.runner.credits = 0
  // Saving the charge for Ivik would cost only one credit on Maskirovka,
  // but without that credit the Runner never gets to the second layer.
  attack(g, server)
  assert.equal(ship.counters.power, 1)
})
