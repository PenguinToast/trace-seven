import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { move } from './driver.ts'
import { attack, choose, position, resolve, rez, rig, site } from './iceFixture.ts'

for (const id of ['chimera', 'lycian_multi_munition']) test(cards[id].title + ' applies precisely the chosen subtypes and effects', () => {
  const single = ['barrier', 'sentry', 'code gate']
  const triple = ['barrier/sentry', 'barrier/code gate', 'code gate/sentry', 'barrier/code gate/sentry']
  for (const pick of id === 'chimera' ? single : [...single, ...triple]) {
    const g = rez(id), ice = site(g).ice[0]
    choose(g, pick)
    for (const s of single) assert.equal(g.subtype(ice, s), pick.includes(s))
    resolve(g)
    assert.equal(!g.run, id === 'chimera' || pick.includes('barrier'))
    if (id === 'chimera') continue
    assert.equal(g.rig.length, rig.length - Number(pick.includes('sentry')))
    assert.equal(g.runner.credits, 16 - Number(pick.includes('code gate')))
    assert.equal(g.corp.credits, 13 + Number(pick.includes('barrier')))
    assert.equal(g.runner.clicks, 3 - Number(pick.includes('code gate')))
  }
})

const forfeits = [['archer', 4], ['enforcer_1_0', 1], ['tithonium', 0], ['biawak', 4]] as const
for (const [id, cost] of forfeits) test(cards[id].title + ' forfeits the selected agenda on rez', () => {
  const g = rez(id, { corp: { scored: ['project_atlas', 'hostile_takeover'] } })
  choose(g, 'hostile_takeover')
  assert.equal(g.corp.credits, 16 - cost)
  assert.deepEqual(g.corp.scored.map(t => t.id), ['project_atlas'])
  assert.equal(site(g).ice[0].rezzed, true)
})

test('Biawak can end immediately or choose the empty program trash and proceed to a resource', () => {
  for (const pick of ['end', 'trash']) {
    const g = attack('biawak', { rig: ['daily_casts'] })
    resolve(choose(g, pick))
    assert.ok(!g.run)
    assert.equal(g.rig.length, Number(pick === 'end'))
  }
})

for (const value of [0, 4]) test('Draco pays and gains exactly ' + value + ' strength on rez', () => {
  const g = rez('draco')
  choose(g, value ? a => a.amountOffer?.value === value || String(a.mode) === String(value) : '#zero')
  assert.equal(g.strength(site(g).ice[0]), value)
  assert.equal(g.corp.credits, 15 - value)
})

for (const use of [true, false]) test('Optional on-rez effects are ' + (use ? 'accepted' : 'declined'), () => {
  for (const id of ['stavka', 'hakarl_1_0', 'hafrun', 'anemone', 'unsmiling_tsarevna', 'klevetnik']) {
    const g = rez(id, { inner: ['ice_wall'] }), [wall, ice] = site(g).ice
    choose(g, id === 'unsmiling_tsarevna' ? (use ? 'yes' : 'no')
      : !use ? 'decline' : id === 'klevetnik' ? 'daily_casts' : 'ice_wall')
    if (id === 'hafrun' && use) {
      assert.equal(g.corp.discard.at(-1)?.id, 'ice_wall')
      choose(g, 'aurora')
    }
    if (id === 'stavka') {
      assert.equal(g.strength(ice), ice.card.strength! + (use ? 5 : 0))
      assert.equal(g.corp.discard.includes(wall), use)
    }
    if (id === 'hakarl_1_0') assert.equal(wall.rezzed, !use)
    if (id === 'hafrun') assert.equal(Boolean(g.run!.flags['noBreak' + g.rig[2].uid]), use)
    if (id === 'anemone') assert.equal(g.runner.hand.length, use ? 3 : 5)
    if (id === 'anemone' || id === 'hafrun') assert.equal(g.corp.hand.length, use ? 3 : 4)
    if (id === 'unsmiling_tsarevna') assert.equal(Boolean(g.run!.flags['printedLimit:' + ice.uid]), use)
    if (id === 'unsmiling_tsarevna' || id === 'klevetnik') assert.equal(g.runner.credits, use ? 18 : 16)
  }
})

for (const cost of ['tags', 'trash', 'net']) test('Cloud Eater adds ' + cost + ' after its printed subroutines on the rez turn', () => {
  const g = rez('cloud_eater', { runner: { hand: Array(6).fill('diesel') } })
  choose(g, 'desperado', cost)
  if (cost === 'trash') move(g, a => a.id === 'crypsis')
  assert.equal(g.runner.hand.length, cost === 'net' ? 0 : 3)
  assert.equal(g.rig.length, rig.length - (cost === 'trash' ? 2 : 1))
  assert.equal(g.runner.tags, cost === 'tags' ? 4 : 2)
})

test('Kyuudoka forfeits the chosen agenda and damages the grip after its optional draw', () => {
  const g = rez('reboot_kyuudoka', { corp: { scored: ['project_atlas', 'hostile_takeover'] } })
  resolve(choose(g, 'hostile_takeover', 'no'))
  assert.equal(g.corp.scored[0].id, 'project_atlas')
  assert.equal(g.corp.scored.length, 1)
  assert.equal(g.runner.hand.length, 3)
  assert.ok(!g.run)
})

test('Corp click abilities move ice to precise positions', () => {
  for (const dest of ['hq', 'rd', 'archives']) {
    const g = position('ice_wall', { inner: ['builder'] }, 'corp')
    move(g, a => a.id === 'builder' && a.kind === 'ability')
    choose(g, dest)
    assert.equal(site(g, dest).ice.at(-1)?.id, 'builder')
    assert.equal(g.corp.clicks, 2)
  }
  const m = position('ezam', { inner: ['ice_wall', 'pup'] }, 'corp')
  move(m, a => a.id === 'ezam' && a.kind === 'ability')
  choose(m, 'ice_wall')
  assert.deepEqual(site(m).ice.map(t => t.id), ['ezam', 'pup', 'ice_wall'])
})

test('Trashing ice from HQ pays the cost and resolves only the selected effects', () => {
  for (const id of ['descent', 'tocsin', 'tree_line']) {
    const corp = { hand: [id, 'project_atlas', 'hostile_takeover'], deck: ['hedge_fund', 'pup', 'palisade'] }
    const g = position('ice_wall', { inner: ['pup'], corp }, 'corp')
    move(g, a => a.id === id && a.kind !== 'install')
    if (id === 'tree_line') {
      choose(g, 'ice_wall')
      assert.equal(site(g).ice[1].counters.advancement, 3)
    } else {
      choose(g, id === 'tocsin' ? 'palisade' : 'hostile_takeover')
      if (id === 'descent') assert.ok(g.corp.deck.some(p => p.id === 'hostile_takeover'))
      choose(g, 'decline')
      const expected = id === 'tocsin' ? ['hostile_takeover', 'palisade', 'project_atlas'] : ['hedge_fund', 'project_atlas']
      assert.deepEqual(g.corp.hand.map(p => p.id).sort(), expected)
    }
    assert.equal(g.corp.credits, 15)
    assert.equal(g.corp.clicks, 2)
    assert.ok(g.corp.discard.some(p => p.id === id))
  }
})

test('Thicket trashes exactly one selected grip card per broken subroutine', () => {
  const g = attack('reboot_thicket'), ice = site(g).ice[0]
  for (const i of [1, 0]) {
    const target = g.runner.hand[i]
    move(g, a => a.id === 'reboot_thicket', { breakPlan: { ice: ice.uid, subs: [i] } })
    choose(g, target.id)
    assert.ok(g.runner.discard.includes(target))
  }
  resolve(g)
  assert.ok(g.run)
  assert.equal(g.runner.hand.length, 3)
})

test('Snoop spends a counter to select one card after revealing the grip', () => {
  const g = position({ id: 'snoop', counters: { power: 1 } }, {}, 'corp')
  const target = g.runner.hand[2]
  move(g, a => a.id === 'snoop' && a.kind === 'ability')
  choose(g, target.id)
  assert.ok(g.runner.discard.includes(target))
  assert.equal(site(g).ice[0].counters.power || 0, 0)
})

test('M.I.C. leaves play even if the Runner spends a click to continue', () => {
  for (const pay of [true, false]) {
    const g = position('m_i_c')
    g.apply('corp', 'stop/approach-ice/always')
    move(g, a => a.kind === 'run' && a.server === 'hq')
    while (g.actingSeat !== 'corp') move(g, a => a.kind === 'continue')
    move(g, a => a.id === 'm_i_c' && a.kind === 'ability')
    choose(g, pay ? 'spend' : 'resolve')
    assert.equal(!!g.run, pay)
    assert.equal(g.runner.clicks, 3 - Number(pay))
    assert.equal(g.corp.discard.at(-1)!.id, 'm_i_c')
  }
})

test('Rez penalties charge bad publicity only once and Flyswatter purges the installed viruses', () => {
  for (const id of ['bulwark', 'checkpoint', 'fenris', 'grim', 'grubber', 'muckraker', 'shinobi', 'swarm', 'trebuchet']) {
    const g = rez(id)
    assert.equal(g.corp.badPub, 1, id)
    assert.ok(site(g).ice[0].rezzed)
  }
  const f = rez('flyswatter', { rig: [{ id: 'datasucker', counters: { virus: 3 } }] })
  assert.equal(f.rig[0].counters.virus || 0, 0)
})

test('On-rez counters, strength and encounter effects apply during a live run', () => {
  const m = rez('masvingo')
  resolve(m)
  assert.equal(site(m).ice[0].counters.advancement, 1)
  assert.ok(!m.run)
  const l = rez('logjam')
  assert.equal(site(l).ice[0].counters.advancement, 3)
  const e = rez('envelopment')
  assert.equal(site(e).ice[0].counters.power, 4)
  const gate = rez('gatekeeper')
  assert.equal(gate.strength(site(gate).ice[0]), cards.gatekeeper.strength! + 6)
  const pulse = rez('pulse', { inner: ['echo'] })
  choose(pulse, 'pulse')
  assert.equal(pulse.runner.clicks, 2)
  assert.equal(site(pulse).ice[0].counters.power, 1)
  assert.equal(rez('ping').runner.tags, 1)
  const t = rez('tmi')
  choose(t, 0, 2)
  assert.equal(site(t).ice[0].rezzed, false)
  assert.ok(t.run)
})

test('Corp paid abilities on ice spend the power counters or return the ice to HQ', () => {
  for (const id of ['free_lunch', 'data_raven', 'viktor_2_0', 'himitsu_bako']) {
    const g = position({ id, counters: { power: 1 } }, {}, 'corp')
    const ice = site(g).ice[0]
    move(g, a => a.id === id && a.kind === 'ability')
    if (id === 'himitsu_bako') {
      assert.ok(g.corp.hand.includes(ice))
      assert.equal(g.corp.credits, 15)
    } else assert.equal(ice.counters.power || 0, 0)
    assert.equal(g.runner.core, Number(id === 'viktor_2_0'))
    assert.equal(g.runner.tags, Number(id === 'data_raven'))
    assert.equal(g.runner.credits, 16 - Number(id === 'free_lunch'))
  }
  const g = attack('free_lunch')
  resolve(g)
  assert.equal(site(g).ice[0].counters.power, 2)
})

test('Run-only activations on approach can end the run or damage the Runner without firing subroutines', () => {
  for (const id of ['border_control', 'event_horizon', 'mamba']) {
    const g = position({ id, counters: { power: 1 } })
    g.apply('corp', 'stop/approach-ice/always')
    move(g, a => a.kind === 'run' && a.server === 'hq')
    while (g.actingSeat !== 'corp') move(g, a => a.kind === 'continue')
    move(g, a => a.id === id && a.kind === 'ability')
    assert.equal(!!g.run, id === 'mamba')
    assert.equal(g.corp.discard.some(p => p.id === id), id !== 'mamba')
    assert.equal(g.runner.hand.length, id === 'mamba' ? 4 : 5)
  }
})
