import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { basics } from '../../engine/actions.ts'
import { canRez } from '../../engine/rez.ts'
import { add, fixture, options, play, put, rez, run } from '../rulings/rigCases.ts'

test('No target does not prohibit a play or waive its costs after the Elevation rules update', () => {
  for (const id of [
    'seamless_launch', 'neurospike', 'mitosis', 'retribution', 'bravado', 'kompromat', 'boomerang',
  ]) {
    const g = fixture(), p = add(g, id)
    const side = g.active = p.owner
    if (id === 'retribution') {
      assert.ok(!g.canPlay(p))
      g.runner.tags = 1
    }
    const a = basics(g, side, []).find(o => o.kind === 'play' && o.card === p.uid)
    assert.ok(a?.secondary, id)
    if (id === 'bravado' || id === 'kompromat')
      assert.match(a.playWarning!, /No server has ice.*still spend/s, id)
    play(a.exec!())
    assert.equal(g[side].credits, 30 - p.card.cost!, id)
    assert.equal(g[side].clicks, id === 'mitosis' ? 2 : 3, id)
    assert.ok(!g.flags.runs)
    if (id === 'boomerang') {
      assert.equal(p.zone, 'installed')
      run(g, rez(g, 'palisade')).phase = 'encounter-ice'
      assert.deepEqual(options(g, p, 'encounter-ice'), [])
    } else assert.equal(p.zone, id === 'kompromat' ? 'other' : 'discard')
  }
})

test('Operation restrictions distinguish theft, trash and successful runs last turn', () => {
  for (const [id, allowed] of Object.entries({
    active_policing: ['lastSteal', 'lastTrash'], bring_them_home: ['lastSteal', 'lastTrash'],
    oppo_research: ['lastSteal', 'lastTrash'], game_over: ['lastSteal'],
    focus_group: ['lastSuccess'], public_trail: ['lastSuccess'], scapenet: ['lastSuccess'],
  })) {
    const g = fixture(), p = add(g, id)
    assert.ok(!g.canPlay(p), id)
    for (const flag of ['lastSteal', 'lastTrash', 'lastSuccess']) {
      g.flags[flag] = 1
      assert.equal(g.canPlay(p), allowed.includes(flag), id)
      delete g.flags[flag]
    }
  }
  const g = fixture(), image = add(g, 'complete_image')
  g.corp.points = 4
  g.runner.points = 2
  g.flags.lastSuccess = 1
  assert.ok(!g.canPlay(image))
  g.runner.points++
  assert.ok(g.canPlay(image))
  g.flags.lastSuccess = 0
  assert.ok(!g.canPlay(image))
})

test('Tag requirements apply at play time and distinguish one tag, two tags and zero tags', () => {
  const g = fixture()
  for (const [id, expected] of Object.entries({
    hypoxia: [false, true, true], trust_operation: [false, true, true],
    unleash: [false, true, true], backroom_machinations: [false, true, true],
    shipment_from_vladisibirsk: [false, false, true],
    eye_for_an_eye: [true, false, false], privileged_access: [true, false, false],
  })) {
    const p = add(g, id)
    for (const [tags, legal] of expected.entries()) {
      g.runner.tags = tags
      assert.equal(g.canPlay(p), legal, id)
    }
  }
})

test('An active lockdown blocks every other lockdown and NEXT adds strength until it leaves', () => {
  const g = fixture(), ice = rez(g, 'palisade')
  const lockdowns = Object.values(cards).filter(c => c.subtypes.includes('lockdown')).map(c => add(g, c.id))
  assert.ok(lockdowns.every(p => g.canPlay(p)))
  const before = g.strength(ice), next = add(g, 'next_activation_command')
  play(g.play(next))
  assert.equal(g.strength(ice), before + 2)
  for (const p of lockdowns) assert.ok(!g.canPlay(p), p.id)
  play(g.trash(next))
  assert.equal(g.strength(ice), before)
  assert.ok(lockdowns.every(p => g.canPlay(p)))
})

test('Time Bomb needs one successful central run and Deep Dive needs all three', () => {
  const g = fixture(), bomb = add(g, 'time_bomb'), dive = add(g, 'deep_dive')
  const remote = put(g, 'nico_campaign', 'new')
  play(g.makeRun(remote.server!))
  assert.ok(!g.canInstall(bomb))
  for (const site of ['hq', 'rd', 'archives']) {
    assert.ok(!g.canPlay(dive))
    play(g.makeRun(site))
    assert.ok(g.canInstall(bomb))
  }
  assert.ok(g.canPlay(dive))
})

test('Reprise needs a theft, Myōshu needs a score from a prior installation', () => {
  const g = fixture(), reprise = add(g, 'reprise')
  add(g, 'offworld_office')
  assert.ok(!g.canPlay(reprise))
  play(g.makeRun('hq'))
  assert.ok(g.canPlay(reprise))
  g.active = 'corp'
  const myoshu = add(g, 'myoshu')
  for (const old of [false, true]) {
    const office = put(g, 'offworld_office', 'new')
    if (old) g.serial++
    office.counters.advancement = 4
    play(g.score(office))
    assert.equal(g.canPlay(myoshu), old)
  }
})

test('Isolation and Rejig require different kinds of installed cards as costs', () => {
  const g = fixture(), iso = add(g, 'isolation'), rejig = add(g, 'rejig')
  const groove = add(g, 'in_the_groove')
  assert.ok(g.canPlay(groove))
  g.flags.acted = 1
  assert.ok(!g.canPlay(groove))
  for (const id of ['unity', 't400_memory_diamond', 'verbal_plasticity']) {
    const p = put(g, id)
    assert.equal(g.canPlay(iso), id === 'verbal_plasticity')
    assert.equal(g.canPlay(rejig), id !== 'verbal_plasticity')
    play(g.trash(p))
  }
})

test('Restricted upgrades can target only their printed servers', () => {
  const g = fixture(), remote = put(g, 'nico_campaign', 'new').server!
  for (const [id, servers] of Object.entries({
    flagship: ['hq', 'rd'], the_red_room: ['hq', 'rd', 'archives'],
    tucana: [remote, 'new'], zato_city_grid: [remote, 'new'],
  })) assert.deepEqual(g.installServers(add(g, id)).map(s => s.id).sort(), servers.sort(), id)
})

test('Required additional costs exclude unaffordable steals and scores', () => {
  for (const id of ['sds_drone_deployment', 'melies_city_luxury_line']) {
    const g = fixture(), p = add(g, id)
    g.runner.clicks = 0
    play(g.makeRun('hq'), d => {
      assert.ok(!d.options.some(a => a.access === 'steal'))
      return Math.max(0, d.options.findIndex(a => a.kind === 'continue'))
    })
    assert.equal(p.zone, 'hand')
  }
  const g = fixture(), azef = put(g, 'azef_protocol', 'new')
  g.active = 'corp'
  azef.counters.advancement = 3
  assert.ok(!g.canScore(azef))
  put(g, 'palisade', azef.server)
  assert.ok(g.canScore(azef))
})

test('Front Company is Corp-turn only and Plutus needs a forfeit or three cards in HQ', () => {
  const g = fixture(), front = put(g, 'front_company', 'new')
  assert.ok(!canRez(g, front))
  g.active = 'corp'
  assert.ok(canRez(g, front))
  const plutus = put(g, 'plutus', 'new')
  play(g.draw('corp', 2))
  assert.ok(!canRez(g, plutus))
  play(g.draw('corp', 1))
  assert.ok(canRez(g, plutus))
})
