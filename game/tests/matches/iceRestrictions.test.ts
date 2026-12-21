import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { actions, move } from './driver.ts'
import { attack, choose, position, resolve, rez, site } from './iceFixture.ts'

const advanceable = [
  'akhet', 'asteroid_belt', 'changeling', 'colossus', 'fire_wall', 'hadrians_wall', 'hortum', 'ice_wall', 'logjam',
  'lycan', 'masvingo', 'mausolus', 'mestnichestvo', 'nebula', 'orion', 'pharos', 'searchlight', 'shadow', 'swarm',
  'syailendra', 'tree_line', 'wendigo', 'wormhole',
]
const rezzedOnly = ['salvage', 'tyrant', 'woodcutter']
test('The basic advance action charges a click and credit on every eligible ice, respecting rez requirements', () => {
  for (const id of [...advanceable, ...rezzedOnly]) for (const rezzed of [false, true]) {
    const g = position({ id, rezzed }, {}, 'corp'), ice = site(g).ice[0]
    const option = actions(g).find(a => a.kind === 'advance' && a.card === ice.uid)
    if (!rezzed && rezzedOnly.includes(id)) {
      assert.ok(!option, id)
      continue
    }
    assert.ok(option, id)
    move(g, option)
    assert.equal(ice.counters.advancement, 1)
    assert.equal(g.corp.credits, 15)
    assert.equal(g.corp.clicks, 2)
  }
})

test('Advanced space ice reduces its actual rez payment by three per counter, down to zero', () => {
  for (const id of ['asteroid_belt', 'nebula', 'orion', 'wormhole']) for (const advancement of [1, 6]) {
    const g = attack({ id, rezzed: false, counters: { advancement } })
    while (g.actingSeat !== 'corp') move(g, a => a.kind === 'continue')
    move(g, a => a.kind === 'rez' && a.id === id)
    assert.equal(g.corp.credits, 16 - Math.max(0, cards[id].cost! - 3 * advancement))
    assert.ok(site(g).ice[0].rezzed)
  }
})

test('Modified on-approach rez costs count only the correct set of cards across servers', () => {
  for (const [id, delta] of [['iq', 4], ['ivik', -1], ['next_diamond', -1], ['reverb', -2]] as const) {
    const g = rez(id, {
      inner: ['next_bronze', { id: 'next_bronze', rezzed: false }],
      neighbors: [{ id: 'archives', ice: ['pup', { id: 'ice_wall', rezzed: false }] }]
    })
    assert.ok(site(g).ice[2].rezzed)
    assert.equal(g.corp.credits, 16 - cards[id].cost! - delta)
  }
})

test('Piranhas and Valentão pay the extra cost by taking publicity or removing a real tag', () => {
  for (const id of ['piranhas', 'valentao']) for (const payment of ['publicity', 'tag', 'untagged']) {
    const g = rez(id, { runner: { tags: Number(payment !== 'untagged') } })
    if (payment !== 'untagged') choose(g, payment)
    assert.ok(site(g).ice[0].rezzed)
    assert.equal(g.corp.credits, 16 - cards[id].cost!)
    assert.equal(g.corp.badPub, Number(payment !== 'tag'))
    assert.equal(g.runner.tags, Number(payment === 'publicity'))
  }
})

test('Rezzing Rime outside its own approach strengthens the actual encounter on that server', () => {
  const g = position('ice_wall', { inner: [{ id: 'rime', rezzed: false }] })
  g.apply('corp', 'stop/approach-ice/always')
  move(g, a => a.kind === 'run' && a.server === 'hq')
  while (g.actingSeat !== 'corp') move(g, a => a.kind === 'continue')
  move(g, a => a.id === 'rime' && a.kind === 'rez')
  assert.equal(g.strength(site(g).ice[1]), 2)
  assert.ok(site(g).ice[0].rezzed)
})

test('Blackguard requires Tithonium’s actual rez payment, without a substitute forfeit', () => {
  for (const credits of [16, 0]) {
    const g = position({ id: 'tithonium', rezzed: false }, {
      rig: ['blackguard'], runner: { hand: ['infiltration'] }, corp: { credits, scored: ['project_atlas'] },
    })
    move(g, a => a.kind === 'play' && a.id === 'infiltration')
    choose(g, 'expose')
    assert.equal(g.corp.credits, credits ? credits - cards.tithonium.cost! : 0)
    assert.equal(site(g).ice[0].rezzed, credits > 0)
    assert.equal(g.corp.scored.length, 1)
  }
})

test('Rezzed Tithonium is never offered as a Parasite host', () => {
  const g = position('tithonium', { inner: ['pup', 'ice_wall'], runner: { hand: ['parasite'] } })
  move(g, a => a.kind === 'play' && a.id === 'parasite')
  assert.ok(!actions(g).some(a => a.id === 'tithonium'))
  choose(g, 'ice_wall')
  assert.equal(g.hosted(site(g).ice[1])[0].id, 'parasite')
})

test('Guard blocks Inside Job while an ordinary sentry is bypassed', () => {
  for (const id of ['guard', 'rototurret']) {
    const g = position(id, { runner: { hand: ['inside_job'] } })
    move(g, a => a.kind === 'play' && a.id === 'inside_job')
    choose(g, 'hq')
    resolve(g)
    assert.equal(!!g.run, id !== 'guard')
  }
})

test('A hosted Parasite cannot lower protected ice or trash Kessleroid', () => {
  for (const id of ['lotus_field', 'self_adapting_code_wall', 'kessleroid']) {
    const n = cards[id].strength!
    const g = attack({ id, hosted: [{ id: 'parasite', counters: { virus: n } }] })
    const ice = site(g).ice[0]
    assert.equal(g.strength(ice), id === 'kessleroid' ? 0 : n)
    resolve(g)
    assert.ok(!g.run)
    assert.equal(site(g).ice[0], ice)
  }
})

test('Hákarl can disable its own printed click break after derezzing another card', () => {
  for (const lock of [true, false]) {
    const g = rez('hakarl_1_0', { inner: ['pup'] })
    choose(g, lock ? 'pup' : 'decline')
    while (g.run?.phase !== 'encounter-ice') move(g, a => a.kind === 'continue')
    const use = actions(g).find(a => a.id === 'hakarl_1_0' && a.kind === 'runner-ability')
    assert.equal(!!use, !lock)
    if (use) move(g, use, { breakPlan: { ice: site(g).ice[1].uid, subs: [0] } })
    resolve(g)
    assert.equal(g.runner.core, Number(lock))
  }
})

test('Basic bioroid abilities spend exactly the clicks for the selected rows', () => {
  for (const id of ['eli_1_0', 'viktor_1_0', 'zed_1_0']) {
    const g = attack(id), ice = site(g).ice[0]
    for (const row of [0, 1])
      move(g, a => a.id === id && a.kind === 'runner-ability', { breakPlan: { ice: ice.uid, subs: [row] } })
    resolve(g)
    assert.equal(g.runner.clicks, 1)
    assert.equal(g.runner.core, 0)
    assert.ok(g.run)
  }
})

test('Counting as tagged cannot pay a rez cost by removing a nonexistent tag', () => {
  for (const id of ['piranhas', 'valentao']) {
    const g = rez(id, { rig: ['paparazzi'] })
    assert.ok(site(g).ice[0].rezzed)
    assert.equal(g.runner.tags, 0)
    assert.equal(g.corp.badPub, 1)
    // Saved games can still replay the previously offered choice.
    const old = rez(id, { rig: ['paparazzi'], replayPool: 9 })
    choose(old, 'tag')
    assert.ok(site(old).ice[0].rezzed)
    assert.equal(old.corp.badPub, 0)
  }
})

test('Tithonium and Biawak may decline forfeiture only when the Corp can pay the full rez cost', () => {
  for (const id of ['tithonium', 'biawak']) for (const enough of [true, false]) {
    const price = cards[id].cost!
    const g = rez(id, { corp: { credits: enough ? price : 4, scored: ['project_atlas', 'hostile_takeover'] } })
    assert.equal(actions(g).some(a => a.mode === 'decline'), enough)
    choose(g, enough ? 'decline' : 'hostile_takeover')
    assert.ok(site(g).ice[0].rezzed)
    assert.equal(g.corp.scored.length, enough ? 2 : 1)
    assert.equal(g.corp.credits, !enough && id === 'tithonium' ? 4 : 0)
  }
})
