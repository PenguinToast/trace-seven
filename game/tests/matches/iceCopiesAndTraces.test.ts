import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { LiveCascadeRow } from '../../engine/cascades.ts'
import { move, reopen } from './driver.ts'
import { attack, breakFirst, choose, infested, position, resolve, rig, site, until, type Outcome } from './iceFixture.ts'

// Redirected runs, forced encounters and copied subroutines.
test('Bullfrog, Sand Storm and Mind Game redirect to each other central server', () => {
  for (const id of ['bullfrog', 'sand_storm', 'mind_game']) for (const dest of ['rd', 'hq', 'archives']) {
    const server = dest === 'hq' ? 'rd' : 'hq'
    const g = attack(id, { server, neighbors: [{ id: dest, ice: ['ice_wall'] }] })
    const ice = site(g, server).ice[0]
    if (id !== 'sand_storm') choose(g, '#positive', '#zero')
    choose(g, dest)
    if (id === 'mind_game') {
      const out = reopen(g)
      choose(out, 'yes')
      assert.equal(out.run?.ice?.id, 'mind_game')
      choose(out, 'desperado')
      assert.ok(!out.run)
      assert.equal(out.runner.deck.at(-1)!.id, 'desperado')
      choose(g, 'no')
      assert.equal(g.run?.ice, site(g, dest).ice[0])
    }
    assert.equal(g.run?.server, dest)
    if (id === 'bullfrog') assert.equal(site(g, dest).ice[1], ice)
    if (id === 'sand_storm') assert.ok(g.corp.discard.includes(ice))
  }
})

test('Trace, psi and matching stack types apply to designated cards or an optional nested encounter', () => {
  const b = attack('burke_bugs')
  resolve(choose(b, '#positive', '#zero', 'crypsis'))
  assert.ok(!b.rig.some(p => p.id === 'crypsis'))
  for (const corp of [true, false]) {
    for (const id of ['slot_machine', 'clairvoyant_monitor']) {
      const g = attack(id, { runner: { deck: Array(4).fill('diesel') } })
      const p = corp ? site(g).ice[0] : g.rig[1]
      if (id === 'clairvoyant_monitor') choose(g, '#positive', '#zero')
      resolve(choose(g, p.id))
      assert.equal(p.counters.advancement, id === 'slot_machine' ? 3 : 1)
    }
    const k = attack('konjin', { inner: ['ice_wall'] })
    resolve(choose(k, '#positive', '#zero', corp ? 'ice_wall' : 'decline'))
    assert.equal(!k.run, corp)
  }
})

test('Optional jack out, breach and HQ access have distinct consequences', () => {
  for (const yes of [true, false]) {
    const pick = yes ? 'yes' : 'no'
    const c = attack('cell_portal')
    choose(c, pick)
    assert.equal(!c.run, yes)
    assert.equal(site(c).ice[0].rezzed, false)
    const k = attack('karuna')
    resolve(choose(k, pick))
    assert.equal(k.runner.hand.length, yes ? 3 : 1)
    assert.equal(!k.run, yes)
    const s = attack('shiro', { corp: { deck: ['hedge_fund', 'ballista', 'project_atlas'] } })
    resolve(choose(s, 'project_atlas', 'ballista', pick))
    assert.equal(s.corp.credits, 16 - Number(yes))
    assert.equal(s.runner.scored.length, Number(!yes))
  }
  const g = attack('kitsune')
  resolve(choose(g, 'decline'))
  assert.equal(g.corp.hand.length, 4)
  assert.equal(site(g).ice[0]?.id, 'kitsune')
  assert.equal(g.run?.accessed, 0)
  const s = attack('sadaka')
  const before = s.corp.deck.slice()
  resolve(choose(s, 'shuffle'), { draw: 'no', 'trash-hq': 'decline' })
  assert.notDeepEqual(s.corp.deck.slice(3), before.slice(3))
  assert.ok(s.corp.discard.some(p => p.id === 'sadaka'))
  assert.equal(s.corp.hand.length, 4)
  assert.equal(s.rig.length, rig.length)
})

test('A pending trace or Lucky Charm interrupt keeps the selected instruction even when both arrows are identical', () => {
  for (const id of ['eli_1_0', 'searchlight']) for (const row of [0, 1]) {
    const g = position('wormhole', {
      server: 'rd', inner: ['pup', { id, counters: { advancement: 2 } }],
      rig: ['lucky_charm'], corp: { hand: ['hedge_fund'] },
    })
    move(g, a => a.kind === 'run' && a.server === 'hq')
    until(g, 'access-card')
    move(g, a => a.access === 'leave')
    move(g, a => a.kind === 'run' && a.server === 'rd')
    choose(g, id, '#' + (row + 1))
    for (const m of [g, reopen(g)]) {
      const source = site(m, 'rd').ice[1]
      const firing = m.cascades.pending.find(c => c.ice.uid === source.uid)!.rows[0]
      assert.ok(firing instanceof LiveCascadeRow)
      assert.equal(firing.status, 'resolving')
      assert.equal(firing.instruction, m.subs(source)[row])
    }
    if (id === 'eli_1_0') choose(g, 'no')
    resolve(g)
    assert.equal(!g.run, id === 'eli_1_0')
    assert.equal(g.runner.tags, Number(id === 'searchlight'))
  }
})

test('Wormhole can resolve a trigger on the chosen piece of ice or begin a new chain', () => {
  for (const id of ['viktor_1_0', 'ice_wall', 'meridian', 'data_raven', 'snowflake', 'mind_game', 'bloom']) {
    const both = ['viktor_1_0', 'bloom'].includes(id)
    for (const row of both ? [1, 2] : [1]) {
      const g = attack('wormhole', { inner: ['pup', id] })
      const selected = site(g).ice[1]
      choose(g, id, '#' + row)
      if (id === 'snowflake' || id === 'mind_game') choose(g, '#positive', '#zero')
      if (id === 'mind_game') {
        choose(g, 'rd', 'no')
        assert.equal(g.run?.server, 'rd')
        continue
      }
      if (id === 'bloom') choose(g, 'ice_wall')
      resolve(g, { 'install-replacement': 'decline' })
      if (id === 'bloom') assert.equal(g.servers.find(s => s.ice.some(p => p.id === 'ice_wall'))!.id, row === 1 ? 'rd' : 'hq')
      if (id === 'data_raven') assert.equal(selected.counters.power, 1)
      if (id === 'meridian') assert.ok(g.runner.scored.includes(selected))
      assert.equal(g.runner.core, Number(id === 'viktor_1_0' && row === 1))
      assert.equal(!g.run, ['ice_wall', 'snowflake'].includes(id) || id === 'viktor_1_0' && row === 2)
    }
  }
})

test('Orion, Ravana and Loki can resolve another bioroid through copied instructions', () => {
  for (const id of ['orion', 'ravana_1_0', 'loki']) {
    const g = attack(id, { inner: ['eli_1_0', 'viktor_1_0', ...id === 'loki' ? ['ravana_1_0'] : []] })
    if (id === 'orion') choose(g, 'corroder')
    if (id === 'loki') choose(g, 'ravana_1_0')
    choose(g, 'viktor_1_0', '#1')
    if (id !== 'orion') choose(g, 'eli_1_0', '#2')
    resolve(g)
    assert.equal(g.runner.core, 1)
    assert.ok(!g.run)
  }
  for (const yes of [true, false]) {
    const g = attack('loki')
    resolve(choose(g, yes ? 'yes' : 'no'))
    assert.equal(!!g.run, yes)
    assert.equal(g.runner.deck.length, yes ? 12 : 7)
  }
})

test('Upayoga can replay either of its own arrows and nest another psi resolution', () => {
  for (const row of [1, 2]) {
    const g = attack('upayoga', { inner: ['snowflake'] })
    choose(g, '#zero', '#zero', 'upayoga', '#' + row)
    const firing = g.cascades.pending.at(-1)?.rows[0]
    assert.ok(firing instanceof LiveCascadeRow)
    assert.equal(firing.instruction, g.subs(site(g).ice[1])[row - 1])
    if (row === 2) choose(g, 'snowflake', '#1')
    resolve(choose(g, '#positive', '#zero'))
    assert.equal(g.runner.credits, row === 1 ? 14 : 16)
    assert.equal(!g.run, row === 2)
  }
})

test('Mycoweb can install ice protecting R&D or leave that copy in Archives', () => {
  for (const install of [true, false]) {
    const g = attack('mycoweb'), wall = g.corp.discard[0]
    resolve(choose(g, install ? wall.id : 'decline'), { 'install-destination': 'rd' })
    assert.equal(g.corp.discard.includes(wall), !install)
    assert.equal(site(g, 'rd').ice.includes(wall), install)
  }
})

test('Mycoweb selects first a sentry arrow, then an independent code gate arrow', () => {
  for (const target of ['whitespace', 'anvil']) for (const row of [1, 2]) {
    const g = attack('mycoweb', { inner: ['tithe', 'whitespace', 'anvil'], runner: { credits: 6 } })
    choose(g, 'decline', 'tithe/#' + row, target, target + '/#' + row)
    resolve(g)
    assert.equal(g.runner.hand.length, row === 1 ? 4 : 5)
    assert.equal(!g.run, target === 'whitespace' && row === 2)
    assert.equal(g.runner.credits, row === 2 ? 6 : target === 'whitespace' ? 3 : 5)
    assert.equal(g.rig.length, rig.length - Number(row === 2 && target === 'anvil'))
    assert.equal(g.corp.credits, 16 + Number(row === 2 || target === 'anvil'))
  }
  for (const row of [1, 4]) {
    const g = attack('mycoweb', { inner: ['mycoweb', 'whitespace'] })
    choose(g, 'decline', 'mycoweb', 'mycoweb/#' + row)
    const firing = g.cascades.pending.at(-1)?.rows[0]
    assert.ok(firing instanceof LiveCascadeRow)
    assert.equal(firing.instruction, g.subs(site(g).ice[0])[row - 1])
    if (row === 4) choose(g, 'whitespace', 'whitespace/#1')
    else choose(g, 'wall_of_static')
    resolve(g, { 'install-replacement': 'decline' })
    assert.equal(g.runner.credits, row === 4 ? 13 : 16)
    assert.equal(site(g).ice.length, row === 1 ? 4 : 3)
  }
})

for (const id of ['merlin', 'galahad', 'lancelot']) test(cards[id].title + ' can reveal another Grail from HQ without spending it', () => {
  for (const reveal of [true, false]) {
    const g = attack(infested(id), { corp: { hand: ['merlin', 'lancelot'] } })
    choose(g, reveal ? 'lancelot' : 'decline')
    if (g.decisionState().choice.choose === 'select-cards') choose(g, 'decline')
    assert.equal(g.run!.subs.length, reveal ? 2 : 1)
    breakFirst(g)
    if (reveal) choose(g, 'corroder')
    resolve(g)
    assert.ok(g.run)
    assert.equal(g.corp.hand.length, 2)
    assert.equal(g.rig.some(p => p.id === 'corroder'), !reveal)
    assert.equal(g.runner.hand.length, 5)
  }
})

test('A second Mycoweb can discount a rez or invoke a new sentry resolution', () => {
  for (const row of [2, 3]) {
    const g = attack('mycoweb', { inner: ['mycoweb', { id: 'eli_1_0', rezzed: false }, 'tithe'] })
    choose(g, 'decline', 'decline', 'tithe/#2', 'mycoweb/#' + row)
    const firing = g.cascades.pending.at(-1)?.rows[0]
    assert.ok(firing instanceof LiveCascadeRow)
    assert.equal(firing.instruction, g.subs(site(g).ice[0])[row - 1])
    if (row === 2) choose(g, 'eli_1_0')
    else choose(g, 'tithe/#1')
    resolve(g)
    assert.equal(site(g).ice[1].rezzed, row === 2)
    assert.equal(g.runner.hand.length, row === 2 ? 5 : 4)
    assert.equal(g.corp.credits, row === 2 ? 16 : 17)
  }
})

// Trace margins are independent of the programs installed in these positions.
// Match every trace with exactly the printed strength to test the tie boundary.
const traces: [string, number[], Outcome][] = [
  ['caduceus', [3, 2], { corp: 3, end: true }], ['draco', [2], { end: true, tags: 1 }],
  ['executive_functioning', [4], { core: 1, hand: -1 }], ['flare', [6], { trash: 'desperado', hand: -2, end: true }],
  ['gemini', [2], { hand: -1 }], ['gutenberg', [7], { tags: 1 }], ['hunter', [3], { tags: 1 }],
  ['ip_block', [3], { tags: 1 }], ['muckraker', [1, 2, 3], { tags: 3, end: true }],
  ['news_hound', [3], { tags: 1 }], ['resistor', [4], { end: true }], ['salvage', [2, 2], { tags: 2 }],
  ['shadow', [3], { tags: 1 }], ['shinobi', [1, 2, 3], { hand: -6, end: true }], ['snoop', [3], {}],
  ['surveyor', [2, 2], { tags: 2, end: true }], ['sync_bre', [4, 2], { tags: 1 }], ['thoth', [4, 4], { credits: -1, hand: -1 }],
  ['turnpike', [5], { tags: 1 }], ['uroboros', [4, 4], { end: true }], ['veritas', [2], { tags: 1 }],
  ['vikram_1_0', [4, 4], { hand: -2, core: 2 }], ['viktor_2_0', [2], {}], ['viper', [3, 3], { click: -1, end: true }],
  ['virgo', [2], { tags: 1 }], ['waiver', [5], { hand: -6 }],
]
for (const [id, bids, hit] of traces) test(cards[id].title + ' resolves every successful trace but ties favor the Runner', () => {
  for (const win of [false, true]) {
    const g = attack(id === 'salvage' ? { id, counters: { advancement: 2 } } : id, { runner: { hand: Array(6).fill('sure_gamble') } })
    const spent = win ? 0 : bids.reduce((a, b) => a + b, 0)
    for (const bid of bids) choose(g, 0, win ? 0 : bid)
    resolve(g)
    const effects: Outcome = win ? hit : {}
    assert.equal(g.runner.hand.length, 6 + (effects.hand ?? 0))
    assert.equal(g.runner.core, effects.core ?? 0)
    assert.equal(g.runner.clicks, 3 + (effects.click ?? 0))
    assert.equal(g.runner.tags, (effects.tags ?? 0) + Number(id === 'thoth' || id === 'ip_block'))
    assert.equal(g.runner.credits, 16 - spent + (effects.credits ?? 0) - (id === 'turnpike' ? 1 : id === 'veritas' ? 2 : 0))
    assert.equal(g.corp.credits, 16 + (effects.corp ?? 0) + (id === 'shadow' || id === 'veritas' ? 2 : 0))
    assert.equal(!g.run, Boolean(effects.end) || id === 'ip_block' || id === 'viktor_2_0')
    if (effects.trash) assert.equal(g.runner.discard.some(p => p.id === effects.trash), true)
    if (id === 'snoop' || id === 'viktor_2_0') assert.equal(site(g).ice[0].counters.power || 0, Number(win))
    if (id === 'sync_bre') assert.equal(g.run!.flags.accessPenalty || 0, Number(win))
    if (id === 'uroboros') assert.equal(Boolean(g.flags.noMoreRuns), win)
  }
})

for (const id of ['gemini', 'virgo', 'sagittarius', 'taurus']) test(cards[id].title + ' fires its second effect at strength 5 even on a tie', () => {
  for (const strength of [4, 5]) for (const tie of [true, false]) {
    const g = attack(id)
    const hits = Number(!tie) + Number(strength === 5)
    choose(g, strength - 2, tie ? strength : 0)
    resolve(g)
    assert.equal(g.corp.credits, 16 - (strength - 2))
    assert.equal(g.runner.credits, 16 - (tie ? strength : 0))
    assert.equal(g.runner.hand.length, id === 'gemini' ? 5 - hits : 5)
    assert.equal(g.runner.tags, id === 'virgo' ? hits : 0)
    const type = id === 'taurus' ? 'hardware' : id === 'sagittarius' ? 'program' : null
    if (type) {
      const before = rig.filter(t => cards[t].type === type).length
      assert.equal(g.rig.filter(p => p.card.type === type).length, before - hits)
      assert.equal(g.rig.length, rig.length - hits)
    }
  }
})

test('Aiki, Chetana, Mamba and Mganga compare the two secret bids', () => {
  for (const id of ['aiki', 'chetana', 'mamba', 'mganga']) for (const match of [true, false]) {
    const g = attack(id)
    choose(g, 2, match ? 2 : 1)
    resolve(g)
    const extra = id === 'chetana' ? 2 : 0
    assert.equal(g.corp.credits, 14 + extra)
    assert.equal(g.runner.credits, (match ? 14 : 15) + extra)
    if (id === 'aiki') assert.equal(g.runner.hand.length, match ? 3 : 5)
    if (id === 'chetana') assert.equal(g.runner.hand.length, match ? 5 : 0)
    if (id === 'mamba') assert.equal(site(g).ice[0].counters.power || 0, Number(!match))
    if (id === 'mganga') {
      assert.ok(g.corp.discard.some(p => p.id === id))
      assert.equal(g.runner.hand.length, match ? 4 : 3)
    }
  }
})
