import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { actions, move } from './driver.ts'
import { attack, choose, position, resolve, rez, site, until } from './iceFixture.ts'

const live = (id: string) => ({ id, rezzed: true })
const remote = ['new', 'remote1']
const locations: Record<string, string[]> = {
  bamboo_dome: ['rd'], bio_vault: remote, calibration_testing: remote, flagship: ['hq', 'rd'],
  la_costa_grid: remote, mwanza_city_grid: ['hq', 'rd'], off_the_grid: remote, panic_button: ['hq'],
  research_station: ['hq'], self_destruct: remote, the_red_room: ['archives', 'hq', 'rd'], tranquility_home_grid: remote,
  tucana: remote, zato_city_grid: remote,
}

test('Restricted upgrades can only be installed at the permitted locations', () => {
  for (const [id, allowed] of Object.entries(locations)) {
    const g = position('ice_wall', { neighbors: [{ id: 'remote1', ice: ['pup'] }], corp: { hand: [id] } }, 'corp')
    const offered = actions(g).filter(a => a.id === id && a.kind === 'play')
    assert.deepEqual(offered.map(a => a.server).sort(), allowed, id)
    const dest = allowed.at(-1)!
    move(g, a => a.id === id && a.server === dest)
    assert.equal(site(g, dest).root[0].id, id)
  }
})

test('Each region replaces the previous region in its server while leaving other servers alone', () => {
  const regions = Object.values(cards).filter(c => c.type === 'upgrade' && /limit 1 region per server/i.test(c.text) && c.formats.length > 0)
  for (const { id } of regions) {
    const server = locations[id]?.at(-1) ?? 'hq'
    const old = id === 'breaker_bay_grid' ? 'valley_grid' : 'breaker_bay_grid'
    const g = position('ice_wall', { server, root: [old], neighbors: [{ id: 'archives', root: [old] }], corp: { hand: [id] } }, 'corp')
    const region = site(g, server).root[0]
    move(g, a => a.id === id && a.server === server)
    assert.ok(g.corp.discard.includes(region), id)
    assert.equal(site(g, server).root[0].id, id)
    assert.equal(site(g, 'archives').root[0].id, old)
  }
})

test('Local discounts on ice and root cards charge the adjusted amount on rez', () => {
  for (const id of ['akitaro_watanabe', 'breaker_bay_grid', 'vovo_ozetti']) {
    const g = rez('eli_1_0', { root: [live(id)] })
    assert.equal(g.corp.credits, id === 'breaker_bay_grid' ? 13 : 15)
    const m = position('pup', {
      server: 'remote1', root: [live(id), 'adonis_campaign'],
      corp: { scored: ['project_atlas', 'project_atlas'] }
    }, 'corp')
    move(m, a => a.kind === 'rez' && a.id === 'adonis_campaign')
    assert.equal(m.corp.credits, id === 'breaker_bay_grid' ? 16 : id === 'vovo_ozetti' ? 14 : 12)
  }
})

test('Recurring credits fund eligible installs and advances even with an empty credit pool', () => {
  for (const id of ['simone_diego', 'dedicated_technician_team']) {
    const g = position('ice_wall', { root: [id], corp: { credits: cards[id].cost!, hand: ['eli_1_0'] } }, 'corp')
    move(g, a => a.kind === 'rez' && a.id === id)
    const bank = site(g).root[0]
    assert.equal(bank.counters.credit, 2)
    if (id === 'simone_diego') {
      move(g, a => a.kind === 'advance' && a.id === 'ice_wall')
      assert.equal(site(g).ice[0].counters.advancement, 1)
    } else {
      move(g, a => a.kind === 'play' && a.server === 'hq')
      choose(g, 'decline')
      assert.equal(site(g).ice[1].id, 'eli_1_0')
    }
    assert.equal(bank.counters.credit, 1)
    assert.equal(g.corp.credits, 0)
  }
})

test('Khondi Plaza and Mahkota Langit Grid supply restricted rez credits', () => {
  for (const id of ['khondi_plaza', 'mahkota_langit_grid']) {
    const g = attack({ id: 'ice_wall', rezzed: false }, {
      root: [id], corp: { credits: cards[id].cost! },
      neighbors: [{ id: 'remote1', ice: ['pup'] }, { id: 'remote2', ice: ['pup'] }]
    })
    while (g.actingSeat !== 'corp') move(g, a => a.kind === 'continue')
    move(g, a => a.kind === 'rez' && a.id === id)
    assert.equal(site(g).root[0].counters.credit, 2)
    move(g, a => a.kind === 'rez' && a.id === 'ice_wall')
    assert.equal(g.corp.credits, 0)
    assert.equal(site(g).root[0].counters.credit, 1)
    assert.ok(site(g).ice[0].rezzed)
  }
})

test('Awakening Center hosts bioroids for free without replacing ice in front of it', () => {
  const g = position('pup', { root: [live('awakening_center')], corp: { credits: 0, hand: ['ice_wall', 'eli_1_0'] } }, 'corp')
  const host = site(g).root[0], dest = 'host/' + host.uid
  assert.ok(!actions(g).some(a => a.id === 'ice_wall' && a.server === dest))
  move(g, a => a.id === 'eli_1_0' && a.server === dest)
  assert.equal(g.hosted(host)[0].id, 'eli_1_0')
  assert.equal(site(g).ice.length, 1)
})

test('NeoTokyo refunds only the first root advance and SanSan enables an early score', () => {
  const g = position('ice_wall', { server: 'remote1', root: ['bio_vault', live('neotokyo_grid')] }, 'corp')
  for (const id of ['ice_wall', 'bio_vault', 'bio_vault']) move(g, a => a.kind === 'advance' && a.id === id)
  assert.equal(g.corp.credits, 14)
  assert.equal(site(g, 'remote1').root[0].counters.advancement, 2)
  const s = position('ice_wall', { server: 'remote1', root: [{ id: 'project_atlas', counters: { advancement: 2 } }, live('sansan_city_grid'), 'hype_machine'] }, 'corp')
  move(s, a => a.kind === 'score')
  move(s, a => a.kind === 'rez' && a.id === 'hype_machine')
  assert.equal(s.corp.points, 2)
  assert.equal(s.corp.credits, 16 - Math.max(0, cards.hype_machine.cost! - 6))
})

test('Research Station lets the Corp keep seven cards across discard', () => {
  const g = position('ice_wall', { root: ['research_station'], corp: { hand: Array(7).fill('hedge_fund') } }, 'corp')
  move(g, a => a.kind === 'rez' && a.id === 'research_station')
  for (let i = 0; i < 3; i++)move(g, a => a.kind === 'credit')
  move(g, a => a.kind === 'end-turn')
  assert.equal(g.active, 'runner')
  assert.equal(g.corp.hand.length, 7)
})

for (const id of ['ben_musashi', 'amaze_amusements', 'old_hollywood_grid', 'red_herrings', 'strongbox', 'daniela_jorge_inacio', 'tucana']) {
  test(cards[id].title + ' still applies after it is trashed before the agenda access', () => {
    const g = position('ice_wall', { rig: [], neighbors: [{ id: 'remote1', root: [live(id), 'project_atlas'] }] })
    const [upgrade, agenda] = site(g, 'remote1').root
    move(g, a => a.kind === 'run' && a.server === 'remote1')
    until(g, 'access-order')
    choose(g, id)
    move(g, a => a.access === 'trash')
    assert.ok(g.corp.discard.includes(upgrade))
    const steal = id !== 'old_hollywood_grid'
    assert.equal(actions(g).some(a => a.access === 'steal'), steal)
    move(g, a => a.access === (steal ? 'steal' : 'leave'))
    if (id === 'tucana') {
      choose(g, 'yes')
      if (g.decisionState().choice.choose === 'install-and-rez-ice') choose(g, 'ballista')
      if (g.decisionState().choice.choose === 'install-destination') choose(g, 'rd')
      assert.ok(site(g, 'rd').ice[0]?.rezzed)
      assert.equal(g.corp.credits, 16 - Math.max(0, cards.ballista.cost! - 3))
    }
    assert.equal(g.runner.scored.includes(agenda), steal)
    assert.equal(g.runner.hand.length, id === 'ben_musashi' ? 3 : id === 'daniela_jorge_inacio' ? 1 : 5)
    assert.equal(g.runner.credits, 16 - cards[id].trash! - (id === 'red_herrings' ? 5 : 0))
    assert.equal(g.runner.tags, id === 'amaze_amusements' ? 2 : 0)
    assert.equal(g.runner.clicks, id === 'strongbox' ? 2 : 3)
  })
}

test('Flagship limits other accesses even if trashed. Both Flagship and Crisium suppress run success', () => {
  for (const id of ['flagship', 'crisium_grid']) {
    const g = position('pup', {
      neighbors: [{ id: 'rd', root: [live(id)] }], rig: ['desperado', 'r_d_interface'],
      corp: { deck: ['project_atlas', 'project_atlas', 'ice_wall'] }
    })
    move(g, a => a.kind === 'run' && a.server === 'rd')
    until(g, 'access-order')
    choose(g, id)
    move(g, a => a.access === 'trash')
    move(g, a => a.access === 'steal')
    if (id === 'crisium_grid') move(g, a => a.access === 'steal')
    assert.ok(!g.run)
    assert.equal(g.runner.scored.length, id === 'flagship' ? 1 : 2)
    assert.equal(g.runner.credits, 16 - cards[id].trash!)
    assert.ok(!g.flags['success:rd'])
  }
})

test('Local asset trash costs persist for Mahkota but end when Oaktown leaves the server', () => {
  for (const id of ['mahkota_langit_grid', 'oaktown_grid']) {
    const g = position('pup', { neighbors: [{ id: 'remote1', root: [live(id), live('pad_campaign')] }], rig: [] })
    move(g, a => a.kind === 'run' && a.server === 'remote1')
    until(g, 'access-order')
    choose(g, id)
    move(g, a => a.access === 'trash')
    const credits = 16 - cards[id].trash! - (id === 'oaktown_grid' ? 3 : 0)
    assert.equal(g.runner.credits, credits)
    move(g, a => a.access === 'trash')
    assert.equal(g.runner.credits, credits - cards.pad_campaign.trash! - (id === 'mahkota_langit_grid' ? 2 : 0))
  }
})

test('Run initiation costs include additional clicks, credits or an exact scored agenda', () => {
  for (const id of ['cold_site_server', 'ruhr_valley', 'hired_help']) {
    const g = attack('ice_wall', { root: [{ ...live(id), counters: { power: 2 } }], runner: { scored: ['project_atlas', 'hostile_takeover'] } })
    if (id === 'hired_help') choose(g, 'hostile_takeover')
    assert.equal(g.runner.clicks, id === 'cold_site_server' ? 1 : id === 'ruhr_valley' ? 2 : 3)
    assert.equal(g.runner.credits, id === 'cold_site_server' ? 14 : 16)
    assert.equal(g.runner.scored.length, id === 'hired_help' ? 1 : 2)
    assert.equal(g.runner.scored[0].id, 'project_atlas')
  }
})

test('R&D reveal upgrades identify the accessed copy to the Corp but an ordinary upgrade remains private', () => {
  for (const id of ['cyberdex_virus_suite', 'disposable_hq', 'forced_connection', 'ganked', 'increased_drop_rates',
    'intake', 'mavirus', 'product_placement', 'tempus', 'red_herrings']) {
    const purge = id === 'cyberdex_virus_suite' || id === 'mavirus'
    const g = position('pup', { corp: { deck: [id, 'hedge_fund'] },
      rig: purge ? [{ id: 'crypsis', counters: { virus: 1 } }] : undefined })
    if (id === 'increased_drop_rates') g.corp.badPub = 1
    move(g, a => a.kind === 'run' && a.server === 'rd')
    for (let i = 0; i < 14 && g.decisionState().choice.choose !== 'access-card'; i++) {
      const opts = actions(g)
      move(g, opts.find(o => o.kind === 'continue' || o.answer === false || o.mode === 'decline') ?? opts[0])
    }
    assert.equal(g.project('runner').focus?.id, id)
    assert.equal(g.project('corp').accessing?.id === id, id !== 'red_herrings', id)
    if (purge) assert.equal(g.rig[0].counters.virus, 1)
    if (id === 'disposable_hq') assert.equal(g.corp.hand.length, 4)
    if (id === 'increased_drop_rates') {
      assert.equal(g.corp.badPub, 0)
      assert.equal(g.runner.tags, 0)
    }
    if (id === 'tempus') {
      assert.equal(g.runner.clicks, 1)
      assert.equal(g.runner.core, 0)
    }
    move(g, a => a.access === 'leave')
  }
})

test('Mumbad Virtual Tour must be trashed on access if the Runner can pay', () => {
  for (const money of [4, 5]) {
    const g = position('pup', { rig: [], neighbors: [{ id: 'remote1', root: [live('mumbad_virtual_tour')] }], runner: { credits: money } })
    move(g, a => a.kind === 'run' && a.server === 'remote1')
    until(g, 'access-card')
    const action = money === 4 ? 'leave' : 'trash'
    assert.deepEqual(actions(g).map(o => o.access), [action])
    move(g, a => a.access === action)
    assert.equal(g.runner.credits, money === 4 ? 4 : 0)
  }
})

test('Tao can exchange the hosted bioroid only with another rezzed bioroid', () => {
  const g = position('ice_wall', {
    inner: ['viktor_1_0', 'ichi_1_0'], runner: { identity: 'tao_salonga_telepresence_magician' },
    root: [live('awakening_center')], corp: { hand: ['eli_1_0'] },
    neighbors: [{ id: 'remote1', root: [{ id: 'project_atlas', counters: { advancement: 3 } }] }]
  }, 'corp')
  move(g, a => a.id === 'eli_1_0' && a.server?.startsWith('host/') === true)
  move(g, a => a.kind === 'score')
  choose(g, a => a.card === g.hosted(site(g).root[0])[0].uid && !a.id)
  assert.ok(!actions(g).some(a => a.id === 'ice_wall'))
  choose(g, 'viktor_1_0')
  assert.equal(g.hosted(site(g).root[0])[0].id, 'viktor_1_0')
  assert.equal(site(g).ice[0].id, 'eli_1_0')
})

test('Ice strength, virtual advancements, traces and break taxes respect the protecting server', () => {
  const a = attack('ice_wall', { root: [live('experiential_data')], neighbors: [{ id: 'rd', ice: ['ice_wall'] }] })
  assert.equal(a.strength(site(a).ice[0]), 2)
  assert.equal(a.strength(site(a, 'rd').ice[0]), 1)
  const s = attack({ id: 'mausolus', counters: { advancement: 2 } }, { root: [live('satellite_grid')] })
  resolve(s)
  assert.ok(!s.run)
  assert.equal(s.runner.hand.length, 2)
  assert.equal(site(s).ice[0].counters.advancement, 2)
  const r = attack('hunter', { root: [live('rutherford_grid')] })
  resolve(choose(r, 0, 4))
  assert.equal(r.runner.tags, 1)
  const g = attack('ice_wall', { root: [live('midway_station_grid')] })
  move(g, o => o.id === 'corroder' && o.kind === 'ability' && !!o.breakCount, { breakPlan: { ice: site(g).ice[0].uid, subs: [0] } })
  resolve(g)
  assert.ok(g.run)
  assert.equal(g.runner.credits, 14)
})

test('Navi Mumbai permits icebreakers but blocks the other installed paid abilities', () => {
  const g = attack({ id: 'ice_wall', hosted: [{ id: 'botulus', counters: { virus: 1 } }] }, { root: [live('navi_mumbai_city_grid')] })
  assert.ok(!actions(g).some(o => o.id === 'botulus'))
  move(g, o => o.id === 'corroder' && o.kind === 'ability' && !!o.breakCount, { breakPlan: { ice: site(g).ice[0].uid, subs: [0] } })
  resolve(g)
  assert.ok(g.run)
  assert.equal(g.runner.credits, 15)
})

test('A lost click during a run on Heinlein empties the Runner credit pool', () => {
  const g = attack('enigma', { root: [live('heinlein_grid')] })
  resolve(g)
  assert.equal(g.runner.clicks, 2)
  assert.equal(g.runner.credits, 0)
})

test('Underway Grid blocks Inside Job and prevents exposing an ice with a trap', () => {
  const setup = { root: [live('underway_grid')], runner: { hand: ['inside_job', 'infiltration', 'diesel'] } }
  const g = position('ice_wall', setup)
  move(g, o => o.id === 'inside_job')
  resolve(choose(g, 'hq'))
  assert.ok(!g.run)
  const t = position({ id: 'its_a_trap', rezzed: false }, setup)
  move(t, o => o.id === 'infiltration')
  choose(t, 'expose')
  assert.equal(t.runner.credits, 16)
  assert.equal(t.runner.hand.length, 2)
  assert.ok(!site(t).ice[0].faceup)
})

test('Approach tolls permit taking emergency credits before paying', () => {
  for (const id of ['cayambe_grid', 'manegarm_skunkworks']) {
    const ice = id === 'cayambe_grid' ? Array(2).fill({ id: 'ice_wall', rezzed: false, counters: { advancement: 1 } }) : []
    const g = position('pup', {
      neighbors: [{ id: 'remote1', root: [live(id)], ice }],
      rig: [{ id: 'coalescence', counters: { power: 1 } }], runner: { credits: 3 }
    })
    move(g, a => a.kind === 'run' && a.server === 'remote1')
    for (let i = 0; i < 18 && g.run; i++) {
      const opts = actions(g)
      const cash = g.run.phase === 'approach-server' && opts.find(a => a.id === 'coalescence')
      move(g, cash || opts.find(a => a.mode === 'pay') || opts.find(a => a.kind === 'continue' || a.access === 'leave') || opts[0])
    }
    assert.ok(g.flags.success, id)
    assert.equal(g.runner.credits, id === 'cayambe_grid' ? 1 : 0)
    assert.equal(g.runner.clicks, 3)
  }
})

test('Spin Doctor can draw the cards needed by Anoetic Void before its approach trigger', () => {
  const g = position('pup', { corp: { hand: [] }, neighbors: [{ id: 'remote1', root: [live('anoetic_void')] }, { id: 'remote2', root: ['spin_doctor'] }] })
  move(g, a => a.kind === 'run' && a.server === 'remote1')
  for (let i = 0; g.run && i < 12; i++) {
    const opts = actions(g)
    const doctor = opts.find(a => a.id === 'spin_doctor' && a.kind === 'rez')
    move(g, doctor || opts.find(a => a.answer === true) || opts.find(a => a.kind === 'continue') || opts[0])
  }
  assert.ok(site(g, 'remote2').root[0].rezzed)
  assert.equal(g.corp.hand.length, 0)
  assert.equal(g.corp.credits, 14)
  assert.ok(!g.run && !g.flags.success)
})
