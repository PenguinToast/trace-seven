import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { actions, move } from './driver.ts'
import { attack, choose, position, resolve, site, type Outcome } from './iceFixture.ts'

// Direct, repeated and conditional effects, including those without decisions.
const singleStops = [
  'asteroid_belt', 'bailiff', 'bastion', 'changeling', 'descent', 'fire_wall', 'flyswatter', 'galahad', 'guard',
  'hafrun', 'himitsu_bako', 'iq', 'kakugo', 'klevetnik', 'lotus_field', 'magnet', 'meru_mati', 'mother_goddess',
  'next_bronze', 'palisade', 'paper_wall', 'ping', 'quandary', 'quicksand', 'rainbow', 'sandstone',
  'seidr_adaptive_barrier', 'self_adapting_code_wall', 'tatu_bola', 'thimblerig', 'tmi', 'vanilla', 'wall_of_static', 'wraparound',
]
for (const id of singleStops) test(cards[id].title + ' ends an unbroken encounter before the inner ice can fire', () => {
  const g = attack(id, { inner: ['data_mine'] })
  resolve(g)
  assert.ok(!g.run)
  assert.equal(g.runner.hand.length, 5)
  assert.equal(site(g).ice.length, 2)
  if (id === 'sandstone' || id === 'quicksand')
    assert.equal(g.strength(site(g).ice[1]), cards[id].strength! + (id === 'sandstone' ? -1 : 1))
})

// Leave one of the end-run instructions unbroken, retaining any other rows.
const stoppingRows: [string, number, number][] = [
  ['battlement', 0, 2], ['bran_1_0', 1, 2], ['bulwark', 1, 2], ['curtain_wall', 0, 3], ['eli_2_0', 1, 2],
  ['hadrians_wall', 0, 2], ['heimdall_1_0', 1, 2], ['heimdall_2_0', 1, 2], ['kessleroid', 0, 2],
  ['little_engine', 0, 2], ['logjam', 0, 3], ['n_pot', 0, 3], ['najja_1_0', 0, 2], ['oduduwa', 0, 2],
  ['pachinko', 0, 2], ['pharos', 1, 2], ['reverb', 0, 2], ['spiderweb', 0, 3], ['tocsin', 1, 2],
]
for (const [id, start, n] of stoppingRows) test('Each end-run row of ' + cards[id].title + ' can stop the run alone', () => {
  for (let leave = 0; leave <= n; leave++) {
    const g = attack({ id, hosted: [{ id: 'botulus', counters: { virus: n } }] }, {
      runner: { tags: 1 }, corp: { scored: ['project_atlas', 'project_atlas'] },
    })
    const ice = site(g).ice[0]
    for (let row = 0; row < n; row++) if (row !== leave)
      move(g, a => a.id === 'botulus' && a.kind === 'ability', { breakPlan: { ice: ice.uid, subs: [start + row] } })
    resolve(g, { 'install-inward-ice-for-free': 'decline' })
    assert.equal(!!g.run, leave === n)
    if (id === 'little_engine') assert.equal(g.runner.credits, leave === n ? 21 : 16)
    if (id === 'bulwark') assert.equal(g.corp.credits, leave < n ? 20 : 18)
    if (id === 'logjam') assert.equal(g.corp.credits, leave === 0 ? 18 : 16)
    if (id === 'heimdall_2_0') assert.equal(g.runner.core, 1 + Number(leave === 0))
  }
})

const instant: [string, Outcome][] = [
  ['afshar', { credits: -2, end: true }], ['aimor', { stack: -3 }], ['anemone', { hand: -1 }], ['bathynomus', { hand: -3 }],
  ['border_control', { end: true, corp: 1 }], ['capacitor', { corp: 1, end: true }], ['chiyashi', { hand: -4, end: true }],
  ['chrysalis', { hand: -2 }], ['congratulations', { credits: 1, corp: 3 }], ['cortex_lock', { hand: -3 }],
  ['data_mine', { hand: -1 }], ['datapike', { credits: -2, end: true }], ['diviner', { hand: -1, end: true }],
  ['dna_tracker', { hand: -3, credits: -6 }], ['doomscroll', { tags: 1, hand: -3 }],
  ['enigma', { click: -1, end: true }], ['envelope', { hand: -1, end: true }], ['f2p', { hand: 1, tags: 1 }],
  ['fenris', { core: 1, hand: -1, end: true }], ['hakarl_1_0', { core: 1, hand: -1, end: true }],
  ['hourglass', { click: -3 }], ['hydra', { end: true, hand: -3, corp: 5 }], ['ivik', { hand: -2, end: true }],
  ['janus_1_0', { core: 4, hand: -4 }], ['m_i_c', { click: -2, end: true }], ['maskirovka', { corp: 2, end: true }],
  ['merlin', { hand: -2 }], ['neural_katana', { hand: -3 }], ['nightdancer', { click: -2 }],
  ['phoneutria', { hand: -2, tags: 1 }], ['rime', { credits: -1 }], ['sandman', { hand: 2 }],
  ['special_offer', { corp: 5 }], ['starlit_knight', { tags: 2, end: true }], ['tollbooth', { credits: -3, end: true }],
  ['tree_line', { corp: 1, end: true }], ['universal_connectivity_fee', { credits: -16 }], ['valentao', { credits: -2, corp: 2, end: true }],
  ['vertigo', { click: -1 }], ['vicsek', { hand: -1, tags: 2 }], ['virtual_service_agent', { tags: 1, credits: -1 }],
  ['wall_of_thorns', { hand: -2, end: true }], ['brainstorm', { core: 6, hand: -6 }], ['komainu', { hand: -6 }],
]
for (const [id, effect] of instant) test(cards[id].title + ' applies its unbroken effects in order', () => {
  const g = attack(id, { corp: { scored: ['project_atlas', 'project_atlas'] }, runner: { hand: Array(6).fill('sure_gamble'), tags: 1 } })
  resolve(g)
  assert.equal(!g.run, !!effect.end)
  assert.equal(g.corp.credits, 16 + (effect.corp ?? 0))
  assert.equal(g.runner.credits, 16 + (effect.credits ?? 0))
  assert.equal(g.runner.tags, 1 + (effect.tags ?? 0))
  assert.equal(g.runner.core, effect.core ?? 0)
  assert.equal(g.runner.hand.length, 6 + (effect.hand ?? 0))
  assert.equal(g.runner.clicks, 3 + (effect.click ?? 0))
  assert.equal(g.runner.deck.length, 7 + (effect.stack ?? 0))
  if (['aimor', 'data_mine', 'special_offer', 'universal_connectivity_fee', 'vicsek'].includes(id))
    assert.ok(g.corp.discard.some(p => p.id === id))
})

test('Installed cards, HQ size, agenda points and counters determine live subroutine counts', () => {
  const counts: Record<string, number> = {
    ashigaru: 4, blockchain: 3, echo: 2, envelopment: 3, hive: 3, next_silver: 2, tour_guide: 1, tyrant: 2, woodcutter: 2,
  }
  for (const [id, n] of Object.entries(counts)) {
    const g = attack({ id, counters: { power: 2, advancement: 2 } }, {
      inner: ['next_bronze'],
      neighbors: [{ id: 'remote1', root: [{ id: 'pad_campaign', rezzed: true }] }],
      corp: { scored: ['project_atlas'], discard: ['hedge_fund', 'hedge_fund'] }
    })
    assert.equal(g.run!.subs.length, n, id)
    resolve(g)
    assert.equal(!!g.run, id === 'woodcutter', id)
    if (id === 'blockchain') {
      assert.equal(g.corp.credits, 18)
      assert.equal(g.runner.credits, 14)
    }
    if (id === 'woodcutter') assert.equal(g.runner.hand.length, 3)
  }
  const e = attack('envelopment')
  resolve(e)
  assert.equal(site(e).ice.length, 0)
  const i = position('ireress')
  i.corp.badPub = 2
  move(i, a => a.kind === 'run' && a.server === 'hq')
  assert.equal(i.run!.subs.length, 2)
  resolve(i)
  assert.equal(i.runner.credits, 14)
})

test('Mausolus replaces all three effects at three advancements', () => {
  for (const n of [2, 3]) {
    const g = attack({ id: 'mausolus', counters: { advancement: n } })
    resolve(g)
    assert.equal(g.corp.credits, n === 3 ? 19 : 17)
    assert.equal(g.runner.hand.length, n === 3 ? 2 : 4)
    assert.equal(g.runner.tags, 1)
    assert.equal(!g.run, n === 3)
  }
})

test('NEXT Opal and Scatter Field install the selected ice from HQ', () => {
  for (const id of ['next_opal', 'scatter_field']) {
    const g = attack(id)
    resolve(choose(g, 'ice_wall', 'rd'))
    assert.equal(site(g, 'rd').ice[0].id, 'ice_wall')
    assert.equal(!g.run, id === 'scatter_field')
  }
})

test('A current adds an end-run subroutine to News Hound', () => {
  const g = position('news_hound', { runner: { hand: ['employee_strike'] } })
  move(g, a => a.id === 'employee_strike' && a.kind === 'play')
  move(g, a => a.kind === 'run' && a.server === 'hq')
  resolve(g)
  assert.equal(g.runner.tags, 1)
  assert.ok(!g.run)
})

test('Restrictions persist across the movement window and use the correct duration', () => {
  for (const [id, flag, amount] of [
    ['excalibur', 'noMoreRuns', 1], ['lockdown', 'noRunnerDraw', 1], ['gyri_labyrinth', 'handSizePenalty', 2],
    ['hudson_1_0', 'singleAccess', 1], ['interrupt_0', 'breakTax', 2], ['rsvp', 'noSpend', 1],
    ['whirlpool', 'noJackOut', 1], ['inazuma', 'nextNoBreak', 1],
  ] as const) {
    const g = attack(id, { inner: ['ice_wall'] })
    resolve(g)
    const turn = ['excalibur', 'lockdown', 'gyri_labyrinth'].includes(id)
    assert.equal((turn ? g.flags : g.run!.flags)[flag], amount)
    if (id === 'inazuma') assert.equal(g.run!.flags.jackUntilEncounter, 1)
    if (id === 'gyri_labyrinth') assert.equal(g.handSize('runner'), 3)
  }
})

test('Strength and additional end-run effects apply to the next ice', () => {
  for (const id of ['red_tape', 'chum', 'sensei', 'marker']) {
    const g = attack(id, { inner: ['anemone'] })
    resolve(g)
    move(g, a => a.kind === 'continue')
    const second = site(g).ice[0]
    assert.equal(g.strength(second), second.card.strength! + (id === 'red_tape' ? 3 : id === 'chum' ? 2 : 0))
    resolve(g)
    assert.equal(!g.run, id === 'sensei' || id === 'marker')
    assert.equal(g.runner.hand.length, id === 'chum' ? 1 : 4)
  }
  const g = attack('susanoo_no_mikoto', { neighbors: [{ id: 'archives', ice: ['ice_wall'] }] })
  move(g, a => a.kind === 'continue')
  assert.equal(g.run!.server, 'archives')
  assert.ok(!actions(g).some(a => a.kind === 'jack-out'))
})

test('TL;DR doubles Saisentan, including the matching net damage on each gained row', () => {
  const g = attack('tl_dr', { inner: ['saisentan'], runner: { hand: Array(12).fill('diesel') } })
  resolve(g)
  move(g, a => a.kind === 'continue')
  choose(g, 'event')
  assert.equal(g.run!.subs.length, 6)
  resolve(g)
  assert.equal(g.runner.hand.length, 0)
  assert.ok(g.run)
})
