import test from 'node:test'
import assert from 'node:assert/strict'
import { actions, move, reopen } from './driver.ts'
import { attack, breakFirst, choose, infested, position, resolve, rig, site, until } from './iceFixture.ts'

test('Mirāju shuffles from HQ when it fires or redirects and derezzes only when broken', () => {
  const g = attack('miraju')
  resolve(choose(g, 'no', 'ice_wall'))
  assert.equal(g.corp.hand.length, 3)
  assert.equal(g.run?.server, 'hq')
  for (const leave of [true, false]) {
    const m = attack(infested('miraju'))
    breakFirst(m)
    choose(m, leave ? 'yes' : 'no')
    assert.equal(m.run?.server, leave ? undefined : 'archives')
    assert.equal(site(m).ice[0].rezzed, false)
    assert.equal(m.corp.hand.length, 4)
  }
})

test('Passing broken ice can swap an installed copy, swap with HQ or spend a counter to tag', () => {
  for (const id of ['tatu_bola', 'thimblerig', 'reboot_almenara']) for (const use of [true, false]) {
    const g = attack({ ...infested(id), counters: { power: 1 } }, { neighbors: [{ id: 'rd', ice: ['pup'] }] })
    const ice = site(g).ice[0]
    breakFirst(g)
    choose(g, id === 'reboot_almenara' ? (use ? 'yes' : 'no') : !use ? 'decline' : id === 'thimblerig' ? 'pup' : 'ice_wall')
    const amount = !use ? 0 : id === 'tatu_bola' ? 4 : id === 'reboot_almenara' ? -1 : 0
    assert.equal(g.corp.credits, 16 + amount)
    if (id === 'reboot_almenara') {
      assert.equal(g.runner.tags, Number(use))
      assert.equal(ice.counters.power || 0, Number(!use))
    } else {
      assert.equal(site(g).ice[0] === ice, !use)
      assert.equal((id === 'tatu_bola' ? g.corp.hand : site(g, 'rd').ice).includes(ice), use)
    }
  }
})

test('Tributary can intercept a run elsewhere, draw and install on another server', () => {
  const g = attack('ice_wall', { neighbors: [{ id: 'rd', ice: ['tributary'] }] })
  const leave = reopen(g)
  resolve(choose(leave, 'no'))
  assert.equal(site(leave, 'rd').ice[0].id, 'tributary')
  assert.ok(!leave.run)
  choose(g, 'yes')
  assert.equal(site(g).ice[1]?.id, 'tributary')
  for (const use of [true, false]) {
    const m = reopen(g)
    choose(m, ...use ? ['yes', 'ice_wall'] : ['no', 'decline'])
    resolve(m, { 'install-destination': 'rd' })
    assert.equal(site(m).ice[1].id, 'tributary')
    assert.equal(site(m, 'rd').ice.length, Number(use))
    assert.equal(m.strength(site(m).ice[0]), 3)
    assert.equal(m.corp.hand.length, 4)
  }
})

test('Archangel can remain in R&D without the Corp paying for an encounter', () => {
  const g = position('pup', { corp: { deck: ['archangel', 'hedge_fund'] } })
  move(g, a => a.kind === 'run' && a.server === 'rd')
  until(g, 'spring-trap')
  choose(g, 'no')
  assert.equal(g.corp.credits, 16)
  assert.equal(g.corp.deck[0].id, 'archangel')
  assert.equal(g.rig.length, rig.length)
})

test('Formicary can intercept on approach to a different server or stay unrezzed', () => {
  for (const use of [true, false]) {
    const g = position({ id: 'formicary', rezzed: false })
    const ice = site(g).ice[0]
    move(g, a => a.kind === 'run' && a.server === 'rd')
    until(g, 'rez-to-move')
    choose(g, use ? 'yes' : 'no')
    assert.equal(ice.server, use ? 'rd' : 'hq')
    assert.equal(ice.rezzed, use)
    if (use) assert.ok(!choose(g, 'no').run)
  }
})

test('The Corp can leave Descent installed at turn start', () => {
  const g = position('descent')
  g.apply('runner', 'stop/start-window/always')
  for (let i = 0; i < 4; i++) move(g, a => a.kind === 'credit')
  move(g, a => a.kind === 'end-turn')
  until(g, 'return-to-hq')
  const take = reopen(g)
  choose(take, 'yes')
  assert.ok(take.corp.hand.some(p => p.id === 'descent'))
  assert.equal(site(take).ice.length, 0)
  choose(g, 'no')
  assert.equal(site(g).ice[0]?.id, 'descent')
  assert.equal(site(g).ice[0].rezzed, true)
})

test('Archangel defends R&D from inside an access by returning the chosen card', () => {
  const g = position('pup', { corp: { deck: ['archangel', 'hedge_fund'] } })
  move(g, a => a.kind === 'run' && a.server === 'rd')
  until(g, 'spring-trap')
  choose(g, 'yes')
  assert.equal(g.corp.credits, 13)
  choose(g, '#zero', '#zero', 'aurora')
  assert.equal(g.runner.hand.at(-1)!.id, 'aurora')
})

test('Click breaking Tyr prepares another Corp click and empowers both rows on Zed', () => {
  const g = attack('tyr', { inner: ['zed_1_0'] })
  move(g, a => a.id === 'tyr', { breakPlan: { ice: site(g).ice[1].uid, subs: [2] } })
  assert.equal(g.flags.nextClicks, 1)
  resolve(g)
  assert.equal(g.runner.core, 2)
  move(g, a => a.kind === 'continue')
  resolve(g)
  assert.equal(g.runner.core, 4)
})

test('Breaking, passing and bypassing apply the appropriate row and encounter triggers', () => {
  for (const id of ['bailiff', 'chiyashi', 'gold_farmer', 'kakugo', 'lethe', 'paper_wall']) {
    const g = attack({ id, hosted: [{ id: 'botulus', counters: { virus: 3 } }] })
    const ice = site(g).ice[0], total = g.run!.subs.length
    for (let i = 0; i < total; i++) move(g, a => a.id === 'botulus' && a.kind === 'ability', { breakPlan: { ice: ice.uid, subs: [i] } })
    resolve(g)
    assert.equal(g.runner.tags, Number(id === 'lethe'))
    assert.equal(g.corp.credits, 16 + Number(id === 'bailiff'))
    assert.equal(g.runner.credits, id === 'gold_farmer' ? 14 : 16)
    assert.equal(g.runner.deck.length, id === 'chiyashi' ? 1 : 7)
    assert.equal(g.runner.hand.length, id === 'kakugo' ? 4 : 5)
    assert.equal(g.corp.discard.includes(ice), id === 'paper_wall')
  }
  const g = attack({ id: 'lethe', hosted: ['physarum_entangler'] })
  resolve(choose(g, 'yes'))
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.hand.length, 5)
})

test('A successful run removes the Bandwidth tag but deals the pending Checkpoint damage', () => {
  for (const id of ['bandwidth', 'checkpoint']) {
    const g = attack(id, { corp: { hand: ['hedge_fund'] } })
    resolve(g)
    assert.equal(g.runner.tags, Number(id === 'bandwidth'))
    assert.equal(g.runner.hand.length, 5)
    move(g, a => a.kind === 'continue')
    assert.equal(g.runner.tags, 0)
    assert.equal(g.runner.hand.length, id === 'checkpoint' ? 2 : 5)
  }
})

test('Sapper, Chrysalis and Herald initiate encounters during R&D access', () => {
  for (const id of ['sapper', 'chrysalis', 'herald']) {
    const g = position('ice_wall', { corp: { deck: [id, 'hedge_fund'] } })
    move(g, a => a.kind === 'run' && a.server === 'rd')
    for (let i = 0; g.run && i < 12; i++) {
      const options = actions(g)
      move(g, options.find(a => a.kind === 'continue' || a.mode === 'decline') ?? options[0])
    }
    assert.ok(!g.run)
    assert.equal(g.runner.hand.length, id === 'chrysalis' ? 3 : 5)
    assert.equal(g.rig.some(t => t.id === 'corroder'), id !== 'sapper')
    assert.equal(g.corp.credits, id === 'herald' ? 18 : 16)
  }
})

test('Exposing It’s a Trap damages the Runner while retaining the unrezzed ice', () => {
  const g = position({ id: 'its_a_trap', rezzed: false }, { runner: { hand: ['infiltration', 'diesel', 'sure_gamble'] } })
  move(g, a => a.id === 'infiltration' && a.kind === 'play')
  choose(g, 'expose')
  assert.equal(g.runner.hand.length, 0)
  assert.equal(site(g).ice[0].rezzed, false)
})

test('Howler derezzes its installed bioroid and trashes itself on jack out', () => {
  const g = attack('howler', { corp: { hand: ['eli_1_0'] } })
  resolve(choose(g, 'eli_1_0'), { 'install-replacement': 'decline' })
  move(g, a => a.kind === 'jack-out')
  assert.ok(g.corp.discard.some(p => p.id === 'howler'))
  assert.equal(site(g).ice[0].rezzed, false)
})

test('Stealing or scoring an agenda trashes Lamplighter on its server', () => {
  for (const steal of [true, false]) {
    const setup = { server: 'remote1', root: [{ id: 'project_atlas', counters: { advancement: 3 } }] }
    const g = position('lamplighter', setup, steal ? 'runner' : 'corp')
    if (steal) {
      move(g, a => a.kind === 'run' && a.server === 'remote1')
      resolve(choose(g, 'pay'))
      move(g, a => a.kind === 'continue')
      until(g, 'access-card')
      move(g, a => a.access === 'steal')
    } else move(g, a => a.kind === 'score')
    if (!steal) choose(g, 'lamplighter')
    assert.ok(g.corp.discard.some(p => p.id === 'lamplighter'))
    assert.equal((steal ? g.runner : g.corp).points, 2)
  }
})

test('Chimera, Lycian, Envelopment and Thimblerig act at the turn boundary', () => {
  for (const id of ['chimera', 'lycian_multi_munition', 'envelopment', 'thimblerig']) {
    const g = position({ id, counters: { power: 2 } }, { inner: ['pup'] })
    const ice = site(g).ice[1]
    g.apply('runner', 'stop/start-window/always')
    for (let i = 0; i < 4; i++)move(g, a => a.kind === 'credit')
    move(g, a => a.kind === 'end-turn')
    if (id === 'thimblerig') {
      until(g, 'swap-ice')
      choose(g, 'pup')
      assert.equal(site(g).ice[0], ice)
    } else if (id === 'envelopment') {
      until(g, 'action')
      assert.equal(ice.counters.power, 1)
    } else assert.ok(!ice.rezzed)
  }
})
