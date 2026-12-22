import assert from 'node:assert/strict'
import test from 'node:test'
import { add, board, exercise, install, live, pass, pick, run, scored, yes } from '../rulings/legacyBoardHelpers.ts'

test('The Tungsten Tailor can fund E3 on the break that spent the last credit', () => {
  const g = board()
  live(g, 'tithe', 'hq')
  install(g, 'the_tungsten_tailor')
  const e3 = install(g, 'e3_feedback_implants')
  install(g, 'mimic')
  g.runner.credits = 1
  g.corp.credits = 0
  let paid = false
  exercise(g.makeRun('hq'), d => {
    if (d.focus === e3) {
      assert.equal(g.runner.credits, 1)
      return yes(d)
    }
    if (!paid && d.options.some(o => o.breakCount)) {
      paid = true
      return d.options.findIndex(o => o.breakCount === 1)
    }
    return pass(d)
  })
  assert.equal(g.flags.brokeWeakIce, 1)
  assert.equal(g.runner.credits, 0)
  assert.equal(g.corp.credits, 0)
})

test('Globalsec Security Clearance can lose only the clicks left after Wyldside and Qianju PT', () => {
  const g = board('sunny_lebeau_security_specialist')
  const wyldside = install(g, 'wyldside'), qianju = install(g, 'qianju_pt')
  for (let i = 0; i < 3; i++) install(g, 'globalsec_security_clearance')
  let looks = 0
  exercise(g.emit('turnStart'), d => {
    if (d.options[0].trigger) return pick(d, wyldside, qianju)
    if (d.focus?.id === 'globalsec_security_clearance') looks++
    return yes(d)
  })
  assert.equal(g.runner.clicks, 0)
  assert.equal(looks, 2)
})

test('Overseer Matrix in pool 5 cannot spend the same credit for two trashes', () => {
  const g = board()
  Object.assign(g, { cardPoolVersion: 5 })
  live(g, 'overseer_matrix', 'hq')
  g.corp.credits = 1
  exercise(g.trashMany([add(g, 'ice_wall'), add(g, 'ice_wall')], 'runner'), yes)
  assert.equal(g.runner.tags, 1)
  assert.equal(g.corp.credits, 0)
})

test('Overseer Matrix in pool 5 can use credits gained from the same trash', () => {
  const g = board()
  Object.assign(g, { cardPoolVersion: 5 })
  live(g, 'overseer_matrix', 'hq')
  live(g, 'yakov_erikovich_avdakov', 'hq')
  const root = install(g, 'red_herrings', 'hq')
  g.corp.credits = 0
  exercise(g.trashMany([root], 'runner'), yes)
  assert.equal(g.runner.tags, 1)
  assert.equal(g.corp.credits, 1)
})

test('Almenara rechecks its cost after a Security Nexus trace during The Twins’ repeat encounter', () => {
  for (const credits of [1, 2]) {
    const g = board('sunny_lebeau_security_specialist')
    const ice = live(g, 'reboot_almenara', 'rd'), twins = live(g, 'the_twins', 'rd')
    const copy = add(g, 'reboot_almenara')
    install(g, 'security_nexus')
    const r = run(g)
    r.ice = ice
    r.phase = 'movement'
    g.corp.credits = credits
    exercise(g.emit('passIce', ice), d => {
      if (d.options[0].trigger) return pick(d, twins)
      if (d.focus === twins) return pick(d, copy)
      if (d.options.some(o => o.answer)) return yes(d)
      // Spend 1 on the trace. Sunny matches it with 3 link and 3 credits.
      return d.options.findIndex(o => o.mode === (d.side === 'corp' ? 1 : 3))
    })
    assert.equal(copy.zone, 'discard')
    assert.equal(g.flags.encounters, 1)
    assert.equal(g.runner.tags, credits === 1 ? 0 : 1)
    assert.equal(ice.counters.power, credits === 1 ? 1 : 0)
    assert.equal(g.corp.credits, 0)
  }
})

test('Tech Trader pays for New Angeles City Hall after Forger prevents the first tag', () => {
  const g = board()
  const hall = install(g, 'new_angeles_city_hall'), forger = install(g, 'forger')
  install(g, 'tech_trader')
  g.runner.credits = 1
  exercise(g.tag(2), d => {
    if (d.options[0].trigger) return pick(d, forger)
    if (d.focus === hall) return d.options.findIndex(o => o.mode === 1)
    return yes(d)
  })
  assert.equal(forger.zone, 'discard')
  assert.equal(g.runner.credits, 0)
  assert.equal(g.runner.tags, 0)
})

test('Tech Trader can fund Net Shield during the first instance of net damage', () => {
  const g = board()
  const network = install(g, 'bio_modeled_network')
  install(g, 'tech_trader')
  const shield = install(g, 'net_shield')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  g.runner.credits = 0
  const offers: string[] = []
  exercise(g.damage(3, 'net'), d => {
    offers.push(d.focus!.id)
    if (d.focus === shield) assert.equal(g.runner.credits, 1)
    return yes(d)
  })
  assert.deepEqual(offers, [network.id, shield.id])
  assert.equal(g.runner.credits, 0)
  assert.equal(g.runner.hand.length, 3)
})

test('A second Labyrinthine Servers cannot spend a counter after the jack-out was prevented', () => {
  const g = board()
  g.goal = 7
  const locks = [scored(g, 'labyrinthine_servers'), scored(g, 'labyrinthine_servers')]
  for (const p of locks) p.counters.power = 2
  const r = run(g)
  r.phase = 'movement'
  exercise(g.jackOut(), yes)
  assert.equal(r.flags.noJackOut, 1)
  assert.equal(locks[0].counters.power + locks[1].counters.power, 3)
})
