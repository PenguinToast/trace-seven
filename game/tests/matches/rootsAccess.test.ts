import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'
import { opt, target, mode, label, decline, choose, proceed, answer, attack, finish, during, pending } from './roots.ts'

for (const [id, cost, tags, damage, core] of [
  ['behold', 4, 2, 0, 0], ['byte', 4, 1, 3, 0], ['snare', 4, 1, 3, 0], ['prisec', 2, 1, 1, 0],
  ['ghost_branch', 0, 2, 0, 0], ['project_junebug', 1, 0, 4, 0], ['cerebral_overwriter', 3, 0, 2, 2],
  ['edge_of_world', 3, 0, 1, 1], ['angelique_garza_correa', 2, 0, 2, 0],
] as const) test(id + ' access retains its price and effects when sprung or declined', () => {
  for (const fire of [true, false]) {
    const g = fixture(true)
    const root = id === 'angelique_garza_correa' ? live(g, id) : install(g, id, 'new')
    if (['ghost_branch', 'project_junebug', 'cerebral_overwriter'].includes(id)) root.counters.advancement = 2
    if (id === 'edge_of_world') install(g, 'palisade', root.server)
    attack(g, root)
    const before = g.corp.credits
    answer(g, root, opt(fire))
    finish(g)
    assert.equal(g.corp.credits, before - (fire ? cost : 0))
    assert.equal(g.runner.tags, fire ? tags : 0)
    assert.equal(g.runner.core, fire ? core : 0)
    assert.equal(g.runner.hand.length, 5 - (fire ? damage : 0))
    assert.equal(root.zone, 'installed')
  }
})

for (const [id, type, cost] of [['aggressive_secretary', 'cleaver', 2],
  ['shattered_remains', 'cyberfeeder', 1], ['neurostasis', 'cleaver', 3]] as const)
  test(id + ' access can move one selected copy and leave the other installed', () => {
    for (const fire of [true, false]) {
      const g = fixture(true), root = install(g, id, 'new')
      const keep = install(g, type), selected = install(g, type)
      root.counters.advancement = 1
      attack(g, root)
      answer(g, root, opt(fire))
      assert.equal(g.corp.credits, 5 - (fire ? cost : 0))
      if (fire) answer(g, root, target(selected))
      finish(g)
      assert.equal(keep.zone, 'installed')
      assert.equal(selected.zone, !fire ? 'installed' : id === 'neurostasis' ? 'deck' : 'discard')
      assert.equal(g.corp.credits, 5 - (fire ? cost : 0))
    }
  })

for (const id of ['mavirus', 'cyberdex_virus_suite']) test(id + ' purge is optional even on a rezzed access', () => {
  for (const purge of [true, false]) {
    const g = fixture(true), v = install(g, 'leech')
    const root = live(g, id)
    v.counters.virus = 2
    attack(g, root)
    answer(g, root, opt(purge))
    finish(g)
    assert.equal(v.counters.virus || 0, purge ? 0 : 2)
    assert.equal(g.runner.hand.length, id === 'mavirus' ? 4 : 5)
  }
})

for (const id of ['shi_kyu', 'news_team', 'nightmare_archive']) test(id + ' keeps the Runner’s penalty or negative agenda choice', () => {
  for (const score of [true, false]) {
    const g = fixture(true), root = install(g, id, 'new')
    attack(g, root)
    if (id === 'shi_kyu') answer(g, root, mode(score ? 0 : 2))
    answer(g, root, label(score ? /agenda|score/i : /tag|damage/i))
    finish(g)
    assert.equal(g.runner.points, score ? -1 : 0)
    assert.equal(g.runner.scored.includes(root), score)
    assert.equal(g.runner.tags, !score && id === 'news_team' ? 2 : 0)
    assert.equal(g.runner.core, !score && id === 'nightmare_archive' ? 1 : 0)
    if (id === 'shi_kyu')
      assert.deepEqual([g.runner.hand.length, g.corp.credits], score ? [5, 5] : [3, 3])
  }
})

for (const id of ['mr_hendrik', 'tempus']) test(id + ' lets the Runner spend clicks or take core damage', () => {
  for (const result of id === 'tempus' ? ['damage', 'clicks'] : ['damage', 'clicks', 'skip']) {
    const g = fixture(true), root = install(g, id, 'new')
    attack(g, root)
    if (id === 'mr_hendrik') {
      answer(g, root, opt(result !== 'skip'))
      assert.equal(g.corp.credits, result === 'skip' ? 5 : 3)
    }
    if (result !== 'skip')
      answer(g, root, id === 'mr_hendrik' ? opt(result === 'clicks') : label(result === 'clicks' ? /clicks/ : /damage/))
    proceed(g)
    assert.equal(g.run, undefined)
    assert.equal(g.runner.core, +(result === 'damage'))
    assert.equal(g.runner.clicks, result === 'clicks' ? +(id === 'tempus') : 3)
    assert.equal(g.corp.credits, id === 'mr_hendrik' && result !== 'skip' ? 3 : 5)
  }
})

test('Intake returns exactly the selected program or virtual resource after a successful trace', () => {
  for (const selected of [0, 1]) {
    const g = fixture(true), root = install(g, 'intake', 'new')
    const cards = [install(g, 'cleaver'), install(g, 'cookbook')]
    attack(g, root)
    answer(g, root, target(cards[selected]))
    finish(g)
    assert.ok(g.runner.hand.includes(cards[selected]))
    assert.equal(cards[1 - selected].zone, 'installed')
  }
})

for (const id of ['plan_b', 'space_camp', 'increased_drop_rates', 'disposable_hq']) test(id + ' access can be accepted or declined', () => {
  for (const yes of [true, false]) {
    const g = fixture(true), root = install(g, id, 'new')
    const agenda = add(g, 'project_atlas'), wall = install(g, 'ice_wall', 'hq')
    if (id === 'plan_b') root.counters.advancement = 3
    g.corp.badPub = 1
    attack(g, root)
    answer(g, root, id === 'increased_drop_rates' ? opt(yes) : !yes ? decline : target(id === 'space_camp' ? wall : agenda))
    if (id === 'disposable_hq' && pending(g, root, 'select-cards')) answer(g, root, decline)
    finish(g)
    assert.equal(g.corp.points, yes && id === 'plan_b' ? 2 : 0)
    assert.equal(wall.counters.advancement || 0, +(yes && id === 'space_camp'))
    if (id === 'disposable_hq') assert.equal(g.corp.hand.length, 6 - +yes)
    assert.equal(g.corp.deck.at(-1) === agenda, yes && id === 'disposable_hq')
    if (id === 'increased_drop_rates') assert.deepEqual([g.runner.tags, g.corp.badPub], [+yes, +yes])
  }
})

test('Toshiyuki Sakai preserves advancement on replacement and offers a fresh access', () => {
  for (const result of ['skip', 'swap', 'access']) {
    const g = fixture(true), root = install(g, 'toshiyuki_sakai', 'new')
    const trap = add(g, 'project_junebug')
    root.counters.advancement = 2
    attack(g, root)
    answer(g, root, result === 'skip' ? decline : target(trap))
    assert.equal(root.zone, result === 'skip' ? 'installed' : 'hand')
    if (result !== 'skip') choose(g, opt(result === 'access'))
    if (result === 'access') answer(g, trap, opt(true))
    finish(g)
    assert.equal((result === 'skip' ? root : trap).counters.advancement, 2)
    assert.ok(g.corp.hand.includes(result === 'skip' ? trap : root))
    assert.equal(g.runner.hand.length, result === 'access' ? 1 : 5)
  }
})

test('Otoroshi accesses Sakai directly and still offers the advanced replacement outside a breach', () => {
  for (const access of [false, true]) {
    const g = fixture(true), root = install(g, 'toshiyuki_sakai', 'new')
    const ice = live(g, 'otoroshi', 'rd'), trap = add(g, 'urtica_cipher')
    attack(g, ice)
    answer(g, ice, target(root))
    if (pending(g, ice, 'advancements')) answer(g, ice, mode(2))
    assert.equal(root.counters.advancement, 2)
    answer(g, ice, mode('access'))
    assert.equal(g.runner.credits, 5)
    answer(g, root, target(trap))
    answer(g, root, opt(access))
    assert.equal(trap.counters.advancement, 2)
    assert.equal(g.runner.hand.length, access ? 1 : 5)
    assert.ok(g.corp.hand.includes(root))
  }
})

for (const fire of [true, false]) test('Shackleton resolves bad publicity before awarding the stolen agenda: ' + fire, () => {
  const g = fixture(true), root = live(g, 'shackleton_grid', 'rd')
  const agenda = add(g, 'bellona', 'deck')
  g.corp.badPub = 1
  attack(g, root)
  during(g, label(/Next card from R&D/))
  choose(g, a => a.access === 'steal')
  choose(g, mode(1))
  answer(g, root, opt(fire))
  finish(g)
  assert.equal(g.runner.hand.length, fire ? 1 : 5)
  assert.equal(g.runner.credits, 1)
  assert.ok(g.runner.scored.includes(agenda))
})
