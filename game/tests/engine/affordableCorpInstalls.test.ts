import test from 'node:test'
import assert from 'node:assert/strict'
import { add, agenda, board, exercise, fixture, install, live, pick, run, scored, start, use } from '../rulings/legacyBoardHelpers.ts'
import { offerInstalls } from '../../engine/installPlan.ts'
import { playedMove } from '../../engine/playbackMove.ts'
import type { Option } from '../../engine/api.ts'
import { msg } from '../../engine/messages.ts'
import { reopen } from './restore.ts'

test('Rezzed Architect cannot be trashed to pay an install; local-only funds can cover it', () => {
  const g = board(), guard = live(g, 'architect', 'hq'), card = add(g, 'palisade')
  live(g, 'architect', 'rd')
  const menu = () => {
    const options: Option[] = []
    offerInstalls(g, 'corp', card, a => options.push(a))
    return options
  }
  g.corp.credits = 0
  assert.ok(!menu().some(a => /HQ|R&D/.test(a.label)))
  const limited = g.installDestination(card, msg('Choose a server'), [{ id: 'hq', label: 'HQ' }])
  const skip = limited.begin?.()
  assert.ok(skip)
  exercise(g.install(card, skip.value), () => assert.fail('no alternate destination'))
  exercise(g.install(card, 'hq'), () => assert.fail('unpayable specified server'))
  assert.ok(g.corp.hand.includes(card))
  const funds = live(g, 'dedicated_technician_team', 'hq')
  assert.ok(!menu().some(a => /R&D/.test(a.label)))
  const hq = menu().find(a => /HQ/.test(a.label))
  assert.ok(hq?.exec)
  exercise(hq.exec())
  assert.ok(guard.rezzed)
  assert.deepEqual(g.servers.find(s => s.id === 'hq')!.ice, [guard, card])
  assert.equal(g.corp.credits, 0)
  assert.equal(funds.counters.credit, 1)
})

test('Remote Enforcement auto-installs into a new remote if an existing one is unaffordable', () => {
  const g = board(), guard = live(g, 'architect'), card = add(g, 'ice_wall', 'deck')
  const p = agenda(g, 'remote_enforcement')
  g.corp.credits = 0
  exercise(g.score(p), d => {
    assert.ok(d.options.every(o => o.label !== 'Server 1'))
    return pick(d, card, 'New remote')
  })
  assert.ok(card.rezzed)
  assert.notEqual(card.server, guard.server)
  assert.ok(guard.rezzed)
  assert.equal(g.corp.credits, 0)
})

test('Trashing all defenders can avoid Network Exchange, but cannot avoid Diwan', () => {
  const g = board(), a = install(g, 'ice_wall', 'rd'), b = install(g, 'ice_wall', 'hq')
  install(g, 'network_exchange')
  exercise(g.install(add(g, 'diwan')), d => pick(d, 'HQ'))
  const card = add(g, 'palisade')
  g.corp.credits = 0
  exercise(g.install(card), d => {
    assert.ok(!d.options.some(o => o.label === 'HQ'))
    return pick(d, 'R&D', a)
  })
  assert.equal(a.zone, 'discard')
  assert.equal(b.server, 'hq')
  assert.equal(card.server, 'rd')
  assert.equal(g.corp.credits, 0)
})

test('The install review, replay and actual payment agree when trashing the final ice removes a tax', () => {
  for (const all of [false, true]) {
    const g = fixture(), inside = install(g, 'ice_wall', 'rd'), outside = install(g, 'palisade', 'rd')
    install(g, 'network_exchange')
    const card = add(g, 'archer')
    g.corp.credits = all ? 0 : 2
    start(g)
    const view = g.project('corp')
    const a = view.actions.find(o => o.server === 'rd' && o.card === card.uid)!
    assert.equal(a.serverInstall?.cost, 3)
    assert.equal(a.serverInstall?.emptyCost, 0)
    assert.equal(a.serverInstall?.minimum, all ? 2 : 1)
    const plan = { trashInstalled: all ? [outside.uid, inside.uid] : [outside.uid] }
    const replay = playedMove(view, a.key, plan)
    assert.ok(replay.kind === 'install')
    assert.equal(replay.credits, g.corp.credits)
    const restored = reopen(g)
    assert.deepEqual(playedMove(restored.project('corp'), a.key, plan), replay)
    restored.apply('corp', a.key, plan)
    g.apply('corp', a.key, plan)
    assert.equal(card.server, 'rd')
    assert.equal(inside.zone, all ? 'discard' : 'installed')
    assert.equal(outside.zone, 'discard')
    assert.equal(g.corp.credits, 0)
    assert.equal(restored.corp.credits, 0)
    assert.deepEqual(restored.servers.find(s => s.id === 'rd')!.ice.map(p => p.id),
      all ? ['archer'] : ['ice_wall', 'archer'])
  }
})

test('Eden Fragment ignores the Network Exchange surcharge but still pays the additional cost from Diwan', () => {
  const g = board()
  live(g, 'ice_wall', 'hq')
  install(g, 'network_exchange')
  exercise(g.install(add(g, 'diwan')), d => pick(d, 'HQ'))
  scored(g, 'eden_fragment')
  g.flags['install:ice'] = 0
  const card = add(g, 'archer')
  exercise(g.install(card, 'hq'), d => pick(d, 'Decline'))
  assert.equal(card.server, 'hq')
  assert.equal(g.corp.credits, 29)
})

test('In pool 5 trashing free ice cannot fund Diwan, but an install discount can', () => {
  const g = board()
  Object.assign(g, { cardPoolVersion: 5 })
  const ice = live(g, 'ice_wall', 'hq')
  exercise(g.install(add(g, 'diwan')), d => pick(d, 'HQ'))
  scored(g, 'eden_fragment')
  g.flags['install:ice'] = g.corp.credits = 0
  const card = add(g, 'archer')
  exercise(g.install(card, 'hq'), () => assert.fail('Cannot fund this server'))
  assert.equal(card.zone, 'hand')
  exercise(g.install(card, 'hq', 1), d => pick(d, 'Decline'))
  assert.equal(card.server, 'hq')
  assert.equal(ice.zone, 'installed')
})

test('Minelayer needs one credit for Diwan, whereas Timely Public Release ignores all costs', () => {
  const g = board(), mine = live(g, 'minelayer', 'rd')
  exercise(g.install(add(g, 'diwan')), d => pick(d, 'R&D'))
  const ice = add(g, 'palisade')
  run(g).ice = mine
  g.corp.credits = 0
  exercise(g.fireSub(mine, g.subs(mine)[0]), d => {
    assert.ok(!d.options.some(o => o.card === ice.uid))
    return 0
  })
  assert.equal(ice.zone, 'hand')
  g.corp.credits = 1
  exercise(g.fireSub(mine, g.subs(mine)[0]), d => pick(d, ice, 'Decline'))
  assert.equal(ice.server, 'rd')
  assert.equal(g.corp.credits, 0)
  const other = add(g, 'archer'), p = scored(g, 'timely_public_release', 1)
  use(g, p, d => pick(d, other, /R&D.*position 3/, 'Decline'))
  assert.deepEqual(g.servers.find(s => s.id === 'rd')!.ice, [mine, ice, other])
  assert.equal(g.corp.credits, 0)
})

test('Architect, Interns and Team Sponsorship pay Diwan even when the main install cost is ignored', () => {
  for (const source of ['architect', 'interns', 'team_sponsorship']) {
    const g = board(), guard = live(g, 'architect', 'hq')
    exercise(g.install(add(g, 'diwan')), d => pick(d, 'HQ'))
    if (source === 'team_sponsorship') live(g, source)
    const card = add(g, 'ice_wall', source === 'architect' ? 'deck' : 'discard')
    const before = g.corp.credits
    const action = source === 'architect' ? g.fireSub(guard, g.subs(guard)[0]) :
      source === 'interns' ? g.operation(add(g, source), 0) : g.score(agenda(g, 'vanity_project'))
    exercise(action, d => pick(d, card, 'HQ'))
    assert.equal(card.server, 'hq', source)
    assert.equal(g.corp.credits, before - 1, source)
  }
})

test('An install and rez discount leaves the full allowance for rez at an empty server taxed by Diwan', () => {
  const g = board()
  exercise(g.install(add(g, 'diwan')), d => pick(d, 'HQ'))
  g.corp.credits = 1
  const card = add(g, 'enigma')
  exercise(g.installAndRez(card, 3, undefined, 'hq'))
  assert.equal(card.server, 'hq')
  assert.ok(card.rezzed)
  assert.equal(g.corp.credits, 0)
})
