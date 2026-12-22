import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { move, reopen } from './driver.ts'
import { answer, card, choose, hq, ids, table } from './rigBoard.ts'
import { finish, target } from './roots.ts'

test('Only one heap breaker can use the remaining install credits, even with two eligible copies', () => {
  for (const [id, ice] of [['paperclip', 'wall_of_static'], ['mkultra', 'rototurret'], ['black_orchestra', 'yagura']]) {
    const start = table([], { discard: [id, id], ice: [ice], credits: cards[id].cost! })
    choose(start, hq, target(start.runner.discard[0]))
    for (const first of [true, false]) {
      const g = reopen(start), [a, b] = g.runner.discard
      move(g, answer(first))
      if (!first) move(g, answer(true))
      assert.equal(g.decisionState().choice.choose, 'paid-ability')
      assert.equal(g.runner.credits, 0)
      assert.equal(a.zone, first ? 'installed' : 'discard')
      assert.equal(b.zone, first ? 'discard' : 'installed')
    }
  }
})

test('Nasir can fund an initially unaffordable heap install during the encounter', () => {
  const g = table([], { identity: 'nasir_meidan_cyber_explorer', credits: 0,
    discard: ['mkultra'], ice: [{ id: 'neural_katana', rezzed: false }] })
  choose(g, hq, a => a.kind === 'rez', answer(true))
  assert.deepEqual(ids(g.rig), ['mkultra'])
  assert.equal(g.runner.credits, 2)
})

test('Sonia’s first Vipaka raises the cost of the second in the same score window', () => {
  for (const credits of [0, 1]) {
    const g = table([], { active: 'corp', identity: 'reboot_sonia_nahar_steadfast_salvager', credits,
      discard: ['reboot_vipaka', 'reboot_vipaka'],
      sites: [{ id: 'remote1', root: [{ id: 'project_atlas', counters: { advancement: 3 } }] }] })
    choose(g, a => a.kind === 'score', target(g.runner.discard[0]), answer(true))
    if (credits) move(g, answer(true))
    finish(g)
    assert.equal(g.runner.credits, 0)
    assert.equal(g.rig.length, 1 + credits)
    assert.equal(g.runner.identity.counters.power, g.rig.length)
  }
})

test('Thistle installed by Team Sponsorship cannot also install itself from Archives', () => {
  const g = table([], { active: 'corp', corp: { discard: ['reboot_thistle'] }, sites: [
    { id: 'remote1', root: [{ id: 'project_atlas', counters: { advancement: 3 } }] },
    { id: 'remote2', root: [{ id: 'reboot_team_sponsorship', rezzed: true }] },
  ] })
  choose(g, a => a.kind === 'score', card('project_atlas'), card('reboot_team_sponsorship'),
    card('reboot_thistle'), a => a.server === 'new')
  finish(g)
  assert.ok(g.installed('corp').some(t => t.id === 'reboot_thistle'))
})

for (const legacy of [false, true]) test('Asa cannot use a free server to qualify for a taxed install' + (legacy ? ' in pool 5' : ''), () => {
  const g = table([{ id: 'diwan', marks: { 'server:rd': 1 } }], { active: 'corp', clicks: 3,
    corp: { identity: 'asa_group_security_through_vigilance', credits: 1, hand: ['ice_wall', 'enigma'] } })
  if (legacy) Object.assign(g, { cardPoolVersion: 5 })
  move(g, a => a.kind === 'play' && a.id === 'ice_wall' && a.server === 'rd')
  finish(g)
  assert.equal(g.corp.credits, 0)
  assert.deepEqual(ids(g.corp.hand), ['enigma'])
})

test('Political Dealings cannot reveal an agenda when it would replace the only source of install credits', () => {
  const g = table([{ id: 'diwan', marks: { 'server:remote1': 1 } }], {
    active: 'corp', clicks: 3,
    corp: { identity: 'earth_station_sea_headquarters', credits: 0, hand: ['anonymous_tip'],
      deck: ['project_beale', 'hedge_fund', 'hedge_fund', 'hedge_fund'] },
    sites: [{ id: 'rd', root: [{ id: 'political_dealings', rezzed: true }] },
      { id: 'remote1', root: [{ id: 'the_root', rezzed: true, counters: { credit: 3 } }] }],
  })
  move(g, card('anonymous_tip'))
  finish(g)
  assert.ok(ids(g.corp.hand).includes('project_beale'))
  assert.ok(!g.project('runner').log.some(line => line.includes(cards.project_beale.title)))
})

test('An upgrade can replace The Root only when its install can be paid without The Root', () => {
  for (const credits of [0, 1]) {
    const g = table([{ id: 'diwan', marks: { 'server:remote1': 1 } }], {
      active: 'corp', clicks: 3, corp: { credits, hand: ['red_herrings'] },
      sites: [{ id: 'remote1', root: [{ id: 'the_root', rezzed: true, counters: { credit: 3 } }] }],
    })
    const root = g.installed('corp').find(t => t.id === 'the_root')!
    const install = g.project('corp').actions.find(a => a.id === 'red_herrings' && a.server === 'remote1')!
    assert.equal(!!install.serverInstall, !!credits)
    if (!credits) assert.throws(() => reopen(g).apply('corp', install.key, { trashInstalled: [root.uid] }), /Invalid install plan/)
    move(g, install, credits ? { trashInstalled: [root.uid] } : undefined)
    finish(g)
    assert.equal(root.zone, credits ? 'discard' : 'installed')
    if (!credits) assert.equal(root.counters.credit, 2)
    assert.equal(g.corp.credits, 0)
    assert.ok(g.installed('corp').some(t => t.id === 'red_herrings'))
  }
})

test('Only one drawn card can be revealed and installed when Diwan taxes both destinations', () => {
  const start = table([{ id: 'diwan', marks: { 'server:rd': 1 } }, { id: 'diwan', marks: { 'server:remote1': 1 } }], {
    active: 'corp', clicks: 3,
    corp: { identity: 'earth_station_sea_headquarters', credits: 1, hand: ['anonymous_tip'],
      deck: ['enigma', 'project_beale', 'hedge_fund', 'hedge_fund'] },
    sites: [{ id: 'rd', root: [{ id: 'jinja_city_grid', rezzed: true }] },
      { id: 'remote1', root: [{ id: 'political_dealings', rezzed: true }] }],
  })
  move(start, card('anonymous_tip'))
  for (const ice of [true, false]) {
    const g = choose(reopen(start), card(ice ? 'jinja_city_grid' : 'political_dealings'), answer(true))
    if (!ice) move(g, a => a.server === 'remote1')
    finish(g)
    assert.equal(g.corp.credits, 0)
    assert.ok(g.installed('corp').some(t => t.id === (ice ? 'enigma' : 'project_beale')))
    const hidden = ice ? 'project_beale' : 'enigma'
    assert.ok(ids(g.corp.hand).includes(hidden))
    assert.ok(!g.project('runner').log.some(line => line.includes(cards[hidden].title)))
  }
})
